//! Made-up names: Lavawolf, Glowshroom, Grantern. Deterministic, ASCII, pronounceable.
use crate::lexicon::Lexicon;
use ws_types::*;

/// Lowercase letters only. `front` is used when the word leads a compound, `back` when it ends one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stem { pub front: String, pub back: String }
impl Stem {
    pub fn new(front: &str, back: &str) -> Stem { Stem { front: letters(front), back: letters(back) } }
    pub fn one(w: &str) -> Stem { Stem::new(w, w) }
    pub fn is_empty(&self) -> bool { self.front.is_empty() && self.back.is_empty() }
}
pub fn letters(s: &str) -> String { s.chars().filter(|c| c.is_ascii_alphabetic()).map(|c| c.to_ascii_lowercase()).collect() }
fn vowel(b: u8) -> bool { matches!(b, b'a' | b'e' | b'i' | b'o' | b'u' | b'y') }

/// Leading consonants, the first vowel cluster and one consonant: granite -> gran.
pub fn head(w: &str) -> String {
    let b = w.as_bytes(); let mut i = 0;
    while i < b.len() && !vowel(b[i]) { i += 1; }
    while i < b.len() && vowel(b[i]) { i += 1; }
    if i < b.len() { i += 1; }
    if i < 3 { while i < b.len() && !vowel(b[i]) { i += 1; } while i < b.len() && vowel(b[i]) { i += 1; } if i < b.len() && i + 1 < b.len() { i += 1; } }
    if i < 3 || b.len() <= 4 || b.len() - i <= 1 { return w.to_string(); }
    w[..i].to_string()
}
/// One consonant, the last vowel cluster (a final e does not count) and the rest: lantern -> tern.
pub fn tail(w: &str) -> String {
    let b = w.as_bytes(); let n = b.len(); if n <= 4 { return w.to_string(); }
    let mut end = n; if b[n - 1] == b'e' && n > 2 && !vowel(b[n - 2]) { end = n - 1; }
    let mut i = end; while i > 0 && !vowel(b[i - 1]) { i -= 1; }
    while i > 0 && vowel(b[i - 1]) { i -= 1; }
    if i == 0 { return w.to_string(); }
    let mut start = i; while start > 0 && !vowel(b[start - 1]) { start -= 1; }
    if start == 0 { return w.to_string(); } // one syllable: keep it whole
    let from = if i >= 2 && matches!(&w[i - 2..i], "th" | "sh" | "ch" | "ph" | "wh" | "st" | "gr" | "br" | "tr" | "dr" | "cr" | "fl" | "gl" | "bl") { i - 2 } else { i - 1 };
    // Too short to carry the word ("umbrella" -> "la"): take one more syllable ("rella").
    if n - from < 3 { let mut j = from; while j > 0 && !vowel(b[j - 1]) { j -= 1; } while j > 0 && vowel(b[j - 1]) { j -= 1; } if j > 0 { return w[j - 1..].to_string(); } return w.to_string(); }
    w[from..].to_string()
}
fn join(a: &str, b: &str) -> String {
    if a.is_empty() { return b.to_string(); }
        if b.is_empty() { return a.to_string(); }
    let (la, fb) = (a.as_bytes()[a.len() - 1], b.as_bytes()[0]);
    if la == fb && a.len() > 3 && b.len() > 3 { format!("{a}{}", &b[1..]) } else { format!("{a}{b}") }
}
const BLOCKED: &[&str] = &["fuck", "shit", "cunt", "nigg", "fag", "rape", "nazi", "bitch", "whore", "slut", "dick", "cock", "piss", "tits", "anus", "arse", "penis", "vagin", "porn", "kike", "spic", "chink", "retard", "twat", "wank", "cum", "jizz", "hitler", "pedo", "semen"];
pub fn clean_word(s: &str) -> bool { !BLOCKED.iter().any(|b| s.contains(b)) }
fn ok(s: &str) -> bool {
    let b = s.as_bytes();
    (4..=14).contains(&b.len()) && b.iter().any(|c| vowel(*c)) && !b.windows(3).any(|w| w[0] == w[1] && w[1] == w[2]) && clean_word(s)
        && !b.windows(5).any(|w| w.iter().all(|c| !vowel(*c)))
        // A clipped "night" must not start a name.
        && !(s.starts_with("nig") && !s.starts_with("night"))
}
pub fn title(s: &str) -> String { text::title_case(s) }

