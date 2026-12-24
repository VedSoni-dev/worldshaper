//! Change something you made, in words: "bigger", "less angry", "make it follow me", "blue", "no horns",
//! "stop exploding", "call it Bramble". Pure: the result still has to go through the Proving Ground.
use crate::{color, describe, lexicon::{lexicon, tokens, Class, LinkKind}, make, promise::{self, carried, Check, Want}, repair::{self, Miss}};
use ws_types::*;
use Prop as P;

pub struct Tweaked { pub creation: Creation, /** what changed, plain sentences */ pub notes: Vec<String>, /** words nobody understood */ pub unknown: Vec<String>, /** promises the tweak itself makes, to be proven */ pub promises: Vec<promise::Promise> }

const LEAD: &[&str] = &["please ", "i want it to be ", "i want it to ", "i want it ", "it should be ", "it should ", "should be ", "should ", "make it so it ", "make it be ", "make it ", "make them ", "make her ", "make him ", "let it ", "have it ", "can it be ", "can it ", "could it be ", "could it ", "be ", "to "];
const GIVE: &[&str] = &["give it ", "give them ", "add ", "with "];
const TAKE: &[&str] = &["remove the ", "remove its ", "remove ", "take away the ", "take away its ", "take away ", "take off the ", "take off its ", "without ", "no more ", "lose the "];
const STOP: &[&str] = &["stop ", "no longer ", "never ", "do not ", "does not ", "dont ", "doesnt ", "not "];

