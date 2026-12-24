//! `describe`: any English sentence makes a block, creature, item, spell or building. No AI needed.
//! One left-to-right pass over the words: a noun phrase (the thing), then "with" parts, "made of" materials and "that ..." clauses.
use crate::{acts::{self, Act, Clause, Target, When}, building, color, lexicon::{lexicon, tokens, Class, Hit, Lex, Lexicon, LinkKind, PartKind, Tpl}, make::{self, Draft}, naming::{self, Stem}, Made};
use ws_types::*;
use Prop as P;

#[derive(Clone)]
pub struct Tok { pub text: String, pub lex: Option<&'static Lex>, pub hit: Hit, pub used: bool, pub comma: bool, pub num: Option<i16> }
#[derive(Clone)]
pub struct AdjUse { pub e: &'static Lex, pub mult: f32, pub neg: bool }
#[derive(Clone, Default)]
pub struct Np { pub adjs: Vec<AdjUse>, pub colours: Vec<u32>, pub nouns: Vec<&'static Lex>, pub group: Option<&'static Lex>, pub kind: Option<ThingKind>, pub unknown: Vec<String>, pub text: Vec<String> }
impl Np { pub fn is_empty(&self) -> bool { self.nouns.is_empty() && self.group.is_none() && self.kind.is_none() && self.adjs.is_empty() } pub fn label(&self) -> String { self.text.join(" ") } }
#[derive(Clone)]
pub struct PartUse { pub e: &'static Lex, pub adjs: Vec<AdjUse>, pub colour: Option<u32>, pub material: Option<&'static Lex>, pub num: Option<i16>, pub neg: bool }
#[derive(Clone, Default)]
pub struct ClauseP { pub verb: Option<&'static Lex>, pub participle: bool, pub neg: bool, pub mult: f32, pub whens: Vec<(When, Np)>, pub target: Np, pub into: Np, pub chance: u16, pub adjs: Vec<AdjUse>, pub causative: bool, pub result: Option<AdjUse>, pub result_noun: Option<&'static Lex> }
impl ClauseP { fn empty(&self) -> bool { self.verb.is_none() && self.adjs.is_empty() && !self.causative && self.target.is_empty() } }
#[derive(Default)]
pub struct Parsed { pub kind: Option<&'static Lex>, pub head: Np, pub materials: Vec<&'static Lex>, pub of_adjs: Vec<AdjUse>, pub parts: Vec<PartUse>, pub clauses: Vec<ClauseP>, pub name: Option<String>, pub toks: Vec<Tok>, pub loose_whens: Vec<(When, Np)> }

fn phrase(lx: &Lexicon, w: &[String]) -> Option<Hit> {
    if let Some(i) = lx.index(&w.join(" ")) { return Some(Hit { ix: i, ..Hit::default() }); }
    let rest = w[1..].join(" "); let f = &w[0];
    let mut c: Vec<(String, bool)> = Vec::new();
    for (suf, part) in [("s", false), ("es", false), ("ing", true), ("ed", false), ("d", false)] { if f.len() > suf.len() + 1 && f.ends_with(suf) { let s = &f[..f.len() - suf.len()]; c.push((s.to_string(), part)); c.push((format!("{s}e"), part)); let b = s.as_bytes(); if b.len() >= 3 && b[b.len() - 1] == b[b.len() - 2] { c.push((s[..s.len() - 1].to_string(), part)); } } }
    c.into_iter().find_map(|(s, part)| lx.index(&format!("{s} {rest}")).map(|i| Hit { ix: i, participle: part, ..Hit::default() }))
}

pub fn lex_tokens(words: &[String], lx: &'static Lexicon) -> Vec<Tok> {
    let mut out = Vec::new(); let mut i = 0;
    while i < words.len() {
        let w = &words[i];
        if w == "," { out.push(Tok { text: ",".into(), lex: None, hit: Hit::default(), used: true, comma: true, num: None }); i += 1; continue; }
        let mut done = false;
        for n in (2..=lx.max_words.min(words.len() - i)).rev() {
            if words[i..i + n].iter().any(|x| x == ",") { continue; }
            if let Some(h) = phrase(lx, &words[i..i + n]) { out.push(Tok { text: words[i..i + n].join(" "), lex: Some(lx.get(h.ix)), hit: h, used: true, comma: false, num: None }); i += n; done = true; break; }
        }
        if done { continue; }
        if let Ok(n) = w.parse::<i16>() { out.push(Tok { text: w.clone(), lex: None, hit: Hit::default(), used: true, comma: false, num: Some(n) }); i += 1; continue; }
        let h = lx.find(w).or_else(|| lx.fuzzy(w));
        out.push(Tok { text: w.clone(), lex: h.map(|h| lx.get(h.ix)), hit: h.unwrap_or_default(), used: h.is_some(), comma: false, num: None }); i += 1;
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)] enum Fill { Head, Material, Part, Target, Into, WhenObj, None }
#[derive(Clone, Copy, PartialEq, Eq)] enum Dest { Cur, Last, Loose }

pub fn parse(words: &[String], lx: &'static Lexicon) -> Parsed {
    let toks = lex_tokens(words, lx);
    let mut p = Parsed::default();
    let mut clause_mode = false; let mut fill = Fill::Head; let mut mult = 1.0f32; let mut neg = false; let mut num: Option<i16> = None;
    let mut cur: Option<ClauseP> = None; let mut pend_adjs: Vec<AdjUse> = vec![]; let mut pend_col: Option<u32> = None; let mut pend_mat: Option<&'static Lex> = None;
    let mut pend_whens: Vec<(When, Np)> = vec![]; let mut wdest = Dest::Loose; let mut after_and = false; let mut pend_chance = 0u16;
    // What kind of naming word comes next, skipping describing words.
    let next = |i: usize| -> Option<Class> { toks[i + 1..].iter().find_map(|t| match t.lex { None if t.comma => Some(Class::Link), None if t.num.is_some() => None, None => Some(Class::Noun), Some(e) => match e.c { Class::Glue | Class::Quant | Class::Adj | Class::Colour | Class::Num => None, c => Some(c) } }) };
    macro_rules! flush { () => { if let Some(c) = cur.take() { if !c.empty() || !c.whens.is_empty() { p.clauses.push(c); } } }; }
    macro_rules! np { ($c:expr) => { match fill { Fill::Target => Some(&mut $c.target), Fill::Into => Some(&mut $c.into), _ => None } }; }
    let mut used = vec![true; toks.len()];
    let mut i = 0;
    while i < toks.len() {
        let t = &toks[i]; let surface = t.text.clone();
        if t.comma { if clause_mode { if matches!(fill, Fill::Target | Fill::Into | Fill::WhenObj) { after_and = true; } fill = Fill::None; } i += 1; continue; }
        if let Some(n) = t.num { num = Some(n); i += 1; continue; }
        let Some(e) = t.lex else {
            match fill { Fill::Head if !clause_mode => p.head.unknown.push(surface), Fill::Target => { if let Some(c) = cur.as_mut() { c.target.unknown.push(surface); } } _ => {} }
            used[i] = false; i += 1; continue;
        };
        match e.c {
            Class::Glue => {}
            Class::Quant => { if e.obj { match cur.as_mut() { Some(c) => c.chance = (e.x.max(1) as u16) * 100, None => pend_chance = (e.x.max(1) as u16) * 100 } } else if e.x < 0 { neg = !neg; } else { mult *= e.x as f32 / 100.0; } }
            Class::Num => num = Some(e.x),
            Class::Colour => match fill {
                Fill::Part if next(i) == Some(Class::Part) => pend_col = Some(e.col),
                Fill::Target | Fill::Into => { if let Some(c) = cur.as_mut() && let Some(n) = np!(c) { n.colours.push(e.col); n.text.push(surface); } }
                Fill::WhenObj => {}
                _ => if next(i) == Some(Class::Part) && !clause_mode && fill == Fill::Head && !p.head.nouns.is_empty() { pend_col = Some(e.col) } else { p.head.colours.push(e.col) },
            },
            Class::Adj => {
                let u = AdjUse { e, mult, neg: neg ^ t.hit.negated }; mult = 1.0; neg = false;
                match fill {
                    Fill::Part => if next(i) == Some(Class::Part) { pend_adjs.push(u) } else { p.head.adjs.push(u) },
                    Fill::Material => p.of_adjs.push(u),
                    Fill::Target | Fill::Into => { if let Some(c) = cur.as_mut() { if c.causative && c.result.is_none() && (!c.target.is_empty() || fill == Fill::Into || next(i) != Some(Class::Noun) && next(i) != Some(Class::Group)) { c.result = Some(u); fill = Fill::None; } else if let Some(n) = np!(c) { n.adjs.push(u); n.text.push(surface); } } }
                    Fill::WhenObj => { let l = match wdest { Dest::Cur => cur.as_mut().and_then(|c| c.whens.last_mut()), Dest::Last => p.clauses.last_mut().and_then(|c| c.whens.last_mut()), Dest::Loose => pend_whens.last_mut() }; if let Some(l) = l { l.1.adjs.push(u); l.1.text.push(surface); } }
                    _ => if clause_mode { cur.get_or_insert_with(ClauseP::default).adjs.push(u) } else if next(i) == Some(Class::Part) && !p.head.nouns.is_empty() { pend_adjs.push(u) } else { p.head.adjs.push(u) },
                }
            }
            Class::Noun | Class::Group => {
                let is_group = e.c == Class::Group;
                match fill {
                    Fill::Head if !clause_mode => { if is_group { p.head.group = Some(e); } else { p.head.nouns.push(e); } p.head.text.push(surface); }
                    Fill::Material => if !is_group { p.materials.push(e) },
                    Fill::Part => if !is_group { if next(i) == Some(Class::Part) { pend_mat = Some(e) } else { p.materials.push(e) } },
                    Fill::Target | Fill::Into => { if let Some(c) = cur.as_mut() { if c.causative && c.result.is_none() && c.result_noun.is_none() && c.verb.is_none() && !c.target.is_empty() && !is_group && fill == Fill::Target && c.target.nouns.is_empty() { c.result_noun = Some(e); } else if let Some(n) = np!(c) { if is_group { n.group = Some(e); } else { n.nouns.push(e); } n.text.push(surface); } } }
                    Fill::WhenObj => { let l = match wdest { Dest::Cur => cur.as_mut().and_then(|c| c.whens.last_mut()), Dest::Last => p.clauses.last_mut().and_then(|c| c.whens.last_mut()), Dest::Loose => pend_whens.last_mut() }; if let Some(l) = l { if is_group { l.1.group = Some(e); } else { l.1.nouns.push(e); } l.1.text.push(surface); } }
                    _ => {
                        // "eats wood and stone": a second target repeats the verb.
                        let prev = cur.as_ref().or(p.clauses.last()).filter(|c| c.verb.is_some() && !c.causative && after_and).cloned();
                        if let Some(mut c2) = prev { flush!(); c2.target = Np::default(); c2.into = Np::default(); if is_group { c2.target.group = Some(e); } else { c2.target.nouns.push(e); } c2.target.text.push(surface); cur = Some(c2); fill = Fill::Target; }
                        else if !is_group { if clause_mode { p.materials.push(e); } else { p.head.nouns.push(e); p.head.text.push(surface); } } else { used[i] = false; }
                    }
                }
                after_and = false;
            }
            Class::Part => {
                if matches!(fill, Fill::Target | Fill::Into | Fill::WhenObj) { if let Some(c) = cur.as_mut() && let Some(n) = np!(c) { n.text.push(surface); } }
                else { p.parts.push(PartUse { e, adjs: std::mem::take(&mut pend_adjs), colour: pend_col.take(), material: pend_mat.take(), num: num.take(), neg: neg ^ t.hit.negated }); neg = false; mult = 1.0; }
            }
            Class::Kind => match fill {
                Fill::Target | Fill::Into => { if let Some(c) = cur.as_mut() && let Some(n) = np!(c) { n.kind = e.k; n.text.push(surface); } }
                Fill::WhenObj => {}
                _ => { if p.kind.is_none() || (p.kind.is_some_and(|k| k.k == e.k) && e.form.is_some()) { p.kind = Some(e); } }
            },
            Class::Link => match e.link.unwrap_or(LinkKind::And) {
                LinkKind::That => { flush!(); clause_mode = true; fill = Fill::None; }
                LinkKind::With | LinkKind::Has => { if clause_mode { flush!(); } fill = Fill::Part; }
                LinkKind::Without => { if clause_mode { flush!(); } fill = Fill::Part; neg = true; }
                LinkKind::Of => if !matches!(fill, Fill::Target | Fill::Into | Fill::WhenObj) { fill = Fill::Material; },
                LinkKind::Like => fill = Fill::Material,
                LinkKind::And => { if matches!(fill, Fill::Target | Fill::Into | Fill::WhenObj | Fill::None) && clause_mode { after_and = true; fill = Fill::None; } }
                LinkKind::Is => { if cur.as_ref().is_some_and(|c| c.verb.is_some() || c.causative) { flush!(); } clause_mode = true; cur.get_or_insert_with(ClauseP::default); fill = Fill::None; }
                LinkKind::Into => if cur.is_some() { fill = Fill::Into },
                LinkKind::Called => { let mut name = Vec::new(); let mut j = i + 1; while j < toks.len() && name.len() < 3 && !toks[j].comma && !toks[j].lex.is_some_and(|x| matches!(x.c, Class::Link | Class::When)) { name.push(toks[j].text.clone()); j += 1; } if !name.is_empty() { p.name = Some(naming::title(&name.join(" "))); } i = j; continue; }
                LinkKind::Make => { flush!(); clause_mode = true; let mut c = ClauseP { causative: true, mult, neg, chance: pend_chance, ..Default::default() }; c.whens.append(&mut pend_whens); cur = Some(c); mult = 1.0; neg = false; pend_chance = 0; fill = Fill::Target; }
            },
            Class::Verb => {
                let part = t.hit.participle; let n = neg ^ t.hit.negated;
                let pre = !clause_mode && fill == Fill::Head && matches!(next(i), Some(Class::Noun | Class::Kind)) && (part || p.head.nouns.is_empty());
                if pre { p.clauses.push(ClauseP { verb: Some(e), participle: part, neg: n, mult, ..Default::default() }); }
                else if cur.as_ref().is_some_and(|c| c.causative && c.verb.is_none() && c.result.is_none() && c.result_noun.is_none()) { let c = cur.as_mut().unwrap(); c.verb = Some(e); c.neg |= n; fill = Fill::Into; }
                else { flush!(); clause_mode = true; let mut c = ClauseP { verb: Some(e), participle: false, neg: n, mult, chance: pend_chance, ..Default::default() }; c.whens.append(&mut pend_whens); cur = Some(c); fill = Fill::Target; pend_chance = 0; }
                mult = 1.0; neg = false; after_and = false;
            }
            Class::When => {
                let w = e.when.unwrap_or(When::Always);
                if let Some(c) = cur.as_mut() { c.whens.push((w, Np::default())); wdest = Dest::Cur; } else if clause_mode && !p.clauses.is_empty() && !after_and { p.clauses.last_mut().unwrap().whens.push((w, Np::default())); wdest = Dest::Last; } else { pend_whens.push((w, Np::default())); wdest = Dest::Loose; }
                clause_mode = clause_mode || !p.head.is_empty() || p.kind.is_some();
                fill = if e.obj { Fill::WhenObj } else { Fill::None };
            }
        }
        i += 1;
    }
    flush!();
    if !pend_adjs.is_empty() { p.head.adjs.append(&mut pend_adjs); }
    if let Some(m) = pend_mat { p.materials.push(m); }
    if let Some(c) = pend_col { p.head.colours.push(c); }
    if !pend_whens.is_empty() { if let Some(c) = p.clauses.first_mut() { c.whens.append(&mut pend_whens); } else { p.loose_whens = pend_whens; } }
    p.toks = toks; for (t, u) in p.toks.iter_mut().zip(used) { t.used = u; }
    p
}

// ---------- from parse to things ----------
pub fn noun_sel(e: &'static Lex, lx: &Lexicon, reg: &Registry) -> (Sel, bool) {
    let kind = lx.kind_of(e); let living = kind == ThingKind::Creature;
    if let Some(s) = &e.sel { return (s.clone(), s.kinds.0 & Kinds::LIVING.0 != 0 && s.kinds.0 & Kinds::BLOCK.0 == 0); }
    let r = lx.root(e);
    for b in [e.base, r.base] { if b.is_some() && reg.exists(Thing { kind, key: b }) { return (Sel { kinds: match kind { ThingKind::Creature => Kinds::CREATURE, ThingKind::Item => Kinds::ITEM, ThingKind::Block => Kinds(0), _ => Kinds(0) }, id: b, ..Default::default() }, living); } }
    let arch = make::props(&make::archetype(e, lx, reg));
    let mut s = Sel::kind(match kind { ThingKind::Creature => Kinds::CREATURE, ThingKind::Item => Kinds::ITEM, _ => Kinds::BLOCK });
    let tags: Vec<Sym> = r.tags.iter().chain(&e.tags).copied().collect();
    if let Some(t) = tags.first() { s.tag = *t; return (s, living); }
    const ID: &[Prop] = &[P::Heat, P::Cold, P::Fluid, P::Glow, P::Flammable, P::Toxic, P::Value, P::Edible, P::Charged, P::Flying, P::Swimming, P::Aggressive, P::Hard];
    let mut top: Vec<(Prop, u8)> = ID.iter().map(|k| (*k, arch.get(*k))).filter(|x| x.1 >= 40).collect(); top.sort_by(|a, b| b.1.cmp(&a.1));
    for (k, v) in top.into_iter().take(2) { s = s.needs(k, Cmp::Ge, v / 2); }
    (s, living)
}
fn adj_need(u: &AdjUse) -> Option<(Prop, Cmp, u8)> {
    let (p, v) = u.e.d.iter().copied().max_by_key(|x| x.1.abs()).or_else(|| u.e.set.first().map(|(p, v)| (*p, *v as i16 - 50)))?;
    Some(if (v > 0) != u.neg { (p, Cmp::Ge, 30) } else { (p, Cmp::Le, 10) })
}
fn target_of(np: &Np, lx: &Lexicon, reg: &Registry) -> Option<Target> {
    if np.is_empty() { return None; }
    let mut who = None;
    let (mut sel, mut living) = if let Some(n) = np.nouns.last() { noun_sel(n, lx, reg) } else if let Some(g) = np.group { who = g.who; let s = g.sel.clone().unwrap_or_default(); let l = s.kinds.0 & Kinds::LIVING.0 != 0 && s.kinds.0 & Kinds::BLOCK.0 == 0; (s, l) } else if let Some(k) = np.kind { (Sel::kind(match k { ThingKind::Creature => Kinds(6), ThingKind::Item => Kinds::ITEM, ThingKind::Spell => Kinds::SPELL, _ => Kinds::BLOCK }), k == ThingKind::Creature) } else { (Sel::default(), false) };
    for u in np.adjs.iter().take(2) { if let Some((p, c, v)) = adj_need(u) { sel = sel.needs(p, c, v); if np.nouns.is_empty() && np.group.is_none() && np.kind.is_none() { living = make::legal(ThingKind::Creature, p) && !make::legal(ThingKind::Block, p); } } }
    let thing = np.nouns.last().and_then(|n| { let k = lx.kind_of(n); [n.base, lx.root(n).base].into_iter().find(|b| b.is_some() && reg.exists(Thing { kind: k, key: *b })).map(|b| Thing { kind: k, key: b }) });
    Some(Target { sel, thing, label: np.label(), who, living })
}
/// The closest existing thing of a kind to what a noun means.
fn nearest(e: &'static Lex, want: ThingKind, lx: &Lexicon, reg: &Registry) -> Option<Thing> {
    let a = make::archetype(e, lx, reg); let ap = make::props(&a); let al = make::look(&a);
    let score = |p: &Props, l: Look| p.distance(&ap) as f32 / 300.0 + color::dist(l.base, al.base) * 3.0;
    let mut best: Option<(f32, Thing)> = None;
    let mut see = |s: f32, t: Thing| if best.is_none_or(|b| s < b.0 || (s == b.0 && t < b.1)) { best = Some((s, t)); };
    match want {
        ThingKind::Item => for d in &reg.items { see(score(&d.props, d.look), Thing::item(d.key)); },
        ThingKind::Creature => for d in &reg.species { see(score(&d.props, d.look), Thing::creature(d.key)); },
        _ => for d in reg.blocks.iter().skip(1).filter(|d| d.key.is_some()) { see(score(&d.props, d.look), Thing::block(d.key)); },
    }
    best.filter(|b| b.0 < 2.2).map(|b| b.1)
}

fn apply_adj(d: &mut Draft, u: &AdjUse, strength: f32) -> bool {
    let kind = d.kind(); let e = u.e; let m = u.mult * strength; let mut any = false; let mut weight = 0u32;
    if u.neg {
        for (p, v) in &e.d { if *v > 0 { d.zero(*p); } else { d.add(*p, -*v); } any |= make::legal(kind, *p) || kind == ThingKind::Building; }
        for (p, v) in &e.set { if *v >= 50 { d.zero(*p); } any |= make::legal(kind, *p); }
        return any;
    }
    for (p, v) in &e.set { let v = if *v == 0 { 0.0 } else if *v < 50 { (*v as f32 / m.max(0.3)).max(1.0) } else { 100.0 - (100.0 - *v as f32) / m.max(0.3) }; d.set(*p, if v == 0.0 { 0 } else { v.clamp(1.0, 100.0) as u8 }); any |= make::legal(kind, *p); weight = weight.max(60); }
    for (p, v) in &e.d { let dv = (*v as f32 * m).round() as i16; d.add(*p, dv); any |= make::legal(kind, *p); weight = weight.max(dv.unsigned_abs() as u32); }
    if let Some(pt) = e.pat { d.pattern = Some(pt); any = true; }
    if e.x > 0 && e.d.is_empty() && e.set.is_empty() && e.pat.is_none() { d.scale *= 1.0 + (e.x as f32 / 100.0 - 1.0) * m; any = true; }
    if e.x > 0 && (!e.set.is_empty() || !e.d.is_empty()) && (e.set.iter().any(|x| x.0 == P::Size) || e.d.iter().any(|x| x.0 == P::Size)) { d.scale *= e.x as f32 / 100.0; }
    let (a, b) = e.stem(); d.mods.push((2, weight.max(20), Stem::new(a, b)));
    any
}

fn curio(text: &str, toks: &[Tok], reg: &Registry) -> Result<Made, String> {
    let seed = rng::hash_str(&text.to_ascii_lowercase());
    let word = toks.iter().filter(|t| !t.used && !t.comma && naming::clean_word(&t.text)).map(|t| t.text.clone()).max_by_key(|w| (w.len(), std::cmp::Reverse(w.clone()))).unwrap_or_else(|| "curio".into());
    let mut d = Draft::start(make::blank(ThingKind::Block, seed), Stem::default(), seed);
    const POOL: [Prop; 10] = [P::Glow, P::Bouncy, P::Slick, P::Charm, P::Loud, P::Value, P::Sticky, P::Brittle, P::Buoyant, P::Climbable];
    let mut r = Rng::from_seed(seed); let mut got = vec![];
    while got.len() < 3 { let k = POOL[r.below(10) as usize]; if !got.contains(&k) { got.push(k); d.add(k, r.range(20, 50) as i16); } }
    let n: String = naming::letters(&word).chars().take(14).collect();
    d.name = Some(if n.len() >= 3 { naming::title(&n) } else { "Curio".into() }); d.words = text.to_string(); d.react = false;
    d.notes.push("I could not make sense of that, so here is a curio named after it. Try naming a thing and saying what it does.".into());
    let mut m = make::finish(d, reg)?; m.words = toks.iter().filter(|t| !t.comma).map(|t| (t.text.clone(), false)).collect(); Ok(m)
}

pub fn describe(words: &str, reg: &Registry) -> Result<Made, String> { run(words, reg, false).map(|x| x.0) }
/// Like `describe`, but things the sentence invents along the way ("a tree that grows gold apples") are made too.
/// Register the parts first, then the main creation.
pub fn describe_parts(words: &str, reg: &Registry) -> Result<(Made, Vec<Made>), String> { run(words, reg, true) }

fn run(words: &str, reg0: &Registry, deep: bool) -> Result<(Made, Vec<Made>), String> {
    let lx = lexicon();
    let text = text::clean(words, limits::DESCRIBE_LEN);
    if !text.chars().any(|c| c.is_alphanumeric()) { return Err("Say what it is, in a few words.".into()); }
    let w = tokens(&text, 48);
    let mut p = parse(&w, lx);
    let content = p.toks.iter().filter(|t| !t.comma && !t.lex.is_some_and(|e| matches!(e.c, Class::Glue | Class::Link))).count();
    let matched = p.toks.iter().filter(|t| !t.comma && t.lex.is_some_and(|e| !matches!(e.c, Class::Glue | Class::Link))).count();
    let usable = !p.head.nouns.is_empty() || p.kind.is_some() || !p.clauses.is_empty() || !p.head.adjs.is_empty() || !p.materials.is_empty() || !p.parts.is_empty() || !p.head.colours.is_empty();
    if content == 0 || !usable || (matched as f32) < 0.34 * content as f32 { return curio(&text, &p.toks, reg0).map(|m| (m, vec![])); }
    let seed = rng::hash_str(&w.join(" "));

    // What is it?
    let mut head_nouns = p.head.nouns.clone(); let mut materials = p.materials.clone();
    if head_nouns.is_empty() && p.kind.is_none() && !materials.is_empty() { head_nouns.push(materials.remove(0)); }
    let forced = p.kind.and_then(|k| k.k);
    let mut head = head_nouns.pop();
    if let (Some(f), Some(h)) = (forced, head) && lx.kind_of(h) != f { materials.insert(0, h); head = None; }
    // Earlier nouns describe the head: "lava wolf".
    let mut mods: Vec<&'static Lex> = head_nouns; mods.extend(materials);
    let animate = p.clauses.iter().any(|c| c.verb.is_some_and(|v| v.animate) && !c.causative);
    let kind = forced.or(head.map(|h| lx.kind_of(h))).unwrap_or(if animate || p.parts.iter().any(|x| matches!(x.e.part, Some(PartKind::Wings | PartKind::Legs | PartKind::Tail | PartKind::Eyes | PartKind::Fangs | PartKind::Fur | PartKind::Fins | PartKind::Head | PartKind::Ears))) { ThingKind::Creature } else { ThingKind::Block });
    let mut notes: Vec<String> = Vec::new();
    if kind == ThingKind::Building { return building_from(&p, head, &mods, &text, seed, reg0, lx).map(|m| (m, vec![])); }

    // Things the sentence invents on the way become their own creations first.
    let mut parts: Vec<Made> = Vec::new(); let mut ext: Option<Registry> = None; let mut things: Vec<Option<Thing>> = vec![None; p.clauses.len()];
    for (ci, c) in p.clauses.iter_mut().enumerate() {
        let act = c.verb.and_then(|v| v.act);
        let np = match act { Some(Act::Transform) => &c.into, Some(Act::Drop | Act::Spawn | Act::Trail) => &c.target, None if c.causative && c.result.is_none() && c.verb.is_none() => &c.target, _ => continue };
        let Some(n) = np.nouns.last().copied() else { continue };
        let reg: &Registry = ext.as_ref().unwrap_or(reg0);
        let nk = lx.kind_of(n); let plain = np.adjs.is_empty() && np.colours.is_empty() && np.nouns.len() == 1;
        let known = [n.base, lx.root(n).base].into_iter().find(|b| b.is_some() && reg.exists(Thing { kind: nk, key: *b })).map(|b| Thing { kind: nk, key: b });
        if plain && let Some(t) = known { things[ci] = Some(t); continue; }
        if deep && parts.len() < 2 && matches!(nk, ThingKind::Block | ThingKind::Item | ThingKind::Creature) {
            if let Ok((m, _)) = run(&np.label(), reg, false) { let t = m.creation.thing(); let mut r2 = ext.take().unwrap_or_else(|| reg0.clone()); r2.insert(m.creation.clone(), true); r2.rebuild(&[]); ext = Some(r2); things[ci] = Some(t); parts.push(m); continue; }
        }
        let want = match act { Some(Act::Spawn) => ThingKind::Creature, Some(Act::Trail) => ThingKind::Block, _ => if nk == ThingKind::Creature { ThingKind::Creature } else if nk == ThingKind::Block { ThingKind::Block } else { ThingKind::Item } };
        if let Some(t) = known.or_else(|| nearest(n, want, lx, reg)) { notes.push(format!("There is no {} in this world yet, so it uses {} instead.", np.label(), reg.name(t).to_lowercase())); things[ci] = Some(t); }
    }
    let reg: &Registry = ext.as_ref().unwrap_or(reg0);

    // The base.
    let (base, head_stem, from_world) = match head {
        Some(h) => { let c = make::archetype(h, lx, reg); let fw = make::origin(&c) == &Origin::Core && reg.exists(c.thing()) && lx.kind_of(h) != ThingKind::Spell; let (a, b) = h.stem(); (c, Stem::new(a, b), fw) }
        None => { let stem = p.head.unknown.last().map(|u| Stem::one(u)).unwrap_or_default(); (make::blank(kind, seed), stem, false) }
    };
    let revert = if from_world { Some(base.thing()) } else { None };
    let mut d = Draft::start(base, head_stem, seed);
    d.words = w.join(" "); d.revert = revert; d.name = p.name.clone(); d.notes = notes;
    if head.is_none() && p.name.is_none() && let Some(u) = p.head.unknown.last().filter(|u| naming::clean_word(u) && u.len() >= 3) { d.name = Some(naming::title(&naming::letters(u))); }
    if head.is_none() { d.plain = match kind { ThingKind::Creature => "Creature", ThingKind::Item => "Thing", ThingKind::Spell => "Spell", _ => "Block" }.into(); d.inherited.clear(); }
    if let (Creation::Spell(s), Some(k)) = (&mut d.c, p.kind) && let Some(f) = k.form { s.form = f; }
    if let Creation::Spell(s) = &mut d.c { s.radius = match s.form { SpellForm::Rain => 6, SpellForm::Burst | SpellForm::Aura => 4, SpellForm::Wall => 5, _ => 3 }; }
    if let (Some(k), None) = (p.kind, head) { let (a, b) = k.stem(); if kind == ThingKind::Spell || !a.is_empty() { d.head = Stem::new(a, b); d.head = if p.head.unknown.is_empty() { Stem::default() } else { d.head.clone() }; if kind == ThingKind::Spell { d.head = Stem::new(a, b); } } }

    // Modifier nouns are fused in, the head always leading.
    for (n, m) in mods.iter().take(3).enumerate() {
        let mc = make::archetype(m, lx, reg);
        if n == 0 && make::origin(&mc) == &Origin::Core && reg.exists(mc.thing()) { d.parents.push(mc.thing()); }
        d.absorb(&mc, reg);
        let (a, b) = m.stem(); d.mods.push((0, 100 - n as u32, Stem::new(a, b)));
        d.notes.push(format!("{} runs through it.", naming::title(m.word())));
    }
    if let Some(t) = revert { d.parents.insert(0, t); }
    d.depth = 1 + d.parents.iter().map(|t| make::depth(*t, reg, 6)).max().unwrap_or(0);

    dress(&mut d, &p, &things, kind, reg, lx);

    // Spells and weapons let loose what they are made of.
    let loose = match &d.c { Creation::Spell(_) => 2usize.saturating_sub(d.explicit.len()), Creation::Item(i) if matches!(i.role, ItemRole::Weapon | ItemRole::Tool | ItemRole::Ammo | ItemRole::Bow) => 2usize.saturating_sub(d.explicit.len()), Creation::Item(i) if i.role == ItemRole::Food => 1usize.saturating_sub(d.explicit.len()), _ => 0 };
    if loose > 0 {
        let mut gained = Props::EMPTY; let is_spell = kind == ThingKind::Spell;
        for &k in Prop::ALL { let g = d.raw.get(k).saturating_sub(if is_spell { 0 } else { d.base_props.get(k) }); if g > 0 && k != P::Magic && !(kind == ThingKind::Item && matches!(k, P::Sharp | P::Hard | P::Healing | P::Toxic | P::Armor | P::Glow | P::Levity | P::Stealth | P::Speed)) { gained.set(k, d.raw.get(k)); } }
        let done: Vec<Act> = vec![];
        for (act, val) in make::payload(&gained).into_iter().filter(|x| !done.contains(&x.0)).take(loose) { let cl = Clause::of(act, val); d.behave(&cl, reg, true); }
    }
    if let Creation::Spell(s) = &mut d.c && p.kind.and_then(|k| k.form).is_none() && s.form == SpellForm::Bolt && head.and_then(|h| h.form).is_none() && d.explicit.iter().all(|r| r.effects.iter().all(|e| !matches!(e, Effect::Damage { .. } | Effect::Explode { .. } | Effect::SetFlag { flag: Flag::Burning, on: true, .. }))) && !d.explicit.is_empty() { s.form = SpellForm::Touch; }

    let unknown: Vec<String> = p.toks.iter().filter(|t| !t.used && !t.comma).map(|t| t.text.clone()).collect();
    if !unknown.is_empty() { d.notes.push(format!("I did not understand: {}.", unknown.join(", "))); }
    let fuzzy: Vec<String> = p.toks.iter().filter(|t| t.hit.fuzzy).map(|t| format!("\"{}\" as \"{}\"", t.text, t.lex.map(|e| e.word()).unwrap_or(""))).collect();
    if !fuzzy.is_empty() { d.notes.push(format!("I read {}.", fuzzy.join(", "))); }
    let lead = match head { Some(h) => format!("{}: {}.", kind.label(), if from_world { format!("it starts as {}", article(&d.plain.to_lowercase())) } else { format!("my idea of {}", article(h.word())) }), None => format!("{}: no thing was named, so it starts from nothing.", kind.label()) };
    let mut m = make::finish(d, reg)?;
    if m.creation.thing().key.as_str() != "dross" { m.notes.insert(0, lead); }
    m.words = p.toks.iter().filter(|t| !t.comma).map(|t| (t.text.clone(), t.used)).collect();
    Ok((m, parts))
}
/// Apply parts, describing words and clauses to a draft. Shared with truths, which dress an empty draft and read back what changed.
pub fn dress(d: &mut Draft, p: &Parsed, things: &[Option<Thing>], kind: ThingKind, reg: &Registry, lx: &Lexicon) {
    // Parts.
    for pu in &p.parts {
        let e = pu.e; let Some(part) = e.part else { continue };
        if matches!(part, PartKind::Door | PartKind::Window | PartKind::Chimney | PartKind::Roof | PartKind::Garden | PartKind::Turret | PartKind::Bell | PartKind::Bed | PartKind::Fence | PartKind::Floor | PartKind::Wall | PartKind::Moat | PartKind::Hearth | PartKind::Crate | PartKind::Flag) && e.d.is_empty() { d.notes.push(format!("Only buildings have a {}.", e.word())); continue; }
        if pu.neg { for (k, v) in &e.d { if *v > 0 { d.zero(*k); } } if let Creation::Species(s) = &mut d.c { make::apply_part(&mut s.body, part, 0, 1.0); } d.notes.push(format!("No {}.", e.word())); let (a, _) = e.stem(); d.mods.push((1, 50, Stem::new(&format!("no{a}"), &format!("no{a}")))); continue; }
        let scale = pu.adjs.iter().filter(|u| u.e.x > 0).map(|u| u.e.x as f32 / 100.0).fold(1.0, |a, b| a * b);
        for (k, v) in &e.d { d.add(*k, (*v as f32 * scale.clamp(0.5, 1.6)) as i16); }
        if let Creation::Species(s) = &mut d.c { make::apply_part(&mut s.body, part, pu.num.unwrap_or(if part == PartKind::Eyes { 2 } else if part == PartKind::Horns { 2 } else { 1 }), scale); if part == PartKind::Eyes && pu.adjs.iter().any(|u| u.e.d.iter().any(|x| x.0 == P::Glow)) { s.body.glow_eyes = true; } }
        for u in &pu.adjs { if u.e.x == 0 || !u.e.d.is_empty() { let before = d.mods.len(); let mut u2 = u.clone(); u2.neg = false; if part == PartKind::Eyes { continue; } apply_adj(d, &u2, 0.4); d.mods.truncate(before); } }
        if let Some(c) = pu.colour { if d.colours.is_empty() { d.colours.push(make::look(&d.c).base); } d.colours.push(c); }
        let (a, b) = e.stem(); d.mods.push((1, 60, Stem::new(a, b)));
    }

    // Describing words.
    for c in &p.head.colours { d.colours.push(*c); }
    let consumable = matches!(&d.c, Creation::Item(i) if matches!(i.role, ItemRole::Food | ItemRole::Armor | ItemRole::Shield | ItemRole::Curio | ItemRole::Focus | ItemRole::Book));
    let you = Target { sel: Sel::kind(Kinds::LIVING), thing: None, label: "you".into(), who: Some(Who::Owner), living: true };
    let all_adjs: Vec<(AdjUse, bool)> = p.head.adjs.iter().map(|u| (u.clone(), false)).chain(p.of_adjs.iter().map(|u| (u.clone(), true))).collect();
    for (u, of) in &all_adjs {
        let creature_only = !u.e.d.is_empty() && u.e.d.iter().all(|x| !make::legal(ThingKind::Item, x.0) && make::legal(ThingKind::Creature, x.0)) || (!u.e.set.is_empty() && u.e.d.is_empty() && u.e.set.iter().all(|x| !make::legal(ThingKind::Item, x.0)));
        if kind == ThingKind::Item && !u.neg && (consumable || *of) && (creature_only || (*of && u.e.act.is_some())) {
            if let Some(act) = cause_act(u) { let mut cl = Clause::of(act, (50.0 * u.mult).clamp(10.0, 100.0) as u8); cl.target = Some(you.clone()); if d.behave(&cl, reg, true) { let (a, b) = u.e.stem(); d.mods.push((2, 60, Stem::new(a, b))); continue; } }
        }
        if !apply_adj(d, u, 1.0) && !u.neg { d.notes.push(format!("\"{}\" means little for a {}.", u.e.word(), kind.label().to_lowercase())); }
        else if kind != ThingKind::Creature && (u.e.set.iter().any(|x| x.0 == P::Size) || u.e.d.iter().any(|x| x.0 == P::Size)) { d.notes.push(format!("A {} is always the same size; \"{}\" changed its weight instead.", kind.label().to_lowercase(), u.e.word())); if u.e.set.iter().any(|x| x.0 == P::Size && x.1 < 30) { d.add(P::Mass, -20); } }
    }

    // Clauses.
    let mut conditional: Vec<String> = Vec::new();
    for (ci, c) in p.clauses.iter().enumerate() {
        let whens: Vec<(When, Option<Target>)> = c.whens.iter().map(|(w, np)| (*w, target_of(np, lx, reg))).collect();
        let pw = |base: i16, m: f32| ((if base > 0 { base } else { 50 }) as f32 * m).clamp(10.0, 100.0) as u8;
        // "is fast at night": a creature can change with the hour, other things cannot.
        if !c.adjs.is_empty() {
            let timed = !whens.is_empty() && c.verb.is_none() && !c.causative;
            for u in &c.adjs {
                if timed && kind == ThingKind::Creature && !u.neg && let Some((prop, dv)) = u.e.d.iter().copied().max_by_key(|x| x.1.abs()) {
                    let mut ok = false;
                    for (w, t) in &whens { if let Some(r) = self_mod(*w, t.as_ref().map(|t| t.sel.clone()), prop, (dv as f32 * u.mult) as i16, reg) { d.explicit.push(r); ok = true; conditional.push(format!("becomes {} {}", u.e.word(), w.label(t.as_ref().map(|t| t.label.as_str()).unwrap_or(""), kind))); } }
                    if ok { let (a, b) = u.e.stem(); d.mods.push((2, 40, Stem::new(a, b))); continue; }
                }
                if timed && kind != ThingKind::Creature && !u.neg { d.notes.push(format!("A {} cannot change with the hour, so it is always {}.", kind.label().to_lowercase(), u.e.word())); }
                if !apply_adj(d, u, 1.0) && !u.neg { d.notes.push(format!("\"{}\" means little for a {}.", u.e.word(), kind.label().to_lowercase())); }
            }
        }
        if c.causative {
            let victim = target_of(&c.target, lx, reg);
            let (act, base): (Option<Act>, i16) = if let Some(u) = &c.result { (cause_act(u), (50.0 * u.mult) as i16) } else if let Some(v) = c.verb { (v.act.or_else(|| v.d.iter().copied().max_by_key(|x| x.1.abs()).map(|(k, dv)| Act::Mod(k, dv.clamp(-100, 100) as i8))), v.x) } else if let Some(n) = c.result_noun { (weather_act(n), 50) } else if things[ci].is_some() { (Some(if things[ci].unwrap().kind == ThingKind::Creature { Act::Spawn } else { Act::Drop }), 50) } else { (c.target.nouns.last().and_then(|n| weather_act(n)), 50) };
            let Some(act) = act else { d.notes.push(format!("I could not tell what it should make {} do.", if c.target.is_empty() { "things".to_string() } else { c.target.label() })); continue };
            let mut cl = Clause::of(act, pw(base, c.mult)); cl.whens = whens; cl.chance = c.chance;
            match act {
                Act::Spawn | Act::Drop => cl.target = things[ci].map(|t| Target { thing: Some(t), label: reg.name(t).to_lowercase(), ..Default::default() }),
                Act::Rain | Act::Storm | Act::Snow | Act::Fog | Act::Clear => { if let Some(n) = c.into.nouns.last() { rain_of(d, n, lx, reg); if kind == ThingKind::Spell { continue; } } }
                _ => cl.target = victim.or_else(|| if kind == ThingKind::Item { Some(you.clone()) } else { None }),
            }
            if let Some(u) = &c.result { let (a, b) = u.e.stem(); d.mods.push((2, 70, Stem::new(a, b))); } else if let Some(v) = c.verb { let (a, b) = v.stem(); d.mods.push((3, 50, Stem::new(a, b))); }
            d.behave(&cl, reg, true);
            continue;
        }
        let Some(v) = c.verb else { continue };
        let (a, b) = v.stem();
        if c.neg {
            for (k, dv) in &v.d { if *dv > 0 { d.zero(*k); } }
            if let Some(act) = v.act { negate(d, act, reg); }
            d.does.push(format!("never {}", plain_verb(v.word()))); d.mods.push((3, 40, Stem::new(&format!("un{a}"), &format!("un{b}")))); continue;
        }
        for (k, dv) in &v.d { d.add(*k, (*dv as f32 * c.mult) as i16); }
        d.mods.push((3, 50, Stem::new(a, b)));
        let Some(act) = v.act else { if v.d.iter().all(|x| !make::legal(kind, x.0)) && !v.d.is_empty() { d.notes.push(format!("A {} cannot {}.", kind.label().to_lowercase(), plain_verb(v.word()))); } continue };
        let mut cl = Clause::of(act, pw(v.x, c.mult)); cl.whens = whens; cl.chance = c.chance; cl.participle = c.participle;
        cl.target = target_of(&c.target, lx, reg); cl.into = target_of(&c.into, lx, reg);
        match act {
            Act::Drop | Act::Spawn | Act::Trail => {
                if let Some(t) = things[ci] { let l = if c.target.label().is_empty() { reg.name(t).to_lowercase() } else { c.target.label() }; cl.act = match (act, t.kind) { (Act::Drop, ThingKind::Creature) => Act::Spawn, (Act::Spawn, ThingKind::Item | ThingKind::Block) => Act::Drop, _ => act }; cl.target = Some(Target { thing: Some(t), label: l, ..Default::default() }); }
                else if act == Act::Trail && cl.target.is_none() { cl.act = Act::Ooze; }
                else if act == Act::Spawn && cl.target.is_none() && kind == ThingKind::Creature { cl.act = Act::Split; }
            }
            Act::Transform => { if let Some(t) = things[ci] { cl.into = Some(Target { thing: Some(t), label: if c.into.label().is_empty() { reg.name(t).to_lowercase() } else { c.into.label() }, ..Default::default() }); } }
            Act::Rain | Act::Storm | Act::Snow | Act::Fog | Act::Clear => { if let Some(n) = c.target.nouns.last() { rain_of(d, n, lx, reg); cl.target = None; if kind == ThingKind::Spell { continue; } } }
            _ => {}
        }
        if c.target.is_empty() && !c.target.unknown.is_empty() { d.notes.push(format!("I do not know what \"{}\" is, so it {} whatever it can.", c.target.unknown.join(" "), cl.act.verb())); }
        d.behave(&cl, reg, true);
    }
    for s in conditional { d.does.push(s); }
    for (w, _) in &p.loose_whens { d.notes.push(format!("Nothing was said to happen {}.", w.label("", kind))); }

}
/// An empty thing of a kind wearing everything the sentence said, for reading back as a law.
pub fn sketch(p: &Parsed, kind: ThingKind, reg: &Registry, lx: &Lexicon) -> Draft {
    let mut d = Draft::start(make::blank(kind, 1), Stem::default(), 1); d.inherited.clear();
    let things: Vec<Option<Thing>> = p.clauses.iter().map(|c| { let np = if c.verb.and_then(|v| v.act) == Some(Act::Transform) { &c.into } else { &c.target }; np.nouns.last().and_then(|n| { let k = lx.kind_of(n); [n.base, lx.root(n).base].into_iter().find(|b| b.is_some() && reg.exists(Thing { kind: k, key: *b })).map(|b| Thing { kind: k, key: b }).or_else(|| nearest(n, k, lx, reg)) }) }).collect();
    dress(&mut d, p, &things, kind, reg, lx); d
}

fn article(s: &str) -> String { if s.ends_with('s') && !s.ends_with("ss") { s.to_string() } else if s.starts_with(['a', 'e', 'i', 'o', 'u']) { format!("an {s}") } else { format!("a {s}") } }
fn plain_verb(w: &str) -> String { w.to_string() }

/// "makes you fast": the act behind a describing word.
fn cause_act(u: &AdjUse) -> Option<Act> {
    if let Some(a) = u.e.act { return Some(match (a, u.neg) { (Act::Mod(p, v), true) => Act::Mod(p, -v), (a, _) => a }); }
    let (p, v) = u.e.d.iter().copied().filter(|x| make::legal(ThingKind::Creature, x.0)).max_by_key(|x| x.1.abs()).or_else(|| u.e.set.iter().find(|x| make::legal(ThingKind::Creature, x.0)).map(|(p, v)| (*p, if *v < 50 { -40 } else { 40 })))?;
    let v = (v as f32 * u.mult).clamp(-100.0, 100.0) as i8;
    Some(Act::Mod(p, if u.neg { -v } else { v }))
}
fn weather_act(n: &Lex) -> Option<Act> { match n.word() { "snow" | "blizzard" => Some(Act::Snow), "fog" | "mist" => Some(Act::Fog), "storm" | "thunder" | "lightning" | "thunderstorm" => Some(Act::Storm), "sun" | "sunshine" | "sunlight" => Some(Act::Clear), "rain" | "water" => Some(Act::Rain), "fire" | "flame" => Some(Act::Ignite), "ice" | "frost" => Some(Act::Freeze), "music" | "song" => Some(Act::Sing), _ => None } }
/// "rains fire": the thing rained is folded in; a spell takes the Rain form.
fn rain_of(d: &mut Draft, n: &'static Lex, lx: &Lexicon, reg: &Registry) {
    if matches!(n.word(), "water" | "rain") { return; }
    let mc = make::archetype(n, lx, reg);
    if let Creation::Spell(s) = &mut d.c { s.form = SpellForm::Rain; s.radius = 6; d.head = Stem::one("rain"); d.mods.retain(|m| m.2.front != "rain"); }
    d.absorb(&mc, reg); let (a, b) = n.stem(); d.mods.push((0, 100, Stem::new(a, b)));
    if !matches!(d.c, Creation::Spell(_)) { for (act, val) in make::payload(&make::props(&mc)).into_iter().take(1) { let mut cl = Clause::of(act, val); cl.whens.push((When::Rain, None)); d.behave(&cl, reg, true); } }
}
/// A creature changing itself at some hour or in some weather.
fn self_mod(w: When, sel: Option<Sel>, prop: Prop, dv: i16, reg: &Registry) -> Option<Rule> {
    let cl = Clause { act: Act::Mod(prop, 0), whens: vec![(w, None)], target: None, into: None, power: 50, chance: 0, participle: false };
    let _ = cl;
    let v = dv.unsigned_abs().min(100) as u8; let op = if dv >= 0 { Math::Add } else { Math::Sub };
    let fxs = Effect::Fx { fx: Sym::new("glow_motes"), sound: Sym::NONE };
    let host = acts::Host { kind: ThingKind::Creature, role: ItemRole::Material, slot: ArmorSlot::None, form: SpellForm::Touch, radius: 0, reg };
    let mut r = match acts::when_parts(w, sel, &host) { (Some(t), _) => Rule::new(t, &[], &[Effect::ModProp { who: Who::Me, prop, op, v, dur: 9000 }, fxs]), (None, Some(c)) => Rule::new(Trigger::Every { ticks: 100 }, &[c], &[Effect::ModProp { who: Who::Me, prop, op, v, dur: 110 }]), _ => return None };
    validate::rule(&mut r, ThingKind::Creature, reg).ok().map(|_| r)
}
/// "never burns", "does not sink": the opposite of a behaviour, as properties.
fn negate(d: &mut Draft, act: Act, reg: &Registry) {
    match act {
        Act::Ignite | Act::Smoke => { d.zero(P::Flammable); d.zero(P::Fuel); }
        Act::Melt => d.zero(P::Meltable), Act::Freeze => d.zero(P::Freezable), Act::Explode => d.zero(P::Explosive), Act::Spread => { d.zero(P::Spread); d.zero(P::Breeds); }
        Act::Hunt | Act::Harm => { d.zero(P::Aggressive); } Act::Flee => { d.zero(P::Fearful); d.add(P::Aggressive, 10); } Act::Eat => d.zero(P::Hunger), Act::Sleep => { d.zero(P::Nocturnal); d.add(P::Senses, 20); }
        Act::Wither | Act::Corrode => d.zero(P::Decay), Act::Sing | Act::Howl | Act::Squeak => { d.zero(P::Loud); d.add(P::Stealth, 20); } Act::Break => { d.zero(P::Brittle); d.add(P::Hard, 20); }
        Act::Die | Act::Vanish => {
            d.zero(P::Aging); d.zero(P::Decay); d.add(P::Armor, 30);
            if d.kind() == ThingKind::Creature { d.add(P::Alive, 20); let mut r = Rule::new(Trigger::Hurt, &[Cond::Health { who: Who::Me, cmp: Cmp::Le, pct: 30 }], &[Effect::Heal { who: Who::Me, amount: 40 }, Effect::Fx { fx: Sym::new("heal"), sound: Sym::new("levelup") }]).cooldown(200); if validate::rule(&mut r, ThingKind::Creature, reg).is_ok() { d.explicit.push(r); } } else { d.add(P::Hard, 30); d.zero(P::Brittle); d.zero(P::Flammable); }
        }
        _ => for (k, _) in acts::own_props(act, d.kind()) { d.zero(*k); },
    }
}

fn building_from(p: &Parsed, head: Option<&'static Lex>, mods: &[&'static Lex], text: &str, seed: u64, reg: &Registry, lx: &Lexicon) -> Result<Made, String> {
    let tpl = head.and_then(|h| h.tpl.or(lx.root(h).tpl)).unwrap_or(Tpl::House);
    let mut s = building::Spec::new(tpl); s.seed = seed;
    let mut notes: Vec<String> = Vec::new(); let mut label: Option<String> = None;
    for u in p.head.adjs.iter().chain(&p.of_adjs) {
        if u.neg { continue; }
        let k = if u.e.x > 0 { u.e.x as f32 / 100.0 } else { 1.0 }; let k = 1.0 + (k - 1.0) * u.mult.min(2.0);
        if u.e.tags.contains(&Sym::new("tall")) { s.tall *= k; } else if u.e.tags.contains(&Sym::new("wide")) { s.wide *= k; } else if u.e.x > 0 { s.scale *= k; } else if label.is_none() { notes.push(format!("\"{}\" does not change a building.", u.e.word())); continue; }
        if label.is_none() { label = Some(u.e.word().to_string()); }
    }
    let block_of = |e: &'static Lex, notes: &mut Vec<String>| -> Option<Sym> {
        let k = lx.kind_of(e); let c = make::archetype(e, lx, reg);
        if k == ThingKind::Block && reg.block_ix.contains_key(&c.thing().key) && reg.bprops(reg.block_id(c.thing().key)).get(P::Solid) >= 50 { return Some(c.thing().key); }
        if let Creation::Item(i) = &c && reg.block_ix.contains_key(&i.places) { return Some(i.places); }
        let near = building::nearest_block(&make::props(&c), make::look(&c), reg)?;
        notes.push(format!("{} cannot be built with here; {} is the closest that can.", naming::title(e.word()), reg.name(Thing::block(near)).to_lowercase())); Some(near)
    };
    let mut mat_word: Option<String> = None;
    for m in mods { if lx.kind_of(m) == ThingKind::Creature { s.figure = match make::archetype(m, lx, reg) { Creation::Species(sp) => sp.body.plan, _ => BodyPlan::Person }; if tpl == Tpl::Statue { mat_word.get_or_insert(m.word().to_string()); } continue; } if s.wall.is_none() && let Some(b) = block_of(m, &mut notes) { s.wall = Some(b); mat_word = Some(m.word().to_string()); } }
    if s.wall.is_none() && let Some(c) = p.head.colours.first() && let Some(b) = building::nearest_by_colour(*c, reg) { s.wall = Some(b); notes.push(format!("{} is the closest building block to that colour.", reg.name(Thing::block(b)))); mat_word = p.toks.iter().find(|t| t.lex.is_some_and(|e| e.c == Class::Colour)).map(|t| t.text.clone()); }
    for pu in &p.parts {
        let Some(part) = pu.e.part else { continue };
        if pu.neg { s.without.push(part); continue; }
        if matches!(part, PartKind::Roof | PartKind::Floor | PartKind::Wall) {
            let b = pu.material.and_then(|m| block_of(m, &mut notes)).or_else(|| pu.colour.and_then(|c| building::nearest_by_colour(c, reg)));
            if let Some(b) = b { match part { PartKind::Roof => s.roof = Some(b), PartKind::Floor => s.floor = Some(b), _ => s.wall = Some(b) } if pu.colour.is_some() && pu.material.is_none() { notes.push(format!("{} is the closest block to that colour for the {}.", reg.name(Thing::block(b)), pu.e.word())); } }
        }
        s.with.push(part);
    }
    if !p.clauses.is_empty() { notes.push("A building just stands there: what it should do was left out. Describe a block or creature to put inside it.".into()); }
    let b = building::construct(&s, reg);
    let tword = head.map(|h| h.word()).unwrap_or("house");
    let name = match (&p.name, &mat_word, &label) { (Some(n), _, _) => n.clone(), (None, Some(m), _) => naming::title(&format!("{m} {tword}")), (None, None, Some(l)) => naming::title(&format!("{l} {tword}")), _ => naming::title(tword) };
    let words = tokens(text, 48).join(" ");
    let (name, key) = naming::unique(&name, |k| match reg.structure(k) { Some(st) => !matches!(&st.origin, Origin::Player { words: w2, .. } if *w2 == words), None => false });
    let mut def = b.def; def.key = key; def.name = name; def.tags = vec![Sym::new("built")]; def.origin = Origin::Player { parents: vec![], words };
    let (x, y, z) = def.size;
    let mut out = vec![format!("Building: {} {x} wide, {y} tall, {z} deep, about {} blocks.", article(tword), b.blocks), format!("Walls of {}{}.", reg.name(Thing::block(b.wall)).to_lowercase(), if b.roof != b.wall && matches!(tpl, Tpl::House | Tpl::Hut | Tpl::Barn | Tpl::Well | Tpl::Temple | Tpl::Lighthouse | Tpl::Windmill) { format!(", roof of {}", reg.name(Thing::block(b.roof)).to_lowercase()) } else { String::new() })];
    if !b.features.is_empty() { out.push(format!("It has {}.", b.features.join(", "))); }
    out.append(&mut notes);
    if !b.missing.is_empty() { out.push(format!("This world has no {}; those parts are left open.", b.missing.iter().map(|k| k.as_str().replace('_', " ")).collect::<Vec<_>>().join(", "))); }
    let unknown: Vec<String> = p.toks.iter().filter(|t| !t.used && !t.comma).map(|t| t.text.clone()).collect();
    if !unknown.is_empty() { out.push(format!("I did not understand: {}.", unknown.join(", "))); }
    let color = reg.look(Thing::block(b.wall)).base;
    let mut c = Creation::Building(def); validate::creation(&mut c, reg).map_err(|e| e.0)?;
    Ok(Made { creation: c, instability: 0, color, notes: out, words: p.toks.iter().filter(|t| !t.comma).map(|t| (t.text.clone(), t.used)).collect() })
}
