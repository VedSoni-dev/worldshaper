//! Keyless text: weighted, tone-filtered, recursive templates. An event always renders the same sentence,
//! because the choice is `rng(seed, event id, hash(symbol))`.
use super::defs::{Alt, Library, Tone};
use ws_types::*;

/// Lines, titles and names. History texts (`x.`, `av.`, `lore.`, `*.x`, `*.text`) may run to the book's 240.
pub const MAX_LEN: usize = 160;
pub const MAX_TEXT: usize = 240;
pub fn limit(symbol: &str) -> usize { if symbol.starts_with("x.") || symbol.starts_with("b.") || symbol.contains(".bio") || symbol.starts_with("av.") || symbol.starts_with("lore.") || symbol.ends_with(".x") || symbol.ends_with(".text") { MAX_TEXT } else { MAX_LEN } }
const MAX_DEPTH: u8 = 4;
const ENTITY: u64 = 0xD1;

/// Values for `{actor} {victim} {species} {other} {place} {block} {belief} {count} {ago} {title} {name} {event} {law}`.
#[derive(Clone, Default, Debug)]
pub struct Slots { pub actor: String, pub victim: String, pub species: String, pub species_pl: String, pub other: String, pub place: String, pub block: String, pub belief: String, pub count: u32, pub ago: String, pub title: String, pub name: String, pub event: String, pub law: String, /** The power a belief is about, named once per belief. */ pub god: String }

fn slot<'a>(s: &'a Slots, name: &str, num: &'a mut String) -> Option<&'a str> {
    fn or<'a>(v: &'a str, d: &'a str) -> &'a str { if v.is_empty() { d } else { v } }
    Some(match name {
        "actor" => or(&s.actor, "someone"), "victim" => or(&s.victim, "a neighbour"), "species" => or(&s.species, "wild thing"), "other" => or(&s.other, "the others"),
        "place" => or(&s.place, "the valley"), "block" => or(&s.block, "the ground"), "belief" => or(&s.belief, "the old saying"), "ago" => or(&s.ago, "not long ago"),
        "title" => or(&s.title, "the Newcomer"), "name" => or(&s.name, "it"), "event" => or(&s.event, "what happened"), "law" => or(&s.law, "the way of things"), "god" => or(&s.god, "the old powers"),
        "count" => { *num = s.count.to_string(); num.as_str() }
        // Plural ending for whatever was counted: "{count} day{s}".
        "s" => if s.count == 1 { "" } else { "s" },
        _ => return None,
    })
}
pub fn plural(w: &str) -> String {
    let l = w.to_ascii_lowercase();
    if l.ends_with("deer") || l.ends_with("fish") || l.ends_with("kin") || l.ends_with("folk") { return w.to_string(); }
    if l.ends_with("wolf") { return format!("{}ves", &w[..w.len() - 1]); }
    if l.ends_with('s') || l.ends_with('x') || l.ends_with("ch") || l.ends_with("sh") { return format!("{w}es"); }
    if l.ends_with('y') && !l.ends_with("ay") && !l.ends_with("ey") && !l.ends_with("oy") { return format!("{}ies", &w[..w.len() - 1]); }
    format!("{w}s")
}
pub fn cap(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }
fn article(s: &str) -> String { let v = s.chars().next().is_some_and(|c| "aeiouAEIOU".contains(c)); format!("{} {s}", if v { "an" } else { "a" }) }

fn choose<'a>(alts: &'a [Alt], symbol: &str, seed: u64, event: u64, tone: Tone) -> Option<&'a Alt> {
    let fits = |a: &&Alt| a.tone == Tone::Any || a.tone == tone;
    let total: u32 = alts.iter().filter(fits).map(|a| a.w as u32).sum();
    let mut rng = Rng::new(seed, event, ENTITY, rng::hash_str(symbol));
    if total == 0 { return rng.pick(alts); }
    let mut r = rng.below(total);
    for a in alts.iter().filter(fits) { if r < a.w as u32 { return Some(a); } r -= a.w as u32; }
    None
}

