//! Interned names. Every content reference in rules, laws and saves is a `Sym`; it serialises as its string,
//! so files need no id remapping. Equality is one u32 compare. Ordering compares strings (deterministic).
use parking_lot::RwLock;
use rustc_hash::FxHashMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sym(u32);

pub const MAX_KEY_LEN: usize = 48;
/// Interned strings are never freed, so hostile files must not be able to create them without limit.
pub const MAX_SYMS: usize = 200_000;

struct Table { map: FxHashMap<&'static str, u32>, names: Vec<&'static str> }
static TABLE: LazyLock<RwLock<Table>> = LazyLock::new(|| {
    let mut map = FxHashMap::default(); map.insert("", 0);
    RwLock::new(Table { map, names: vec![""] })
});

impl Sym {
    pub const NONE: Sym = Sym(0);
    /// Intern a trusted key. Do not call in hot loops: cache the result.
    pub fn new(s: &str) -> Sym { Self::try_new(s).unwrap_or(Sym::NONE) }
    /// None when the key is malformed or the table is full.
    pub fn try_new(s: &str) -> Option<Sym> {
        if s.len() > MAX_KEY_LEN || !s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b':' || b == b'.') { return None; }
        if let Some(&i) = TABLE.read().map.get(s) { return Some(Sym(i)); }
        let mut t = TABLE.write();
        if let Some(&i) = t.map.get(s) { return Some(Sym(i)); }
        if t.names.len() >= MAX_SYMS { return None; }
        let st: &'static str = Box::leak(s.to_owned().into_boxed_str());
        let i = t.names.len() as u32; t.names.push(st); t.map.insert(st, i);
        Some(Sym(i))
    }
    /// Make a legal key from free text: "Moon Wolf!" -> "moon_wolf".
    pub fn slug(s: &str) -> Sym {
        let mut o = String::new();
        for c in s.chars() { if o.len() >= 40 { break; } let c = c.to_ascii_lowercase(); if c.is_ascii_alphanumeric() { o.push(c) } else if !o.ends_with('_') && !o.is_empty() { o.push('_') } }
        Sym::new(o.trim_end_matches('_'))
    }
    pub fn as_str(self) -> &'static str { TABLE.read().names[self.0 as usize] }
    #[inline] pub fn is_none(self) -> bool { self.0 == 0 }
    #[inline] pub fn is_some(self) -> bool { self.0 != 0 }
    /// Stable across runs and machines, unlike the internal index.
    pub fn stable_hash(self) -> u64 { crate::rng::hash_str(self.as_str()) }
}
impl Default for Sym { fn default() -> Self { Sym::NONE } }
impl std::fmt::Debug for Sym { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "'{}", self.as_str()) } }
impl std::fmt::Display for Sym { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(self.as_str()) } }
impl PartialOrd for Sym { fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> { Some(self.cmp(o)) } }
impl Ord for Sym { fn cmp(&self, o: &Self) -> std::cmp::Ordering { if self.0 == o.0 { std::cmp::Ordering::Equal } else { self.as_str().cmp(o.as_str()) } } }
impl From<&str> for Sym { fn from(s: &str) -> Self { Sym::new(s) } }
impl Serialize for Sym { fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { s.serialize_str(self.as_str()) } }
impl<'de> Deserialize<'de> for Sym {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl serde::de::Visitor<'_> for V {
            type Value = Sym;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("a lowercase key") }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Sym, E> { Sym::try_new(v).ok_or_else(|| E::custom(format!("bad key {:?}", v.chars().take(60).collect::<String>()))) }
        }
        d.deserialize_str(V)
    }
}
/// `sym!("wolf")`: interned once per call site, then a plain load.
#[macro_export] macro_rules! sym { ($s:literal) => {{ static S: std::sync::LazyLock<$crate::Sym> = std::sync::LazyLock::new(|| $crate::Sym::new($s)); *S }}; }
