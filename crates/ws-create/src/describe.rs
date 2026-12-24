//! `describe`: any English sentence makes a block, creature, item, spell or building. No AI needed.
//! One left-to-right pass over the words: a noun phrase (the thing), then "with" parts, "made of" materials and "that ..." clauses.
use crate::{acts::{self, Act, Clause, Style, Target, When}, building, color, hear::{self, Known}, lexicon::{lexicon, tokens, Class, Hit, Lex, Lexicon, LinkKind, Mat, PartKind, Tpl}, make::{self, Draft}, naming::{self, Stem}, Made};
use ws_types::*;
use Prop as P;

#[derive(Clone)]
pub struct Tok { pub text: String, pub lex: Option<&'static Lex>, pub hit: Hit, pub used: bool, pub comma: bool, pub num: Option<i16> }
#[derive(Clone)]
pub struct AdjUse { pub e: &'static Lex, pub mult: f32, pub neg: bool }
#[derive(Clone, Default)]
pub struct Np { pub adjs: Vec<AdjUse>, pub colours: Vec<u32>, pub nouns: Vec<&'static Lex>, /** the nouns as typed */ pub surf: Vec<String>, pub group: Option<&'static Lex>, pub kind: Option<ThingKind>, pub unknown: Vec<String>, pub text: Vec<String> }
impl Np {
    pub fn is_empty(&self) -> bool { self.nouns.is_empty() && self.group.is_none() && self.kind.is_none() && self.adjs.is_empty() }
    pub fn label(&self) -> String { self.text.join(" ") }
    fn noun(&mut self, e: &'static Lex, s: &str) { self.nouns.push(e); self.surf.push(s.to_string()); self.text.push(s.to_string()); }
}
#[derive(Clone)]
pub struct PartUse { pub e: &'static Lex, pub adjs: Vec<AdjUse>, pub colour: Option<u32>, pub material: Option<&'static Lex>, pub num: Option<i16>, pub neg: bool }
#[derive(Clone, Default)]
pub struct ClauseP { pub verb: Option<&'static Lex>, pub said: String, pub participle: bool, pub neg: bool, pub mult: f32, pub whens: Vec<(When, Np)>, pub target: Np, pub into: Np, pub chance: u16, pub adjs: Vec<AdjUse>, pub causative: bool, pub result: Option<AdjUse>, pub result_noun: Option<&'static Lex> }
impl ClauseP { fn empty(&self) -> bool { self.verb.is_none() && self.adjs.is_empty() && !self.causative && self.target.is_empty() } }
#[derive(Default)]
pub struct Parsed { pub kind: Option<&'static Lex>, pub head: Np, pub materials: Vec<(&'static Lex, String)>, /** materials that are a body part of a creature ("turtle shell"), not the living thing */ pub dead: Vec<usize>, pub of_adjs: Vec<AdjUse>, pub parts: Vec<PartUse>, pub clauses: Vec<ClauseP>, pub name: Option<String>, pub toks: Vec<Tok>, pub loose_whens: Vec<(When, Np)> }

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
    let mut cur: Option<ClauseP> = None; let mut pend_adjs: Vec<AdjUse> = vec![]; let mut pend_col: Option<u32> = None; let mut pend_mat: Option<(&'static Lex, String)> = None;
    let mut pend_whens: Vec<(When, Np)> = vec![]; let mut wdest = Dest::Loose; let mut after_and = false; let mut pend_chance = 0u16;
    // What kind of naming word comes next, skipping describing words.
    let next = |i: usize| -> Option<Class> { toks[i + 1..].iter().find_map(|t| match t.lex { None if t.comma => Some(Class::Link), None if t.num.is_some() => None, None => Some(Class::Noun), Some(e) => match e.c { Class::Glue | Class::Quant | Class::Adj | Class::Colour | Class::Num => None, c => Some(c) } }) };
    macro_rules! flush { () => { if let Some(c) = cur.take() { if !c.empty() || !c.whens.is_empty() { p.clauses.push(c); } } }; }
    macro_rules! np { ($c:expr) => { match fill { Fill::Target => Some(&mut $c.target), Fill::Into => Some(&mut $c.into), _ => None } }; }
    macro_rules! when_np { () => { match wdest { Dest::Cur => cur.as_mut().and_then(|c| c.whens.last_mut()), Dest::Last => p.clauses.last_mut().and_then(|c| c.whens.last_mut()), Dest::Loose => pend_whens.last_mut() } }; }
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
            Class::Glue | Class::Alias | Class::Echo => {}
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
                // "slows enemies", "calms beasts": a describing word used as a doing word.
                if e.obj && t.hit.plural && matches!(next(i), Some(Class::Noun | Class::Group | Class::Kind)) && !matches!(fill, Fill::Target | Fill::Into | Fill::WhenObj | Fill::Part) { flush!(); clause_mode = true; cur = Some(ClauseP { causative: true, result: Some(u), mult: 1.0, ..Default::default() }); fill = Fill::Target; i += 1; continue; }
                match fill {
                    Fill::Part => if next(i) == Some(Class::Part) { pend_adjs.push(u) } else { p.head.adjs.push(u) },
                    Fill::Material => p.of_adjs.push(u),
                    Fill::Target | Fill::Into => { if let Some(c) = cur.as_mut() { if c.causative && c.result.is_none() && (!c.target.is_empty() || fill == Fill::Into || next(i) != Some(Class::Noun) && next(i) != Some(Class::Group)) { c.result = Some(u); fill = Fill::None; } else if let Some(n) = np!(c) { n.adjs.push(u); n.text.push(surface); } } }
                    Fill::WhenObj => { if let Some(l) = when_np!() { l.1.adjs.push(u); l.1.text.push(surface); } }
                    // A describing word after the thing it describes says what the thing is or does: "a fox glows in the dark".
                    _ => { if !clause_mode && fill == Fill::Head && (!p.head.nouns.is_empty() || p.head.group.is_some()) && !matches!(next(i), Some(Class::Noun | Class::Part | Class::Kind)) { clause_mode = true; fill = Fill::None; }
                        if clause_mode { cur.get_or_insert_with(|| ClauseP { mult: 1.0, ..Default::default() }).adjs.push(u) } else if next(i) == Some(Class::Part) && !p.head.nouns.is_empty() { pend_adjs.push(u) } else { p.head.adjs.push(u) } }
                }
            }
            Class::Noun | Class::Group => {
                let is_group = e.c == Class::Group;
                match fill {
                    Fill::Head if !clause_mode => { if is_group { p.head.group = Some(e); p.head.text.push(surface); } else { p.head.noun(e, &surface); } }
                    Fill::Material => if !is_group { p.materials.push((e, surface)) },
                    Fill::Part => if !is_group { if next(i) == Some(Class::Part) { pend_mat = Some((e, surface)) } else { p.materials.push((e, surface)) } },
                    Fill::Target | Fill::Into => { if let Some(c) = cur.as_mut() { if c.causative && c.result.is_none() && c.result_noun.is_none() && c.verb.is_none() && !c.target.is_empty() && !is_group && fill == Fill::Target && c.target.nouns.is_empty() { c.result_noun = Some(e); } else if let Some(n) = np!(c) { if is_group { n.group = Some(e); n.text.push(surface); } else { n.noun(e, &surface); } } } }
                    Fill::WhenObj => { if let Some(l) = when_np!() { if is_group { l.1.group = Some(e); l.1.text.push(surface); } else { l.1.noun(e, &surface); } } }
                    _ => {
                        // "eats wood and stone": a second target repeats the verb.
                        let prev = cur.as_ref().or(p.clauses.last()).filter(|c| c.verb.is_some() && !c.causative && after_and).cloned();
                        if let Some(mut c2) = prev { flush!(); c2.target = Np::default(); c2.into = Np::default(); if is_group { c2.target.group = Some(e); c2.target.text.push(surface); } else { c2.target.noun(e, &surface); } cur = Some(c2); fill = Fill::Target; }
                        else if !is_group { if clause_mode { p.materials.push((e, surface)); } else { p.head.noun(e, &surface); } } else { used[i] = false; }
                    }
                }
                after_and = false;
            }
            Class::Part => {
                let place = if !clause_mode && fill == Fill::Head && p.head.nouns.is_empty() && e.d.is_empty() { match e.part { Some(PartKind::Garden) => lx.exact("park"), Some(PartKind::Turret) => lx.exact("tower"), Some(PartKind::Wall) => lx.exact("wall"), _ => None } } else { None };
                if let Some(n) = place { p.head.noun(n, &surface); }
                else if matches!(fill, Fill::Target | Fill::Into | Fill::WhenObj) { if let Some(c) = cur.as_mut() && let Some(n) = np!(c) { n.text.push(surface); } }
                // "made of turtle shell": the part of a creature, not the creature.
                else if fill == Fill::Material && p.materials.last().is_some_and(|m| lx.kind_of(m.0) == ThingKind::Creature) && pend_adjs.is_empty() { p.dead.push(p.materials.len() - 1); if e.d.iter().any(|(k, v)| *v > 0 && matches!(k, P::Armor | P::Sharp)) { p.of_adjs.push(AdjUse { e, mult: 0.6, neg: false }); } }
                else { p.parts.push(PartUse { e, adjs: std::mem::take(&mut pend_adjs), colour: pend_col.take(), material: pend_mat.take().map(|m| m.0), num: num.take(), neg: neg ^ t.hit.negated }); neg = false; mult = 1.0; }
            }
            Class::Kind => match fill {
                Fill::Target | Fill::Into => { if let Some(c) = cur.as_mut() && let Some(n) = np!(c) { n.kind = e.k; n.text.push(surface); } }
                Fill::Head if !clause_mode => { if p.kind.is_none() || (p.kind.is_some_and(|k| k.k == e.k) && e.form.is_some()) { p.kind = Some(e); } }
                Fill::WhenObj => { if let Some(l) = when_np!() { l.1.kind = e.k; l.1.text.push(surface); } }
                _ => {}
            },
            Class::Link => match e.link.unwrap_or(LinkKind::And) {
                LinkKind::That => { flush!(); clause_mode = true; fill = Fill::None; }
                LinkKind::With | LinkKind::Has => { if clause_mode { flush!(); } fill = Fill::Part; }
                LinkKind::Without => { if clause_mode { flush!(); } fill = Fill::Part; neg = true; }
                LinkKind::Of => if !matches!(fill, Fill::Target | Fill::Into | Fill::WhenObj) { fill = Fill::Material; },
                LinkKind::Like => fill = Fill::Material,
                LinkKind::And => { if matches!(fill, Fill::Target | Fill::Into | Fill::WhenObj | Fill::None) && clause_mode { after_and = true; fill = Fill::None; } }
                LinkKind::Is => { if cur.as_ref().is_some_and(|c| c.verb.is_some() || c.causative) { flush!(); } clause_mode = true; cur.get_or_insert_with(|| ClauseP { mult: 1.0, ..Default::default() }); fill = Fill::None; }
                LinkKind::Into => if cur.is_some() { fill = Fill::Into },
                LinkKind::Called => { let mut name = Vec::new(); let mut j = i + 1; while j < toks.len() && name.len() < 3 && !toks[j].comma && !toks[j].lex.is_some_and(|x| matches!(x.c, Class::Link | Class::When)) { name.push(toks[j].text.clone()); j += 1; } if !name.is_empty() { p.name = Some(naming::title(&name.join(" "))); } i = j; continue; }
                LinkKind::Make => { flush!(); clause_mode = true; let mut c = ClauseP { causative: true, mult, neg, chance: pend_chance, ..Default::default() }; c.whens.append(&mut pend_whens); cur = Some(c); mult = 1.0; neg = false; pend_chance = 0; fill = Fill::Target; }
            },
            Class::Verb => {
                let part = t.hit.participle; let n = neg ^ t.hit.negated;
                let pre = !clause_mode && fill == Fill::Head && matches!(next(i), Some(Class::Noun | Class::Kind)) && ((part && p.head.group.is_none()) || (p.head.nouns.is_empty() && p.head.group.is_none() && p.kind.is_none()));
                // "knocks enemies into the air": the second phrase finishes the first verb.
                let finishes = e.act == Some(Act::Launch) && surface.contains(' ') && cur.as_ref().is_some_and(|c| c.verb.is_some_and(|v| matches!(v.act, Some(Act::Push | Act::Launch | Act::Mod(P::Levity | P::Flying, _)))));
                if finishes { let c = cur.as_mut().unwrap(); c.verb = Some(e); fill = Fill::None; }
                else if pre || fill == Fill::Material { p.clauses.push(ClauseP { verb: Some(e), said: surface, participle: part && pre, neg: n, mult, ..Default::default() }); }
                else if cur.as_ref().is_some_and(|c| c.causative && c.verb.is_none() && c.result.is_none() && c.result_noun.is_none()) { let c = cur.as_mut().unwrap(); c.verb = Some(e); c.said = surface; c.neg |= n; fill = Fill::Into; }
                else { flush!(); clause_mode = true; let mut c = ClauseP { verb: Some(e), said: surface, participle: false, neg: n, mult, chance: pend_chance, ..Default::default() }; c.whens.append(&mut pend_whens); cur = Some(c); fill = Fill::Target; pend_chance = 0; }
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
    // "healing rain", "fire rain": weather with nothing else to be is a rain spell.
    if p.kind.is_none_or(|k| k.k == Some(ThingKind::Spell) && k.form.is_none()) && p.head.nouns.is_empty() && p.clauses.len() == 1 && p.clauses[0].verb.is_some_and(|v| v.act == Some(Act::Rain)) && p.clauses[0].target.is_empty() && !p.clauses[0].causative && (!p.head.adjs.is_empty() || !p.materials.is_empty() || !p.of_adjs.is_empty()) && let Some(k) = lx.exact("rain of") { p.kind = Some(k); p.clauses.clear(); }
    // "freezes water nearby", "heals everyone nearby": where, not when
    for c in p.clauses.iter_mut().filter(|c| c.verb.is_some() || c.causative) { c.whens.retain(|w| !(w.0 == When::Near && w.1.is_empty() && !c.target.is_empty())); }
    p.toks = toks; for (t, u) in p.toks.iter_mut().zip(used) { t.used = u; }
    p
}

// ---------- from parse to things ----------
pub fn noun_sel(e: &'static Lex, lx: &Lexicon, reg: &Registry) -> (Sel, bool) {
    let kind = lx.kind_of(e); let living = kind == ThingKind::Creature;
    if let Some(s) = &e.sel { return (s.clone(), s.kinds.0 & Kinds::LIVING.0 != 0 && s.kinds.0 & Kinds::BLOCK.0 == 0); }
    let r = lx.root(e);
    for b in [e.base, r.base] { if b.is_some() && reg.exists(Thing { kind, key: b }) { return (Sel { kinds: match kind { ThingKind::Creature => Kinds::CREATURE, ThingKind::Item => Kinds::ITEM, _ => Kinds(0) }, id: b, ..Default::default() }, living); } }
    let arch = make::props(&make::archetype(e, lx, reg));
    let mut s = Sel::kind(match kind { ThingKind::Creature => Kinds::CREATURE, ThingKind::Item => Kinds::ITEM, _ => Kinds::BLOCK });
    let tags: Vec<Sym> = r.tags.iter().chain(&e.tags).copied().collect();
    if let Some(t) = tags.first() { s.tag = *t; return (s, living); }
    const ID: &[Prop] = &[P::Heat, P::Cold, P::Fluid, P::Glow, P::Flammable, P::Toxic, P::Value, P::Edible, P::Charged, P::Flying, P::Swimming, P::Aggressive, P::Hard];
    let mut top: Vec<(Prop, u8)> = ID.iter().map(|k| (*k, arch.get(*k))).filter(|x| x.1 >= 40).collect(); top.sort_by_key(|x| std::cmp::Reverse(x.1));
    for (k, v) in top.into_iter().take(2) { s = s.needs(k, Cmp::Ge, v / 2); }
    (s, living)
}
fn adj_need(u: &AdjUse) -> Option<(Prop, Cmp, u8)> {
    let (p, v) = u.e.d.iter().copied().max_by_key(|x| x.1.abs()).or_else(|| u.e.set.first().map(|(p, v)| (*p, *v as i16 - 50)))?;
    Some(if (v > 0) != u.neg { (p, Cmp::Ge, 30) } else { (p, Cmp::Le, 10) })
}
fn known(n: &'static Lex, lx: &Lexicon, reg: &Registry) -> Option<Thing> { let k = lx.kind_of(n); [n.base, lx.root(n).base].into_iter().find(|b| b.is_some() && reg.exists(Thing { kind: k, key: *b })).map(|b| Thing { kind: k, key: b }) }
pub(crate) fn target_of(np: &Np, lx: &Lexicon, reg: &Registry) -> Option<Target> {
    if np.is_empty() { return None; }
    let mut who = None; let mut block = false;
    let (mut sel, mut living) = if let Some(n) = np.nouns.last() { block = lx.kind_of(n) == ThingKind::Block; noun_sel(n, lx, reg) } else if let Some(g) = np.group { who = g.who; let s = g.sel.clone().unwrap_or_default(); block = s.kinds == Kinds::BLOCK; let l = s.kinds.0 & Kinds::LIVING.0 != 0 && s.kinds.0 & Kinds::BLOCK.0 == 0; (s, l) } else if let Some(k) = np.kind { block = k == ThingKind::Block; (Sel::kind(match k { ThingKind::Creature => Kinds(6), ThingKind::Item => Kinds::ITEM, ThingKind::Spell => Kinds::SPELL, _ => Kinds::BLOCK }), k == ThingKind::Creature) } else { (Sel::default(), false) };
    for u in np.adjs.iter().take(2) { if let Some((p, c, v)) = adj_need(u) { sel = sel.needs(p, c, v); if np.nouns.is_empty() && np.group.is_none() && np.kind.is_none() { living = make::legal(ThingKind::Creature, p) && !make::legal(ThingKind::Block, p); } } }
    Some(Target { sel, thing: np.nouns.last().and_then(|n| known(n, lx, reg)), label: np.label(), who, living, block })
}
/// What "plants trees" and "sows flowers" put into the ground.
pub(crate) fn sown(said: &str, reg: &Registry) -> Option<Thing> { let k = if said.contains("tree") || said.contains("forest") { "paleleaf_sapling" } else if said.contains("flower") { "daisy" } else if said.contains("mushroom") { "mushroom" } else { return None }; Some(Thing::block(Sym::new(k))).filter(|t| reg.exists(*t)) }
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
/// The word as typed, singular, when it is a plain single word; used so "badger" is not named after "mole".
fn typed(e: &'static Lex, surface: &str, lx: &Lexicon) -> Option<String> {
    if surface.contains(' ') || e.s.contains('/') || surface.len() < 3 { return None; }
    let same = |w: &str| lx.exact(w).is_some_and(|x| std::ptr::eq(x, e));
    let sing = if !surface.ends_with('s') && !matches!(surface, "mice" | "geese" | "oxen" | "children" | "calves" | "fungi" | "cacti" | "larvae" | "octopi" | "dice" | "feet" | "teeth") { Some(surface.to_string()).filter(|w| same(w)) }
        else { [surface.strip_suffix("ies").map(|s| format!("{s}y")), surface.strip_suffix("ves").map(|s| format!("{s}f")), surface.strip_suffix("es").map(String::from), surface.strip_suffix('s').map(String::from)].into_iter().flatten().find(|w| same(w)) };
    sing.filter(|w| naming::clean_word(w))
}
fn stem_for(e: &'static Lex, surface: &str, lx: &Lexicon) -> Stem { match typed(e, surface, lx) { Some(w) if e.s.is_empty() || !(w.starts_with(e.s.as_str()) || w.ends_with(e.s.as_str())) => Stem::one(&w), _ => { let (a, b) = e.stem(); Stem::new(a, b) } } }

fn apply_adj(d: &mut Draft, u: &AdjUse, strength: f32) -> bool {
    let kind = d.kind(); let e = u.e; let m = u.mult * strength; let mut any = false; let mut weight = 0u32;
    if u.neg {
        // "not hot" takes away the heat, not the glow that came with the word.
        if let Some((p, v)) = e.d.iter().copied().max_by_key(|x| x.1.abs()) { if v > 0 { d.zero(p); } else { d.add(p, -v); } any |= make::legal(kind, p) || kind == ThingKind::Building; }
        else if let Some((p, v)) = e.set.first() { if *v >= 50 { d.zero(*p); } any |= make::legal(kind, *p); }
        return any;
    }
    for (p, v) in &e.set { let v = if *v == 0 { 0.0 } else if *v < 50 { (*v as f32 / m.max(0.3)).max(1.0) } else { 100.0 - (100.0 - *v as f32) / m.max(0.3) }; d.set(*p, if v == 0.0 { 0 } else { v.clamp(1.0, 100.0) as u8 }); any |= make::legal(kind, *p); weight = weight.max(60); }
    let sized = e.set.iter().any(|x| x.0 == P::Size) && kind == ThingKind::Creature;
    for (p, v) in &e.d { if sized && *p == P::Mass && *v > 0 { continue; } let dv = (*v as f32 * m).round() as i16; d.add(*p, dv); any |= make::legal(kind, *p); weight = weight.max(dv.unsigned_abs() as u32); }
    if let Some(pt) = e.pat { d.pattern = Some(pt); any = true; }
    if let (Some(part), Creation::Species(s)) = (e.part, &mut d.c) { make::apply_part(&mut s.body, part, 4, 1.0); if part == PartKind::Legs && matches!(s.body.plan, BodyPlan::Fish | BodyPlan::Serpent | BodyPlan::Blob | BodyPlan::Wisp) { s.body.plan = BodyPlan::Quadruped; s.body.leg_pct = 60; d.notes.push("It grew legs.".into()); } any = true; }
    if e.x > 0 && e.d.is_empty() && e.set.is_empty() && e.pat.is_none() { d.scale *= 1.0 + (e.x as f32 / 100.0 - 1.0) * m; any = true; }
    // Size words name by size ("Wee Lamb", "Great Wolf"), not as one more stem.
    if let (Some((_, v)), true) = (e.set.iter().find(|x| x.0 == P::Size), strength >= 1.0) { d.size = match *v { 0..=8 => -2, 9..=30 => -1, 31..=64 => 1, 65..=89 => 2, _ => 3 }; return any; }
    let (a, b) = e.stem(); if a != "plain" { d.mods.push((3, weight.max(20), Stem::new(a, b))); if strength >= 1.0 && weight >= 40 && !e.word().contains(' ') && d.epithet.as_ref().is_none_or(|x| x.0 < weight) && let Some(top) = e.d.iter().copied().max_by_key(|x| x.1.abs()).map(|x| x.0).or(e.set.first().map(|x| x.0)).filter(|k| *k != P::Alive) { d.epithet = Some((weight, e.word().to_string(), top)); } }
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
    let number = toks.iter().find_map(|t| t.num);
    d.name = Some(if n.len() >= 3 && word != "curio" { naming::title(&n) } else if let Some(k) = number { format!("Number {k}") } else { "Curio".into() }); d.words = text.to_string(); d.react = false;
    d.notes.push("I could not make sense of that, so here is a curio named after it. Try naming a thing and saying what it does.".into());
    let mut m = make::finish(d, reg)?; m.words = toks.iter().filter(|t| !t.comma).map(|t| (t.text.clone(), false)).collect(); Ok(m)
}

pub fn describe(words: &str, reg: &Registry) -> Result<Made, String> { run(words, reg, false, None).map(|x| x.0) }
/// Like `describe`, but things the sentence invents along the way ("a tree that grows gold apples") are made too.
/// Register the parts first, then the main creation.
pub fn describe_parts(words: &str, reg: &Registry) -> Result<(Made, Vec<Made>), String> { run(words, reg, true, None) }
/// `describe` for someone who has only met part of the world: words for things and behaviours never met are heard as
/// their closest known cousin, and a note says so ("You have never seen keening. The world guesses: glass.").
pub fn describe_heard(words: &str, reg: &Registry, known: &Known, deep: bool) -> Result<(Made, Vec<Made>), String> { run(words, reg, deep, Some(known)) }

/// Sentences already used for things made in this world.
fn made_words(reg: &Registry) -> Vec<&str> {
    fn w(o: &Origin) -> Option<&str> { match o { Origin::Player { words, .. } if !words.is_empty() => Some(words.as_str()), _ => None } }
    reg.blocks.iter().filter_map(|d| w(&d.origin)).chain(reg.items.iter().filter_map(|d| w(&d.origin))).chain(reg.species.iter().filter_map(|d| w(&d.origin))).collect()
}
fn run(words: &str, reg0: &Registry, deep: bool, known: Option<&Known>) -> Result<(Made, Vec<Made>), String> {
    let mut h = hear::hear_fresh(words, &|s| made_words(reg0).contains(&s));
    if h.blank { return Err("Say what it is, in a few words.".into()); }
    if let Some(k) = known { let (w, mut n) = hear::hear_known(&h.words, reg0, k); h.words = w; h.notes.append(&mut n); }
    let (mut m, parts) = run_clean(&h.words, h.name.take(), reg0, deep, true)?;
    for (i, n) in h.notes.into_iter().enumerate() { m.notes.insert(i.min(m.notes.len()), n); }
    Ok((m, parts))
}

/// Can this noun be the yield of something that "grows" it?
fn growable(n: &'static Lex, lx: &Lexicon) -> bool { match lx.kind_of(n) { ThingKind::Item => true, ThingKind::Block => { let r = lx.root(n); !r.tags.iter().chain(&n.tags).any(|t| matches!(t.as_str(), "plant" | "crop" | "flower" | "grass" | "trunk" | "leaf" | "fungus")) && !matches!(r.m, Some(Mat::Plant | Mat::Leaf)) } _ => false } }
/// A noun that stands for an element to be thrown or breathed rather than a thing to hand over.
fn element(n: &'static Lex, lx: &Lexicon, reg: &Registry) -> Option<Act> {
    if lx.kind_of(n) != ThingKind::Block { return None; }
    let r = lx.root(n); if !matches!(r.m.or(n.m), Some(Mat::Fire | Mat::Gas | Mat::Liquid | Mat::Ice)) { return None; }
    make::payload(&make::props(&make::archetype(n, lx, reg)), make::Via::Spell).first().map(|x| x.0)
}

fn run_clean(w: &[String], name: Option<String>, reg0: &Registry, deep: bool, top: bool) -> Result<(Made, Vec<Made>), String> {
    let lx = lexicon();
    let text = w.join(" ");
    if !text.chars().any(|c| c.is_alphanumeric()) { return Err("Say what it is, in a few words.".into()); }
    let mut p = parse(w, lx);
    if name.is_some() { p.name = name; }
    // One bare word for something the world already has: make it its own, not a second copy.
    if top && p.name.is_none() && p.head.nouns.len() == 1 && p.head.adjs.is_empty() && p.head.colours.is_empty() && p.head.group.is_none() && p.head.unknown.is_empty() && p.kind.is_none() && p.materials.is_empty() && p.parts.is_empty() && p.clauses.is_empty() && p.loose_whens.is_empty() && p.toks.iter().all(|t| t.used || t.comma)
        && let Some(t) = known(p.head.nouns[0], lx, reg0).filter(|t| matches!(t.kind, ThingKind::Creature | ThingKind::Block | ThingKind::Item)) {
        let noun = p.head.surf[0].clone(); let used = made_words(reg0);
        if let Some((tw, sentence)) = hear::twist(&noun, t.kind, rng::hash_str(&noun), &|s| used.contains(&s)) {
            let (mut m, parts) = run_clean(&tokens(&sentence, 8), None, reg0, deep, false)?;
            m.notes.insert(0, format!("Just \"{noun}\"? The world has {} already, so this one came out its own way: {tw}. Say more and it will listen.", make::plural(reg0.name(t)).to_lowercase()));
            return Ok((m, parts));
        }
    }
    let content = p.toks.iter().filter(|t| !t.comma && !t.lex.is_some_and(|e| matches!(e.c, Class::Glue | Class::Link))).count();
    let matched = p.toks.iter().filter(|t| !t.comma && t.lex.is_some_and(|e| !matches!(e.c, Class::Glue | Class::Link))).count();
    let usable = !p.head.nouns.is_empty() || p.kind.is_some() || !p.clauses.is_empty() || !p.head.adjs.is_empty() || !p.materials.is_empty() || !p.parts.is_empty() || !p.head.colours.is_empty();
    if content == 0 || !usable || ((matched as f32) < 0.34 * content as f32 && p.head.nouns.is_empty()) { return curio(&text, &p.toks, reg0).map(|m| (m, vec![])); }
    let seed = rng::hash_str(&text);

    // What is it?
    let mut head_nouns: Vec<(&'static Lex, String)> = p.head.nouns.iter().copied().zip(p.head.surf.iter().cloned()).collect();
    let mut materials = p.materials.clone(); let mut dead = p.dead.clone();
    let forced = p.kind.and_then(|k| k.k);
    // "something made of ice", "a block of solid shadow": the material is the thing.
    if head_nouns.is_empty() && !materials.is_empty() && forced.is_none_or(|f| f == lx.kind_of(materials[0].0)) && !dead.contains(&0) { head_nouns.push(materials.remove(0)); dead = dead.into_iter().map(|i| i.wrapping_sub(1)).collect(); }
    let mut head = head_nouns.pop();
    if let (Some(f), Some(h)) = (forced, &head) && lx.kind_of(h.0) != f { materials.insert(0, head.take().unwrap()); dead = dead.into_iter().map(|i| i.wrapping_add(1)).collect(); }
    // Earlier nouns describe the head: "lava wolf".
    let n_pre = head_nouns.len(); let mut mods = head_nouns; mods.extend(materials);
    let dead: Vec<usize> = dead.into_iter().map(|i| i.wrapping_add(n_pre)).collect();
    let animate = p.clauses.iter().any(|c| c.verb.is_some_and(|v| v.animate) && !c.causative);
    let body_part = p.parts.iter().any(|x| matches!(x.e.part, Some(PartKind::Wings | PartKind::Legs | PartKind::Tail | PartKind::Eyes | PartKind::Fangs | PartKind::Fur | PartKind::Fins | PartKind::Head | PartKind::Ears)));
    let kind = forced.or(head.as_ref().map(|h| lx.kind_of(h.0))).unwrap_or(if animate || body_part { ThingKind::Creature } else { ThingKind::Block });
    let mut notes: Vec<String> = Vec::new();
    if kind == ThingKind::Building { return building_from(&p, head.as_ref().map(|h| (h.0, h.1.as_str())), &mods, &text, seed, reg0, lx).map(|m| (m, vec![])); }

    // Things the sentence invents on the way become their own creations first.
    let mut parts: Vec<Made> = Vec::new(); let mut ext: Option<Registry> = None; let mut things: Vec<Option<Thing>> = vec![None; p.clauses.len()];
    for (ci, c) in p.clauses.iter_mut().enumerate() {
        let act = c.verb.and_then(|v| v.act);
        let np = match act { Some(Act::Transform) => if c.into.is_empty() { &c.target } else { &c.into }, Some(Act::Drop | Act::Spawn | Act::Trail) => &c.target, Some(Act::Fertilize) if c.target.nouns.last().is_some_and(|n| growable(n, lx)) => &c.target, None if c.causative && c.result.is_none() && c.verb.is_none() && c.result_noun.is_none() => &c.target, _ => continue };
        let Some(n) = np.nouns.last().copied() else { continue };
        if act == Some(Act::Transform) && c.target.nouns.last().is_some_and(|n| n.when.is_some()) { continue; }
        let reg: &Registry = ext.as_ref().unwrap_or(reg0);
        if weather_act(n).is_some() || (act != Some(Act::Transform) && act != Some(Act::Trail) && element(n, lx, reg).is_some()) { continue; }
        let nk = lx.kind_of(n); let plain = np.adjs.is_empty() && np.colours.is_empty() && np.nouns.len() == 1;
        let have = known(n, lx, reg);
        if plain && let Some(t) = have { things[ci] = Some(t); continue; }
        if deep && parts.len() < 2 && matches!(nk, ThingKind::Block | ThingKind::Item | ThingKind::Creature) && let Ok((m, _)) = run_clean(&tokens(&np.label(), 16), None, reg, false, false) { let t = m.creation.thing(); let mut r2 = ext.take().unwrap_or_else(|| reg0.clone()); r2.insert(m.creation.clone(), true); r2.rebuild(&[]); ext = Some(r2); things[ci] = Some(t); parts.push(m); continue; }
        let want = match act { Some(Act::Spawn) => ThingKind::Creature, Some(Act::Trail) => ThingKind::Block, _ => if nk == ThingKind::Creature { ThingKind::Creature } else if nk == ThingKind::Block { ThingKind::Block } else { ThingKind::Item } };
        if let Some(t) = have.or_else(|| nearest(n, want, lx, reg)) { notes.push(format!("There is no {} in this world yet, so it uses {} instead.", np.label(), reg.name(t).to_lowercase())); things[ci] = Some(t); }
    }
    let reg: &Registry = ext.as_ref().unwrap_or(reg0);

    // The base.
    let (base, head_stem, from_world) = match &head {
        Some((h, surf)) => { let c = make::archetype(h, lx, reg); let fw = make::origin(&c) == &Origin::Core && reg.exists(c.thing()) && lx.kind_of(h) != ThingKind::Spell; (c, stem_for(h, surf, lx), fw) }
        None => (make::blank(kind, seed), Stem::default(), false),
    };
    let revert = if from_world { Some(base.thing()) } else { None };
    let base_name = base.name().to_lowercase();
    let mut d = Draft::start(base, head_stem, seed);
    d.words = w.join(" "); d.wit = top; d.revert = revert; d.name = p.name.clone(); d.notes = notes;
    if let Some((h, surf)) = &head { d.plain = naming::title(&typed(h, surf, lx).unwrap_or_else(|| h.word().to_string())); d.young = if h.young.is_empty() { lx.root(h).young.clone() } else { h.young.clone() }; }
    else {
        d.plain = match kind { ThingKind::Creature => "Creature", ThingKind::Item => "Thing", ThingKind::Spell => "Spell", _ => "Block" }.into(); d.inherited.clear();
        if p.name.is_none() && w.len() <= 8 && let Some(u) = p.head.unknown.last().filter(|u| naming::clean_word(u) && u.len() >= 3) { d.name = Some(naming::title(&naming::letters(u))); }
        // "blue" alone is a blue stone, named for its colour.
        if d.name.is_none() && let Some(t) = p.toks.iter().find(|t| t.lex.is_some_and(|e| e.c == Class::Colour)) { d.mods.push((3, 25, Stem::one(t.text.split(' ').next_back().unwrap_or("")))); }
    }
    if let Creation::Spell(s) = &mut d.c {
        if let Some(f) = p.kind.and_then(|k| k.form) { s.form = f; }
        else if head.is_none() && !p.clauses.is_empty() {
            // "heals everyone nearby" goes off around you, "makes me jump" stays with you, the rest flies where you look
            let who: Vec<Option<Target>> = p.clauses.iter().filter(|c| c.verb.is_some_and(|v| v.act.is_some_and(|a| a.style() == Style::Directed)) || c.causative).map(|c| target_of(&c.target, lx, reg)).collect();
            if !who.is_empty() && who.iter().all(|t| t.as_ref().is_some_and(|t| t.who == Some(Who::Owner))) { s.form = SpellForm::Self_; }
            else if p.toks.iter().any(|t| matches!(t.text.as_str(), "everyone" | "everybody" | "everything" | "all" | "nearby" | "around" | "around me" | "everything nearby" | "animals" | "villagers" | "wolves" | "beasts" | "everyone nearby")) || p.clauses.iter().any(|c| c.whens.iter().any(|w| w.0 == When::Near)) { s.form = SpellForm::Burst; }
        }
        s.radius = match s.form { SpellForm::Rain => 6, SpellForm::Burst | SpellForm::Aura => 4, SpellForm::Wall => 5, _ => 3 };
        if head.is_none() { let stem = p.kind.filter(|k| k.form.is_some()).map(|k| k.stem().0).unwrap_or("spell"); d.head = Stem::one(stem); d.plain = naming::title(stem); }
    }

    // Modifier nouns are fused in, the head always leading.
    for (n, (m, surf)) in mods.iter().take(3).enumerate() {
        let mut mc = make::archetype(m, lx, reg);
        if make::origin(&mc) == &Origin::Core && reg.exists(mc.thing()) && !d.parents.contains(&mc.thing()) { d.parents.push(mc.thing()); }
        let is_dead = dead.contains(&n);
        if is_dead && let Creation::Species(s) = &mut mc { for k in [P::Alive, P::Hunger, P::Breeds, P::Aggressive, P::Fearful, P::Social, P::Curious, P::Smart, P::Senses, P::Nocturnal, P::Tameable, P::Speed, P::Size, P::Jump, P::Flying, P::Swimming, P::Burrow, P::Aging, P::Growth, P::Edible] { s.props.set(k, 0); } s.rules.clear(); }
        d.absorb(&mc, reg);
        if is_dead { d.wake = None; }
        d.mods.push((0, 100 - n as u32, stem_for(m, surf, lx)));
        d.notes.push(format!("{} runs through it.", naming::title(&typed(m, surf, lx).unwrap_or_else(|| m.word().to_string()))));
    }
    if let Some(t) = revert { d.parents.insert(0, t); }
    d.depth = 1 + d.parents.iter().map(|t| make::depth(*t, reg, 6)).max().unwrap_or(0);

    dress(&mut d, &p, &things, kind, reg, lx);

    let unknown: Vec<String> = p.toks.iter().filter(|t| !t.used && !t.comma).map(|t| t.text.clone()).collect();
    if !unknown.is_empty() { d.notes.push(format!("I did not understand: {}.", unknown.join(", "))); }
    let fuzzy: Vec<String> = p.toks.iter().filter(|t| t.hit.fuzzy).map(|t| format!("\"{}\" as \"{}\"", t.text, t.lex.map(|e| e.word()).unwrap_or(""))).collect();
    if !fuzzy.is_empty() { d.notes.push(format!("I read {}.", fuzzy.join(", "))); }
    let a_or_plain = |s: &str| if kind == ThingKind::Block { s.to_string() } else { article(s) };
    let lead = match &head { None if kind == ThingKind::Spell => String::new(), Some((h, surf)) => format!("{}: {}.", kind.label(), if from_world { format!("it starts as {}", a_or_plain(&base_name)) } else { format!("my idea of {}", a_or_plain(&typed(h, surf, lx).unwrap_or_else(|| h.word().to_string()))) }), None => format!("{}: no known thing was named, so it starts from nothing.", kind.label()) };
    let mut m = make::finish(d, reg)?;
    let lead = if let (true, Creation::Spell(s)) = (lead.is_empty(), &m.creation) { format!("Spell: cast as {}.", match s.form { SpellForm::Touch => "a touch", SpellForm::Bolt => "a bolt", SpellForm::Burst => "a burst around you", SpellForm::Aura => "an aura that stays", SpellForm::Rain => "a rain from the sky", SpellForm::Wall => "a wall", SpellForm::Self_ => "a charm on yourself", SpellForm::Kind => "a spell on a whole kind" }) } else { lead };
    if m.creation.thing().key.as_str() != "dross" { m.notes.insert(0, lead); }
    m.words = p.toks.iter().filter(|t| !t.comma).map(|t| (t.text.clone(), t.used)).collect();
    Ok((m, parts))
}

/// Apply parts, describing words and clauses to a draft. Shared with truths, which dress an empty draft and read back what changed.
pub fn dress(d: &mut Draft, p: &Parsed, things: &[Option<Thing>], kind: ThingKind, reg: &Registry, lx: &Lexicon) {
    let kname = kind.label().to_lowercase();
    // Parts.
    for pu in &p.parts {
        let e = pu.e; let Some(part) = e.part else { continue };
        if e.d.is_empty() { d.notes.push(format!("Only buildings have a {}.", e.word())); continue; }
        if pu.neg { for (k, v) in &e.d { if *v > 0 { d.zero(*k); } } if let Creation::Species(s) = &mut d.c { make::apply_part(&mut s.body, part, 0, 1.0); } d.notes.push(format!("No {}.", e.word())); d.mods.push((1, 50, Stem::one("bare"))); continue; }
        let scale = pu.adjs.iter().filter(|u| u.e.x > 0).map(|u| u.e.x as f32 / 100.0).fold(1.0, |a, b| a * b);
        for (k, v) in &e.d { d.add(*k, (*v as f32 * scale.clamp(0.5, 1.6)) as i16); }
        if let Creation::Species(s) = &mut d.c { make::apply_part(&mut s.body, part, pu.num.unwrap_or(if matches!(part, PartKind::Eyes | PartKind::Horns) { 2 } else { 4 }), scale); if part == PartKind::Eyes && pu.adjs.iter().any(|u| u.e.d.iter().any(|x| x.0 == P::Glow)) { s.body.glow_eyes = true; } }
        for u in &pu.adjs { if (u.e.x == 0 || !u.e.d.is_empty()) && part != PartKind::Eyes { let before = d.mods.len(); let mut u2 = u.clone(); u2.neg = false; apply_adj(d, &u2, 0.4); d.mods.truncate(before); } }
        if let Some(c) = pu.colour { if d.colours.is_empty() { d.colours.push(make::look(&d.c).base); } d.colours.push(c); }
        let (a, b) = e.stem(); d.mods.push((2, 60, Stem::new(a, b)));
        if kind == ThingKind::Creature { let w = e.word(); d.notes.push(match pu.num { Some(n) if n != 1 => format!("It has {n} {w}."), _ if w.ends_with('s') => format!("It has {w}."), _ => format!("It has {}.", acts::article(w)) }); }
    }

    // Describing words.
    for c in &p.head.colours { d.colours.push(*c); }
    let item_role = match &d.c { Creation::Item(i) => Some(i.role), _ => None };
    let consumable = item_role.is_some_and(|r| matches!(r, ItemRole::Food | ItemRole::Armor | ItemRole::Shield | ItemRole::Curio | ItemRole::Focus | ItemRole::Book));
    let you = Target { sel: Sel::kind(Kinds::LIVING), thing: None, label: "you".into(), who: Some(Who::Owner), living: true, block: false };
    let all_adjs: Vec<(AdjUse, bool)> = p.head.adjs.iter().map(|u| (u.clone(), false)).chain(p.of_adjs.iter().map(|u| (u.clone(), true))).collect();
    for (u, of) in &all_adjs {
        let creature_only = (!u.e.d.is_empty() && u.e.d.iter().all(|x| !make::legal(ThingKind::Item, x.0) && make::legal(ThingKind::Creature, x.0))) || (!u.e.set.is_empty() && u.e.d.is_empty() && u.e.set.iter().all(|x| !make::legal(ThingKind::Item, x.0)));
        // "boots of speed", "potion of invisibility": the wearer or eater gets it.
        if kind == ThingKind::Item && !u.neg && (consumable || *of) && (creature_only || (*of && u.e.act.is_some() && item_role != Some(ItemRole::Weapon))) && let Some(act) = cause_act(u) {
            let mut cl = Clause::of(act, (50.0 * u.mult).clamp(10.0, 100.0) as u8); cl.target = Some(you.clone());
            if d.behave(&cl, reg, true) { let (a, b) = u.e.stem(); d.mods.push((2, 70, Stem::new(a, b))); continue; }
        }
        // "spell of sleep", "healing spell": the word is what the spell does.
        if kind == ThingKind::Spell && !u.neg && u.e.x == 0 && let Some(act) = u.e.act.filter(|_| *of || u.e.d.iter().all(|x| x.0 != P::Magic)) {
            let cl = Clause::of(act, (50.0 * u.mult).clamp(10.0, 100.0) as u8);
            if d.behave(&cl, reg, true) { for (k, v) in &u.e.d { d.add(*k, *v / 2); } let (a, b) = u.e.stem(); d.mods.push((2, 70, Stem::new(a, b))); continue; }
        }
        if !apply_adj(d, u, 1.0) && !u.neg { d.notes.push(format!("\"{}\" means little for {}.", u.e.word(), acts::article(&kname))); }
        else if kind != ThingKind::Creature && kind != ThingKind::Spell && (u.e.set.iter().any(|x| x.0 == P::Size) || u.e.d.iter().any(|x| x.0 == P::Size)) { d.notes.push(format!("{} is always the same size; \"{}\" changed its weight instead.", capital(&acts::article(&kname)), u.e.word())); if u.e.set.iter().any(|x| x.0 == P::Size && x.1 < 30) { d.add(P::Mass, -20); } }
    }

    // The describing word as it was typed ("shy", not the entry's first synonym) is what a name may carry.
    if let Some(ep) = d.epithet.as_mut() && let Some(t) = p.toks.iter().find(|t| t.lex.is_some_and(|e| e.c == Class::Adj && e.word() == ep.1) && !t.hit.negated) { if !t.text.contains(' ') && (3..=9).contains(&t.text.len()) && naming::clean_word(&t.text) { ep.1 = t.text.clone(); } else if ep.1.len() > 9 { d.epithet = None; } }

    // Clauses.
    let mut conditional: Vec<String> = Vec::new();
    for (ci, c) in p.clauses.iter().enumerate() {
        let mut whens: Vec<(When, Option<Target>)> = c.whens.iter().map(|(w, np)| (*w, target_of(np, lx, reg))).collect();
        let pw = |base: i16, m: f32| ((if base > 0 { base } else { 50 }) as f32 * if m > 0.0 { m } else { 1.0 }).clamp(10.0, 100.0) as u8;
        // "is fast at night": creatures and things you carry can change with the hour, blocks cannot.
        if !c.adjs.is_empty() {
            let timed = !whens.is_empty() && c.verb.is_none() && !c.causative;
            for u in &c.adjs {
                if timed && kind == ThingKind::Creature && u.e.d.iter().any(|x| x.0 == P::Jump && x.1 > 0) { let mut cl = Clause::of(Act::Hop, 60); cl.whens = whens.clone(); if d.behave(&cl, reg, true) { let (a, b) = u.e.stem(); d.mods.push((2, 75, Stem::new(a, b))); continue; } }
                if timed && matches!(kind, ThingKind::Creature | ThingKind::Item) && !u.neg && let Some((prop, dv)) = u.e.d.iter().copied().max_by_key(|x| x.1.abs()) {
                    let mut ok = false;
                    for (w, t) in &whens { if let Some(r) = self_mod(*w, t.as_ref().map(|t| t.sel.clone()), prop, (dv as f32 * u.mult) as i16, kind, reg) { d.explicit.push(r); ok = true; conditional.push(format!("is {} only {}", u.e.word(), w.label(t.as_ref().map(|t| t.label.as_str()).unwrap_or(""), kind))); } }
                    if ok { let (a, b) = u.e.stem(); let st = if d.head.is_empty() { Stem::new(a, b) } else { timely(whens.iter().map(|x| x.0), &Stem::new(a, b)) }; d.mods.push((2, 75, st)); continue; }
                }
                if timed && kind == ThingKind::Block && !u.neg { d.notes.push(format!("A block cannot change with the hour, so it is always {}.", u.e.word())); }
                if !apply_adj(d, u, 1.0) && !u.neg { d.notes.push(format!("\"{}\" means little for {}.", u.e.word(), acts::article(&kname))); }
            }
        }
        if c.causative {
            let victim = target_of(&c.target, lx, reg);
            let (act, base): (Option<Act>, i16) = if let Some(u) = &c.result { (cause_act(u), (50.0 * u.mult) as i16) } else if let Some(v) = c.verb { (v.act.or_else(|| v.d.iter().copied().max_by_key(|x| x.1.abs()).map(|(k, dv)| Act::Mod(k, dv.clamp(-100, 100) as i8))), v.x) } else if let Some(n) = c.result_noun { (weather_act(n), 50) } else if things[ci].is_some() { (Some(if things[ci].unwrap().kind == ThingKind::Creature { Act::Spawn } else { Act::Drop }), 50) } else { (c.target.nouns.last().and_then(|n| weather_act(n).or_else(|| element(n, lx, reg))), 50) };
            let Some(act) = act else { d.notes.push(format!("I could not tell what it should make {} do.", if c.target.is_empty() { "things".to_string() } else { c.target.label() })); continue };
            let act = if c.target.is_empty() { act } else { acts::caused(act) };
            let mut cl = Clause::of(act, pw(base, c.mult)); cl.whens = whens; cl.chance = c.chance;
            match act {
                Act::Spawn | Act::Drop => cl.target = things[ci].map(|t| Target { thing: Some(t), label: reg.name(t).to_lowercase(), ..Default::default() }),
                Act::Rain | Act::Storm | Act::Snow | Act::Fog | Act::Clear => { if let Some(n) = c.into.nouns.last() { rain_of(d, n, lx, reg); if kind == ThingKind::Spell { continue; } } }
                _ if c.result.is_none() && c.verb.is_none() => { cl.ambient = true; }
                _ => cl.target = victim.or_else(|| if kind == ThingKind::Item { Some(you.clone()) } else { None }),
            }
            // "makes light": with nobody to act on, the thing itself changes.
            if let (Act::Mod(prop, dv), None, true) = (cl.act, &cl.target, kind != ThingKind::Item && kind != ThingKind::Spell) { d.add(prop, dv as i16); continue; }
            if let Some(u) = &c.result { let (a, b) = u.e.stem(); d.mods.push((2, 70, Stem::new(a, b))); } else if let Some(v) = c.verb { let (a, b) = v.stem(); d.mods.push((2, 70, Stem::new(a, b))); }
            d.behave(&cl, reg, true);
            continue;
        }
        let Some(v) = c.verb else { continue };
        let (a, b) = v.stem();
        if c.neg {
            for (k, dv) in &v.d { if *dv > 0 { d.zero(*k); } }
            let stem = v.act.map(|act| negate(d, act, reg)).unwrap_or("ever");
            d.does.push(if c.said.is_empty() || c.said.ends_with("ing") { format!("does not {}", v.word()) } else if c.said.split(' ').next().is_some_and(|f| f.ends_with('s')) { format!("never {}", c.said) } else { format!("does not {}", c.said) }); d.mods.push((4, 40, Stem::one(stem))); continue;
        }
        // "jumps when hit": a leap at that moment
        if v.act.is_none() && kind == ThingKind::Creature && !whens.is_empty() && v.d.iter().any(|x| x.0 == P::Jump && x.1 > 0) { let mut cl = Clause::of(Act::Hop, 60); cl.whens = whens; cl.chance = c.chance; if d.behave(&cl, reg, true) { d.mods.push((2, 80, Stem::new(a, b))); } continue; }
        for (k, dv) in &v.d { d.add(*k, (*dv as f32 * if c.mult > 0.0 { c.mult } else { 1.0 }) as i16); }
        let Some(mut act) = v.act else { d.mods.push((2, 50, Stem::new(a, b))); if v.d.iter().all(|x| !make::legal(kind, x.0)) && !v.d.is_empty() { d.notes.push(format!("{} cannot {}.", capital(&acts::article(&kname)), v.word())); } continue };
        // "plants trees": the phrase holds its own noun
        if act == Act::Trail && c.target.is_empty() && things[ci].is_none() && let Some(t) = sown(&c.said, reg) { let mut cl = Clause::of(Act::Trail, 60); cl.whens = whens.clone(); cl.target = Some(Target { thing: Some(t), label: reg.name(t).to_lowercase(), ..Default::default() }); if d.behave(&cl, reg, true) { d.mods.push((2, 85, Stem::new(a, b))); } continue; }
        let tnoun = c.target.nouns.last().copied();
        let mut target = target_of(&c.target, lx, reg); let mut into = target_of(&c.into, lx, reg); let mut ambient = false; let mut stem = Stem::new(a, b);
        // "fears the dark", "worships the moon": some nouns are times and weathers, not things.
        if (matches!(act.style(), Style::Seeker) || matches!(act, Act::Sing | Act::Howl)) && let Some(w) = tnoun.and_then(|n| n.when) { if kind == ThingKind::Block && matches!(act, Act::Follow | Act::Worship) && matches!(w, When::Day | When::Lit) { d.add(P::Sunfed, 40); d.does.push("turns to the light and needs it".into()); d.mods.push((2, 80, Stem::one("sun"))); continue; } whens.push((if act == Act::Worship && w == When::Night { When::Moonrise } else if act == Act::Worship && w == When::Day { When::Dawn } else { w }, None)); target = None; }
        // What only a creature can do becomes its nearest meaning for other things.
        if kind != ThingKind::Creature { let was = act; act = match act { Act::Flee => Act::Scare, Act::Follow => Act::Pull, Act::Worship => Act::Awe, Act::Guard => Act::Mod(P::Armor, 45), a => a }; if act != was { stem = Stem::one(match act { Act::Scare => "dread", Act::Pull => "lode", Act::Awe => "awe", _ => "aegis" }); } }
        // "lights up caves", "freezes water": acting on blocks happens around it, now and then.
        if target.as_ref().is_some_and(|t| t.block) { if let Act::Mod(prop, dv) = act { d.add(prop, dv as i16); d.mods.push((2, 60, stem)); continue; }
            if act.style() == Style::Directed && kind != ThingKind::Spell { ambient = true; } }
        match act {
            Act::Fertilize if things[ci].is_some() => act = Act::Drop,
            Act::Fertilize if target.is_none() && kind != ThingKind::Spell && kind != ThingKind::Item => { d.mods.push((2, 60, stem)); continue; }
            // the hours answer to nobody: the sky is cleared instead, which is as near as it gets
            Act::Transform if tnoun.is_some_and(|n| n.when.is_some()) => { d.notes.push("The sun does not take orders. It clears the sky instead, which is as near as it gets.".into()); act = Act::Clear; target = None; into = None; }
            Act::Transform if into.is_none() && target.is_some() => { into = target.take(); }
            Act::Launch | Act::Squeak | Act::Drop | Act::Soak | Act::Howl if tnoun.is_some_and(|n| things[ci].is_none() && element(n, lx, reg).is_some()) => { ambient = act != Act::Launch && act != Act::Soak; act = element(tnoun.unwrap(), lx, reg).unwrap(); target = None; let (x, y) = tnoun.unwrap().stem(); stem = Stem::new(x, y); }
            _ => {}
        }
        // "hides", "lights up": with nobody to act on, the thing itself changes.
        if let (Act::Mod(prop, dv), None, true) = (act, &target, kind != ThingKind::Item && kind != ThingKind::Spell) { d.add(prop, dv as i16); d.mods.push((2, 60, stem)); continue; }
        let hours: Vec<When> = whens.iter().map(|x| x.0).collect();
        let mut cl = Clause::of(act, pw(v.x, c.mult)); cl.whens = whens; cl.chance = c.chance; cl.participle = c.participle; cl.ambient = ambient; cl.target = target; cl.into = into;
        cl.said = if c.said.contains(' ') || c.said.ends_with("ing") { String::new() } else if c.said.ends_with('s') { c.said.clone() } else { format!("{}s", c.said) };
        match cl.act {
            Act::Drop | Act::Spawn | Act::Trail => {
                if let Some(t) = things[ci] { let l = if c.target.label().is_empty() { reg.name(t).to_lowercase() } else { c.target.label() }; cl.act = match (cl.act, t.kind) { (Act::Drop, ThingKind::Creature) => Act::Spawn, (Act::Spawn, ThingKind::Item | ThingKind::Block) => Act::Drop, (a, _) => a }; cl.target = Some(Target { thing: Some(t), label: l, ..Default::default() }); stem = Stem::one(&naming::letters(reg.name(t))); }
                else if cl.act == Act::Trail && cl.target.is_none() { cl.act = Act::Ooze; }
                else if cl.act == Act::Spawn && cl.target.is_none() && kind == ThingKind::Creature { cl.act = Act::Split; }
            }
            Act::Transform => { if let Some(t) = things[ci] { let l = if c.into.is_empty() { c.target.label() } else { c.into.label() }; let l = if l.is_empty() { reg.name(t).to_lowercase() } else { l }; cl.into = Some(Target { thing: Some(t), label: if t.kind == ThingKind::Block { l } else { article(&l) }, ..Default::default() }); stem = Stem::one(&naming::letters(reg.name(t))); } }
            Act::Rain | Act::Storm | Act::Snow | Act::Fog | Act::Clear => { if let Some(n) = tnoun { rain_of(d, n, lx, reg); cl.target = None; if kind == ThingKind::Spell { continue; } } }
            _ => {}
        }
        if c.target.is_empty() && !c.target.unknown.is_empty() { d.notes.push(format!("I do not know what \"{}\" is, so it {} whatever it can.", c.target.unknown.join(" "), cl.act.verb())); }
        let made = matches!(cl.act, Act::Drop | Act::Spawn | Act::Transform | Act::Trail) && things[ci].is_some();
        let topics: Vec<Prop> = v.d.iter().map(|x| x.0).chain(acts::own_props(cl.act, kind).iter().map(|x| x.0)).collect();
        if d.behave(&cl, reg, true) { d.topics.extend(topics); if made { d.mods.push((1, 50, stem)); } else { let st = if d.head.is_empty() { stem.clone() } else { timely(hours.into_iter(), &stem) }; let w = if st != stem { 85 } else { 80 }; d.mods.push((2, w, st)); } }
    }
    for s in conditional { d.does.push(s); }
    for (w, _) in &p.loose_whens { d.notes.push(format!("Nothing was said to happen {}.", w.label("", kind))); }
}
/// An empty thing of a kind wearing everything the sentence said, for reading back as a law.
pub fn sketch(p: &Parsed, kind: ThingKind, reg: &Registry, lx: &Lexicon) -> Draft {
    let mut d = Draft::start(make::blank(kind, 1), Stem::default(), 1); d.inherited.clear();
    let things: Vec<Option<Thing>> = p.clauses.iter().map(|c| { let act = c.verb.and_then(|v| v.act); let np = if act == Some(Act::Transform) && !c.into.is_empty() { &c.into } else { &c.target }; if !matches!(act, Some(Act::Transform | Act::Drop | Act::Spawn | Act::Trail)) && !(act == Some(Act::Fertilize) && np.nouns.last().is_some_and(|n| growable(n, lx))) { return None; } np.nouns.last().and_then(|n| known(n, lx, reg).or_else(|| nearest(n, lx.kind_of(n), lx, reg))) }).collect();
    dress(&mut d, p, &things, kind, reg, lx); d
}

/// "sings at night" names as "nightsong": the hour or weather joins the doing word.
fn timely(whens: impl Iterator<Item = When>, stem: &Stem) -> Stem {
    let hour = whens.filter_map(|w| Some(match w { When::Night | When::Midnight => "night", When::Day => "day", When::Dawn => "dawn", When::Dusk => "dusk", When::Noon => "noon", When::Moonrise => "moon", When::Rain => "rain", When::Storm => "storm", When::Snow => "snow", When::Fog => "mist", When::Clear | When::Lit => "sun", When::Dark => "dark", When::Deep => "deep", When::Alone => "lone", _ => return None })).next();
    match hour { Some(h) if !stem.back.is_empty() && stem.back != h && h.len() + stem.back.len() <= 10 => Stem::one(&format!("{h}{}", stem.back)), _ => stem.clone() }
}
fn capital(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }
fn article(s: &str) -> String { if s.ends_with('s') && !s.ends_with("ss") { s.to_string() } else { acts::article(s) } }

/// "makes you fast": the act behind a describing word.
pub(crate) fn cause_act(u: &AdjUse) -> Option<Act> {
    if let Some(a) = u.e.act { return Some(match (a, u.neg) { (Act::Mod(p, v), true) => Act::Mod(p, -v), (a, _) => a }); }
    let (p, v) = u.e.d.iter().copied().filter(|x| make::legal(ThingKind::Creature, x.0)).max_by_key(|x| x.1.abs()).or_else(|| u.e.set.iter().find(|x| make::legal(ThingKind::Creature, x.0)).map(|(p, v)| (*p, if *v < 50 { -40 } else { 40 })))?;
    let v = (v as f32 * u.mult).clamp(-100.0, 100.0) as i8;
    Some(Act::Mod(p, if u.neg { -v } else { v }))
}
fn weather_act(n: &Lex) -> Option<Act> { match n.word() { "snow" => Some(Act::Snow), "cloud" => Some(Act::Fog), "storm" => Some(Act::Storm), "sun" => Some(Act::Clear), "the rain" => Some(Act::Rain), "light" => Some(Act::Mod(P::Glow, 60)), "time" => Some(Act::Sing), _ => None } }
/// "rains fire": the thing rained is folded in; a spell takes the Rain form.
fn rain_of(d: &mut Draft, n: &'static Lex, lx: &Lexicon, reg: &Registry) {
    if matches!(n.word(), "water" | "the rain") { return; }
    let mc = make::archetype(n, lx, reg);
    if let Creation::Spell(s) = &mut d.c { s.form = SpellForm::Rain; s.radius = 6; d.head = Stem::one("rain"); d.plain = "Rain".into(); d.mods.retain(|m| m.2.front != "rain"); }
    d.absorb(&mc, reg); let (a, b) = n.stem(); d.mods.push((0, 100, Stem::new(a, b)));
    if !matches!(d.c, Creation::Spell(_)) { for (act, val) in make::payload(&make::props(&mc), make::Via::Spell).into_iter().take(1) { let mut cl = Clause::of(act, val); cl.whens.push((When::Rain, None)); cl.ambient = true; d.behave(&cl, reg, true); } }
}
/// A creature or a carried thing changing itself at some hour or in some weather.
pub(crate) fn self_mod(w: When, sel: Option<Sel>, prop: Prop, dv: i16, kind: ThingKind, reg: &Registry) -> Option<Rule> {
    let v = dv.unsigned_abs().min(100) as u8; let op = if dv >= 0 { Math::Add } else { Math::Sub };
    let fxs = Effect::Fx { fx: Sym::new("glow_motes"), sound: Sym::NONE };
    let host = acts::Host { kind, role: ItemRole::Material, slot: ArmorSlot::None, form: SpellForm::Touch, radius: 0, reg };
    let mut r = match acts::when_parts(w, sel, &host) { (Some(t), _) => Rule::new(t, &[], &[Effect::ModProp { who: Who::Me, prop, op, v, dur: 9000 }, fxs]), (None, Some(c)) => Rule::new(Trigger::Every { ticks: 100 }, &[c], &[Effect::ModProp { who: Who::Me, prop, op, v, dur: 110 }]), _ => return None };
    validate::rule(&mut r, kind, reg).ok().map(|_| r)
}
/// "never burns", "does not sink": the opposite of a behaviour, as properties. Returns a stem for the name.
fn negate(d: &mut Draft, act: Act, reg: &Registry) -> &'static str {
    match act {
        Act::Ignite | Act::Smoke => { d.zero(P::Flammable); d.zero(P::Fuel); "ash" }
        Act::Melt => { d.zero(P::Meltable); "ever" } Act::Freeze => { d.zero(P::Freezable); "ever" } Act::Explode => { d.zero(P::Explosive); "safe" } Act::Spread => { d.zero(P::Spread); d.zero(P::Breeds); "lone" }
        Act::Hunt | Act::Harm => { d.zero(P::Aggressive); "mild" } Act::Flee => { d.zero(P::Fearful); d.add(P::Aggressive, 10); "bold" } Act::Eat => { d.zero(P::Hunger); "fast" } Act::Sleep => { d.zero(P::Nocturnal); d.add(P::Senses, 20); "wake" }
        Act::Wither | Act::Corrode => { d.zero(P::Decay); "ever" } Act::Sing | Act::Howl | Act::Squeak => { d.zero(P::Loud); d.add(P::Stealth, 20); "hush" } Act::Break => { d.zero(P::Brittle); d.add(P::Hard, 20); "ever" }
        Act::Die | Act::Vanish => {
            d.zero(P::Aging); d.zero(P::Decay); d.add(P::Armor, 30);
            if d.kind() == ThingKind::Creature { d.add(P::Alive, 20); let mut r = Rule::new(Trigger::Hurt, &[Cond::Health { who: Who::Me, cmp: Cmp::Le, pct: 30 }], &[Effect::Heal { who: Who::Me, amount: 40 }, Effect::Fx { fx: Sym::new("heal"), sound: Sym::new("levelup") }]).cooldown(200); if validate::rule(&mut r, ThingKind::Creature, reg).is_ok() { d.explicit.push(r); } } else { d.add(P::Hard, 30); d.zero(P::Brittle); d.zero(P::Flammable); d.zero(P::Meltable); }
            "ever"
        }
        _ => { for (k, _) in acts::own_props(act, d.kind()) { d.zero(*k); } "ever" }
    }
}

fn building_from(p: &Parsed, head: Option<(&'static Lex, &str)>, mods: &[(&'static Lex, String)], text: &str, seed: u64, reg: &Registry, lx: &'static Lexicon) -> Result<Made, String> {
    let (head, typed_head) = (head.map(|h| h.0), head.map(|h| h.1));
    let tpl = head.and_then(|h| h.tpl.or(lx.root(h).tpl)).unwrap_or(Tpl::House);
    let mut s = building::Spec::new(tpl); s.seed = seed;
    let mut notes: Vec<String> = Vec::new(); let mut label: Option<String> = None; let mut mat_word: Option<String> = None;
    let block_of = |e: &'static Lex, notes: &mut Vec<String>| -> Option<Sym> {
        let k = lx.kind_of(e); let c = make::archetype(e, lx, reg);
        if k == ThingKind::Block && reg.block_ix.contains_key(&c.thing().key) && reg.bprops(reg.block_id(c.thing().key)).get(P::Solid) >= 50 { let key = c.thing().key; return Some(if reg.tags(Thing::block(key)).contains(&Sym::new("trunk")) && reg.block_ix.contains_key(&Sym::new("plank")) && e.word() == "wood" { Sym::new("plank") } else { key }); }
        if let Creation::Item(i) = &c && reg.block_ix.contains_key(&i.places) { return Some(i.places); }
        let near = building::nearest_block(&make::props(&c), make::look(&c), reg)?;
        notes.push(format!("{} cannot be built with here; {} is the closest that can.", naming::title(e.word()), reg.name(Thing::block(near)).to_lowercase())); Some(near)
    };
    for u in p.head.adjs.iter().chain(&p.of_adjs) {
        if u.neg { continue; }
        let k = if u.e.x > 0 { u.e.x as f32 / 100.0 } else { 1.0 }; let k = 1.0 + (k - 1.0) * u.mult.min(2.0);
        if u.e.tags.contains(&Sym::new("tall")) { s.tall *= k; } else if u.e.tags.contains(&Sym::new("wide")) { s.wide *= k; } else if u.e.x > 0 { s.scale *= k; }
        // "wooden", "stony", "icy": a describing word that names a material.
        else if s.wall.is_none() && let Some(n) = lx.exact(u.e.stem().0).filter(|n| n.c == Class::Noun && lx.kind_of(n) == ThingKind::Block) && let Some(b) = block_of(n, &mut notes) { s.wall = Some(b); mat_word = Some(u.e.word().to_string()); continue; }
        else { notes.push(format!("\"{}\" does not change a building.", u.e.word())); continue; }
        label = Some(u.e.word().to_string());
    }
    // "with a bed and a hearth", "and a fence": furnishings named as plain nouns are parts, not what the walls are made of.
    let fitting = |e: &'static Lex| -> Option<PartKind> { let c = make::archetype(e, lx, reg); Some(match c.thing().key.as_str() { "fence" => PartKind::Fence, "bedroll" => PartKind::Bed, "hearth" => PartKind::Hearth, "crate" => PartKind::Crate, "lantern" | "torch" | "candle" | "brazier" => PartKind::Light, "bell" => PartKind::Bell, "door" => PartKind::Door, "ladder" => return None, _ => return None }) };
    for (m, surf) in mods { if let Some(part) = fitting(m) { s.with.push(part); if part == PartKind::Hearth { s.with.push(PartKind::Chimney); } continue; }
        if lx.kind_of(m) == ThingKind::Creature { s.figure = match make::archetype(m, lx, reg) { Creation::Species(sp) => sp.body.plan, _ => BodyPlan::Person }; if tpl == Tpl::Statue { label = Some(typed(m, surf, lx).unwrap_or_else(|| m.word().to_string())); } continue; }
        if let Some(b) = block_of(m, &mut notes) { s.wall = Some(b); mat_word = Some(typed(m, surf, lx).unwrap_or_else(|| m.word().to_string())); } }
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
    let tword = typed_head.filter(|t| !t.ends_with('s') || t.ends_with("ss")).or(head.map(|h| h.word())).unwrap_or("house");
    if tpl == Tpl::Garden && mat_word.as_deref().is_some_and(|m| m.contains("fence") || m.contains("hedge")) { mat_word = None; }
    let name = match (&p.name, &mat_word, &label) { (Some(n), _, _) => n.clone(), (None, Some(m), Some(l)) if tpl == Tpl::Statue => naming::title(&format!("{m} {l} {tword}")), (None, Some(m), _) => naming::title(&format!("{m} {tword}")), (None, None, Some(l)) => naming::title(&format!("{l} {tword}")), _ => naming::title(tword) };
    let words = tokens(text, 48).join(" ");
    let (name, key) = naming::unique(&name, |k| match reg.structure(k) { Some(st) => !matches!(&st.origin, Origin::Player { words: w2, .. } if *w2 == words), None => false });
    let mut def = b.def; def.key = key; def.name = name; def.tags.push(Sym::new("built")); def.origin = Origin::Player { parents: vec![], words };
    let (x, y, z) = def.size;
    let mut out = vec![format!("Building: {} {x} wide, {y} tall, {z} deep, about {} blocks.", article(tword), b.blocks), format!("Made of {}{}.", reg.name(Thing::block(b.wall)).to_lowercase(), if b.roof != b.wall && matches!(tpl, Tpl::House | Tpl::Hut | Tpl::Barn | Tpl::Well | Tpl::Temple | Tpl::Lighthouse | Tpl::Windmill) { format!(", with a roof of {}", reg.name(Thing::block(b.roof)).to_lowercase()) } else { String::new() })];
    if !b.features.is_empty() { out.push(format!("It has {}.", b.features.join(", "))); }
    out.append(&mut notes);
    if !b.missing.is_empty() { out.push(format!("This world has no {}; those parts are left open.", b.missing.iter().map(|k| k.as_str().replace('_', " ")).collect::<Vec<_>>().join(", "))); }
    let unknown: Vec<String> = p.toks.iter().filter(|t| !t.used && !t.comma).map(|t| t.text.clone()).collect();
    if !unknown.is_empty() { out.push(format!("I did not understand: {}.", unknown.join(", "))); }
    let color = reg.look(Thing::block(b.wall)).base;
    let mut c = Creation::Building(def); validate::creation(&mut c, reg).map_err(|e| e.0)?;
    Ok(Made { creation: c, instability: 0, color, notes: out, words: p.toks.iter().filter(|t| !t.comma).map(|t| (t.text.clone(), t.used)).collect(), found: vec![] })
}