/// Expand `{...}` in `text`. Unknown names expand to nothing.
fn fill(lib: &Library, text: &str, seed: u64, event: u64, tone: Tone, s: &Slots, depth: u8, out: &mut String) {
    let mut rest = text;
    while let Some(a) = rest.find('{') {
        out.push_str(&rest[..a]);
        let Some(b) = rest[a..].find('}') else { rest = &rest[a + 1..]; continue };
        let mut name = &rest[a + 1..a + b]; rest = &rest[a + b + 1..];
        let mut mods: [u8; 3] = [0; 3]; let mut n = 0;
        while n < 3 { let m = if let Some(x) = name.strip_suffix(".cap") { name = x; b'c' } else if let Some(x) = name.strip_suffix(".pl") { name = x; b'p' } else if let Some(x) = name.strip_suffix(".a") { name = x; b'a' } else { break }; mods[n] = m; n += 1; }
        let mut num = String::new(); let mut v;
        if name == "species" && mods[..n].contains(&b'p') && !s.species_pl.is_empty() { v = s.species_pl.clone(); mods.iter_mut().for_each(|m| if *m == b'p' { *m = 0 }); }
        else if let Some(x) = slot(s, name, &mut num) { v = x.to_string(); }
        else { v = String::new(); if depth < MAX_DEPTH && let Some(alt) = lib.grammar.get(name).and_then(|alts| choose(alts, name, seed, event, tone)) { fill(lib, &alt.text, seed, event, tone, s, depth + 1, &mut v); } }
        // Modifiers were read right to left; apply them left to right.
        for m in mods[..n].iter().rev() { match m { b'c' => v = cap(&v), b'p' => v = plural(&v), b'a' => v = article(&v), _ => {} } }
        out.push_str(&v);
    }
    out.push_str(rest);
}
fn trim(mut s: String, max: usize) -> String {
    if s.chars().count() <= max { return s; }
    let cut = s.char_indices().nth(max - 1).map(|(i, _)| i).unwrap_or(s.len()); s.truncate(cut);
    if let Some(i) = s.rfind(' ') { s.truncate(i); }
    while s.ends_with([',', ';', ':', ' ']) { s.pop(); }
    s.push('…'); s
}
/// A full sentence for `symbol`. Empty when the symbol is unknown.
pub fn render(lib: &Library, symbol: &str, seed: u64, event: u32, tone: Tone, s: &Slots) -> String { cap(&word(lib, symbol, seed, event as u64, tone, s)) }
/// The same without capitalising, for names and fragments.
pub fn word(lib: &Library, symbol: &str, seed: u64, event: u64, tone: Tone, s: &Slots) -> String {
    let mut out = String::new();
    if let Some(alt) = lib.grammar.get(symbol).and_then(|alts| choose(alts, symbol, seed, event, tone)) { fill(lib, &alt.text, seed, event, tone, s, 1, &mut out); }
    trim(out, limit(symbol))
}
/// Fill a literal text (law names and texts).
pub fn fill_text(lib: &Library, text: &str, seed: u64, event: u32, tone: Tone, s: &Slots) -> String { let mut out = String::new(); fill(lib, text, seed, event as u64, tone, s, 1, &mut out); trim(out, MAX_TEXT) }