/// Blend a modifier and a dominant word. `adj` and `plain` give the last resort ("Ember Wolf").
pub fn coin(m: &Stem, d: &Stem, adj: &str, plain: &str) -> String {
    let mut c: Vec<String> = Vec::new();
    // A modifier that is already a long word stands on its own: "Goldapple Tree".
    if m.front.len() >= 8 && !plain.is_empty() { return title(&format!("{} {plain}", m.front)); }
    if !m.front.is_empty() && !d.back.is_empty() && m.front != d.back {
        let whole = join(&m.front, &d.back); if whole.len() <= 12 { c.push(whole); }
        c.push(join(&head(&m.front), &tail(&d.back)));
        c.push(join(&head(&d.front), &tail(&m.back)));
        let whole = join(&m.front, &d.back); if whole.len() <= 14 { c.push(whole); }
    }
    if let Some(n) = c.into_iter().find(|s| ok(s) && *s != d.back && *s != d.front && *s != m.front) { return title(&n); }
    let p = if plain.is_empty() { d.back.as_str() } else { plain };
    let a = if adj.is_empty() { if m.front.is_empty() { "odd" } else { m.front.as_str() } } else { adj };
    let n = title(&format!("{a} {p}")); if clean_word(&n.to_ascii_lowercase()) { n } else { "Odd Thing".into() }
}

/// The stem of anything in the registry: lexicon first, else from its name.
pub fn stem_of(t: Thing, name: &str, lx: &Lexicon) -> Stem {
    if let Some(e) = lx.for_thing(t) { let (a, b) = e.stem(); return Stem::new(a, b); }
    let words: Vec<String> = name.split(' ').map(letters).filter(|w| !w.is_empty()).collect();
    match words.as_slice() { [] => Stem::one(&letters(t.key.as_str())), [w] => Stem::one(w), [first, .., last] => Stem::new(first, last) }
}

/// "Wolf" -> "Wolf II" until the key is free.
pub fn unique(name: &str, taken: impl Fn(Sym) -> bool) -> (String, Sym) {
    const N: [&str; 9] = ["", " II", " III", " IV", " V", " VI", " VII", " VIII", " IX"];
    let base: String = name.chars().take(limits::NAME_LEN - 6).collect();
    for suf in N { let n = format!("{base}{suf}"); let k = Sym::slug(&n); if k.is_some() && !taken(k) { return (n, k); } }
    let n = format!("{base} X"); let k = Sym::slug(&n); (n, k)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn design_names() {
        assert_eq!(coin(&Stem::one("lava"), &Stem::one("wolf"), "", ""), "Lavawolf");
        assert_eq!(coin(&Stem::one("ice"), &Stem::one("torch"), "", ""), "Icetorch");
        assert_eq!(coin(&Stem::one("granite"), &Stem::one("lantern"), "", ""), "Grantern");
        assert_eq!(coin(&Stem::one("glow"), &Stem::new("mush", "shroom"), "", ""), "Glowshroom");
        assert_eq!(coin(&Stem::one("boom"), &Stem::one("chicken"), "", ""), "Boomchicken");
        assert_eq!(coin(&Stem::one("stone"), &Stem::one("feather"), "", ""), "Stonefeather");
        assert_eq!(coin(&Stem::one("goldapple"), &Stem::one("tree"), "", "Tree"), "Goldapple Tree");
        assert_eq!(head("granite"), "gran"); assert_eq!(tail("lantern"), "tern"); assert_eq!(tail("sheep"), "sheep");
        assert!(!ok("xxxx") && !ok("abc"));
    }
}