fn strip<'a>(s: &'a str, pre: &[&str]) -> (&'a str, bool) { let mut s = s; let mut any = false; loop { let mut hit = false; for p in pre { if let Some(r) = s.strip_prefix(p) { s = r; hit = true; any = true; break; } } if !hit { return (s, any); } } }
/// "angrier" -> "angry", "friendliest" -> "friendly".
fn plain_degree(w: &str) -> String { if let Some(s) = w.strip_suffix("ier") { format!("{s}y") } else if let Some(s) = w.strip_suffix("iest") { format!("{s}y") } else { w.to_string() } }

pub fn tweak(c: &Creation, words: &str, reg: &Registry) -> Tweaked {
    let lx = lexicon();
    let kind = c.thing().kind;
    let mut out = Tweaked { creation: c.clone(), notes: vec![], unknown: vec![], promises: vec![] };
    let clean = text::clean(words, limits::DESCRIBE_LEN).to_lowercase();
    // a new name
    for pre in ["call it ", "name it ", "rename it to ", "rename it ", "called "] { if let Some(n) = clean.strip_prefix(pre) { let name = text::title_case(&text::clean(n.trim_end_matches(['.', '!']), 24)); if name.chars().any(|ch| ch.is_alphabetic()) && crate::naming::clean_word(&name.to_lowercase()) { set_name(&mut out.creation, &name); out.notes.push(format!("It answers to {name} now.")); } else { out.notes.push("That name will not stick.".into()); } return out; } }
    let (rest, _) = strip(&clean, LEAD);
    let (rest, give) = strip(rest, GIVE);
    let (rest, take) = strip(rest, TAKE);
    let (rest, stop) = strip(rest, STOP);
    let (rest, _) = strip(rest, &["be ", "being ", "so "]);
    let toks: Vec<String> = tokens(rest, 40).into_iter().map(|w| plain_degree(&w)).collect();
    let lt = describe::lex_tokens(&toks, lx);
    let mut sign = if take || stop { -1i16 } else { 1 }; let mut amount = 20i16; let mut i = 0; let mut clause_from: Option<usize> = None;
    while i < lt.len() {
        let t = &lt[i];
        if t.comma { i += 1; continue; }
        match t.text.as_str() { "more" | "extra" => { sign = 1; i += 1; continue; } "less" | "fewer" => { sign = -1; i += 1; continue; } "much" | "far" | "way" | "lot" | "lots" | "really" | "very" => { amount = 35; i += 1; continue; } "bit" | "little" | "slightly" | "touch" | "somewhat" => { amount = 10; i += 1; continue; } "a" | "an" | "the" | "and" | "it" | "its" | "be" | "too" | "also" | "than" | "before" | "now" => { i += 1; continue; } _ => {} }
        let Some(e) = t.lex else { out.unknown.push(t.text.clone()); i += 1; continue };
        match e.c {
            Class::Quant => { if e.x < 0 { sign = -sign; } else if e.x > 100 { amount = 35; } else if e.x > 0 && e.x < 100 { amount = 10; } }
            Class::Glue | Class::Num | Class::Alias | Class::Echo => {}
            Class::Colour => { if !matches!(out.creation, Creation::Building(_)) { let mut l = make::look(&out.creation); l.base = color::mix(l.base, e.col, 0.85); if color::dist(l.base, l.accent) < 0.06 { l.accent = color::lighten(l.base, if color::lightness(l.base) > 0.5 { -0.18 } else { 0.18 }); } make::set_look(&mut out.creation, l); out.notes.push(format!("It is {} now.", t.text)); out.promises.push(promise::Promise { text: format!("is {}", t.text), check: Check::Colour(e.col), src: promise::Src::Words }); } }
            Class::Part => { let wanted = sign > 0 && !t.hit.negated; let chk = Check::Part(e.part.unwrap_or(crate::lexicon::PartKind::Tail), wanted, 0); if repair::fix_static(&mut out.creation, &chk, reg).is_some() { if kind == ThingKind::Creature { for (k, v) in &e.d { add(&mut out.creation, *k, if wanted { *v } else { -*v }); } } out.notes.push(if wanted { format!("It has {} now.", e.word()) } else { format!("No more {}.", e.word()) }); out.promises.push(promise::Promise { text: if wanted { format!("has {}", e.word()) } else { format!("has no {}", e.word()) }, check: chk, src: promise::Src::Words }); } else { out.notes.push(format!("It has no place for {}.", e.word())); } sign = if take || stop { -1 } else { 1 }; }
            Class::Adj => {
                // relative: "bigger" moves it a step, it does not jump to "big"
                let ask = e.d.iter().copied().filter(|x| make::legal(kind, x.0) || carried(kind, x.0).is_some()).max_by_key(|x| x.1.abs()).map(|(p, v)| (p, v.signum())).or_else(|| e.set.iter().find(|x| make::legal(kind, x.0) || carried(kind, x.0).is_some()).map(|(p, v)| (*p, if *v >= 50 { 1 } else { -1 })));
                let neg = t.hit.negated;
                match ask {
                    Some((p, dir)) => {
                        let p2 = if p == P::Size && kind != ThingKind::Creature { P::Mass } else if make::legal(kind, p) { p } else { carried(kind, p).unwrap_or(p) };
                        let before = make::props(&out.creation).get(p2);
                        let d = sign * dir * if neg { -1 } else { 1 } * amount;
                        add(&mut out.creation, p2, d);
                        let after = make::props(&out.creation).get(p2);
                        out.notes.push(if after == before { format!("It cannot be {} {} than it is.", if d > 0 { "more" } else { "less" }, e.word()) } else { format!("{} {}: {} went from {before} to {after}.", if (d > 0) == (dir > 0) { "More" } else { "Less" }, e.word(), p2.name().to_lowercase()) });
                        if after != before { out.promises.push(promise::Promise { text: format!("is {} {}", if (d > 0) == (dir > 0) { "more" } else { "less" }, e.word()), check: Check::Prop(p2, if after > before { Want::AtLeast(after.saturating_sub(4).max(1)) } else { Want::AtMost(after.saturating_add(4)) }), src: promise::Src::Words }); }
                    }
                    None => out.notes.push(format!("\"{}\" means little for {}.", e.word(), crate::acts::article(&kind.label().to_lowercase()))),
                }
                sign = if take || stop { -1 } else { 1 }; amount = 20;
            }
            Class::Verb | Class::When => { clause_from = Some(i); break; }
            Class::Link if matches!(e.link, Some(LinkKind::That | LinkKind::Make)) => { clause_from = Some(i + usize::from(e.link == Some(LinkKind::That))); break; }
            Class::Link => {}
            Class::Noun | Class::Group | Class::Kind => { if give { clause_from = None; out.unknown.push(t.text.clone()); } }
        }
        i += 1;
    }
    // doing words: read them as promises and write the rules for them
    if let Some(at) = clause_from {
        let said: Vec<&str> = lt[at..].iter().map(|t| t.text.as_str()).collect();
        let sentence = format!("thing that {}{}", if stop { "never " } else { "" }, said.join(" "));
        let r = promise::read(&sentence, kind, reg);
        for u in r.unknown { if u != "thing" && !out.unknown.contains(&u) { out.unknown.push(u); } }
        for pr in r.promises {
            let done = match &pr.check {
                Check::Deed(d) if d.not || stop => { let mut d2 = d.clone(); d2.not = true; repair::fix_deed(&mut out.creation, &d2, Miss::Forbidden, 0, reg).map(|_| format!("It no longer {}.", pr.text.trim_start_matches("never "))) }
                Check::Deed(d) => repair::fix_deed(&mut out.creation, d, Miss::NoRule, 0, reg).map(|_| format!("Now it {}.", pr.text)),
                chk => repair::fix_static(&mut out.creation, chk, reg).map(|_| format!("Now it {}.", pr.text)).or_else(|| promise::holds(chk, &out.creation, reg).filter(|v| v.kept()).map(|_| format!("It already {}.", pr.text))),
            };
            match done { Some(n) => { out.notes.push(n); out.promises.push(pr); } None => out.notes.push(format!("I could not make it {}.", pr.text)) }
        }
    }
    if !out.unknown.is_empty() { out.notes.push(format!("I did not understand: {}.", out.unknown.join(", "))); }
    if out.notes.is_empty() { out.notes.push("Nothing in that I could change.".into()); }
    let _ = validate::creation(&mut out.creation, reg);
    out
}
fn add(c: &mut Creation, k: Prop, d: i16) { if let Some(p) = make::props_mut(c) { let v = (p.get(k) as i16 + d).clamp(0, 100) as u8; p.set(k, v); } }
fn set_name(c: &mut Creation, n: &str) { match c { Creation::Block(d) => d.name = n.into(), Creation::Item(d) => d.name = n.into(), Creation::Species(d) => { d.name = n.into(); d.plural = make::plural(n); } Creation::Spell(d) => d.name = n.into(), Creation::Building(d) => d.name = n.into() } }