/// The nth alternative of a rule as a plain word (no expansion). Tables used this way hold exactly `NAME_TABLE` words.
fn nth<'a>(lib: &'a Library, symbol: &str, n: usize) -> &'a str { lib.grammar.get(symbol).filter(|a| !a.is_empty()).map(|a| a[n % a.len()].text.as_str()).unwrap_or("") }
/// Size of the place-name tables. With `x + 6 z` as the index, no two regions within four steps of each other share a word.
pub const NAME_TABLE: usize = 31;
/// A region's name: a compound ("Thornwick") or `<adjective> <feature>` ("Low Fen"), endings and features by biome.
/// Authored places (prehistory) keep their names. Neighbouring regions never share a root or an adjective.
pub fn place_name(lib: &Library, w: &dyn WorldRead, r: RegionId) -> String {
    for p in &lib.prehistory { if !p.place.is_empty() && RegionId::of(BlockPos::new(p.at.0, 0, p.at.1)) == r { return p.place.clone(); } }
    let (cx, cz) = r.center(); let key = rng::hash_pos(0x9_1ACE, r.x, 0, r.z); let s = Slots::default();
    let i = (r.x as i64 + 6 * r.z as i64 + (rng::hash2(w.seed(), 0x9_1ACE) % NAME_TABLE as u64) as i64).rem_euclid(NAME_TABLE as i64) as usize;
    let biome = w.biome(cx, cz); let by = |pre: &str| { let b = format!("{pre}.{biome}"); if lib.has(&b) { b } else { pre.to_string() } };
    if rng::hash2(key, w.seed()) % 5 < 3 {
        let (root, end) = (nth(lib, "place.root", i), word(lib, &by("place.suffix"), w.seed(), key, Tone::Any, &s));
        if !root.is_empty() && !end.is_empty() { return format!("{}{end}", cap(root)); }
    }
    let (adj, feature) = (nth(lib, "place.adj", i), word(lib, &by("place.feature"), w.seed(), key, Tone::Any, &s));
    if adj.is_empty() || feature.is_empty() { format!("the land at {cx}, {cz}") } else { format!("{} {}", cap(adj), cap(&feature)) }
}
/// A person's full name from the world's syllables; the same key always gives the same person.
pub fn person_name(lib: &Library, seed: u64, key: u64) -> String { let n = word(lib, "person.name", seed, key, Tone::Any, &Slots::default()); if n.is_empty() { "A stranger".into() } else { n } }
/// The name of the power behind a belief.
pub fn god_name(lib: &Library, seed: u64, topic: Sym) -> String { word(lib, "god.name", seed, topic.stable_hash(), Tone::Any, &Slots::default()) }
/// "today", "yesterday", "4 days ago".
pub fn ago(now: u64, then: u64, day: u64, bias: u32) -> String {
    let d = (now.saturating_sub(then) + bias as u64) / day.max(1);
    match d { 0 => "earlier today".into(), 1 => "yesterday".into(), 2..=40 => format!("{d} days ago"), _ => "long ago".into() }
}
/// `<epithet> <root>` for a new species; `taken` says whether a key is in use. Tries the two strongest changed props, then adds a syllable.
pub fn species_name(lib: &Library, seed: u64, event: u32, props: &[Prop], root: &str, taken: &dyn Fn(Sym) -> bool) -> (Sym, String) {
    let s = Slots::default(); let root = root.trim().to_ascii_lowercase(); let mut last = String::new();
    for (i, p) in props.iter().take(2).enumerate() {
        let sym = format!("epithet.{}", p.name().to_ascii_lowercase());
        let e = word(lib, if lib.has(&sym) { &sym } else { "epithet.any" }, seed, event as u64 + i as u64 * 7919, Tone::Any, &s);
        if e.is_empty() { continue; }
        let name = format!("{} {root}", cap(&e)); let key = Sym::slug(&name);
        if key.is_some() && !taken(key) { return (key, name); }
        last = cap(&e);
    }
    if last.is_empty() { last = "Odd".into(); }
    for i in 0..24u64 {
        let syl = word(lib, "syllable", seed, event as u64 * 31 + i, Tone::Any, &s);
        let name = format!("{last}{} {root}", if syl.is_empty() { format!("{i}") } else { syl }); let key = Sym::slug(&name);
        if key.is_some() && !taken(key) { return (key, name); }
    }
    let name = format!("{last} {root} {event}"); (Sym::slug(&name), name)
}
