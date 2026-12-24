//! The words the game understands. Data lives in ws-content/content/lexicon/*.ron; adding a word never needs code.
use crate::acts::{Act, When};
use rustc_hash::FxHashMap;
use serde::Deserialize;
use std::sync::OnceLock;
use ws_types::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
pub enum Class { #[default] Noun, Adj, Verb, When, Quant, Part, Kind, Colour, Link, Group, Num, Glue,
    /** A word from another language: read as the English in `like`. */ Alias,
    /** A name from someone else's story: `like` describes an original cousin, and the name is never used. */ Echo }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
pub enum LinkKind { That, With, Of, And, Is, Has, Into, Called, Without, Make, Like }
/// A body or building part.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
pub enum PartKind { Wings, Horns, Spikes, Mane, Shell, Tail, Legs, Neck, Head, Eyes, Ears, Fangs, Fins, Fur, Door, Window, Chimney, Roof, Garden, Turret, Light, Bell, Bed, Fence, Floor, Wall, Moat, Hearth, Crate, Flag }
/// Starting point for a noun's properties, so entries only list what is special.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
pub enum Mat { Stone, Soil, Sand, Wood, Leaf, Plant, Metal, Gem, Glass, Liquid, Gas, Cloth, Flesh, Food, Ice, Fire, Light, Beast, Bird, Fish, Bug, Spirit, Tool, Weapon, Wear, Trinket }
/// Building shapes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
pub enum Tpl { House, Hut, Tower, Wall, Bridge, Temple, Pyramid, Well, Statue, Lighthouse, Castle, Barn, Arch, Fountain, Dome, Tent, Circle, Maze, Garden, Tomb, Stairs, Pillar, Ship, Windmill }

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Lex {
    /// Word or phrase and its synonyms, separated by `|`. Plurals and verb endings are found automatically.
    pub w: String, pub c: Class,
    /// Stem used in made-up names; "mush/shroom" gives a different front and back half.
    pub s: String,
    pub k: Option<ThingKind>, /** Shipped content this noun stands for. */ pub base: Sym, /** Borrow everything from another noun. */ pub like: String, pub m: Option<Mat>,
    pub p: Props, /** Changes when used as a describing word. */ pub d: Vec<(Prop, i16)>, pub set: Vec<(Prop, u8)>,
    pub col: u32, pub acc: u32, pub pat: Option<Pattern>,
    pub plan: Option<BodyPlan>, pub body: Vec<PartKind>, pub part: Option<PartKind>,
    pub shape: Option<Shape>, pub role: Option<ItemRole>, pub slot: Option<ArmorSlot>, pub tool: Option<ToolClass>, pub tags: Vec<Sym>, pub icon: Sym, pub voice: Sym,
    pub act: Option<Act>, /** Verb only makes sense for something alive. */ pub animate: bool, pub when: Option<When>, /** A noun phrase may follow ("near water"). */ pub obj: bool,
    /// Quant: multiplier x100 (negative = not). Num: the number. Verb/Adj: base power.
    pub x: i16,
    pub sel: Option<Sel>, pub who: Option<Who>, pub tpl: Option<Tpl>, pub form: Option<SpellForm>, pub link: Option<LinkKind>,
    /// What the small ones are called ("lamb"), for naming tiny creatures.
    pub young: String,
}
impl Lex {
    pub fn word(&self) -> &str { self.w.split('|').next().unwrap_or("").trim() }
    pub fn stem(&self) -> (&str, &str) { let s = if self.s.is_empty() { self.word().rsplit(' ').next().unwrap_or("") } else { &self.s }; match s.split_once('/') { Some((a, b)) => (a, b), None => (s, s) } }
}

pub struct Lexicon { pub entries: Vec<Lex>, map: FxHashMap<String, u32>, by_base: FxHashMap<(ThingKind, Sym), u32>, pub errors: Vec<String>, pub max_words: usize }

/// How a token matched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hit { pub ix: u32, pub participle: bool, pub plural: bool, pub negated: bool, pub fuzzy: bool }

pub fn lexicon() -> &'static Lexicon { static L: OnceLock<Lexicon> = OnceLock::new(); L.get_or_init(Lexicon::load) }

impl Lexicon {
    fn load() -> Lexicon {
        let mut errors = Vec::new();
        let entries: Vec<Lex> = ws_content::load_folder("lexicon", &mut errors);
        let mut map = FxHashMap::default(); let mut max_words = 1;
        for (i, e) in entries.iter().enumerate() {
            for w in e.w.split('|') { let w = w.trim(); if w.is_empty() { continue; } max_words = max_words.max(w.split(' ').count());
                if let Some(old) = map.insert(w.to_string(), i as u32) && old != i as u32 { errors.push(format!("lexicon: \"{w}\" is listed twice")); } }
        }
        let mut lx = Lexicon { entries, map, by_base: FxHashMap::default(), errors, max_words };
        for (i, e) in lx.entries.iter().enumerate() {
            if matches!(e.c, Class::Alias | Class::Echo) { if e.like.is_empty() { lx.errors.push(format!("lexicon: \"{}\" needs a `like`", e.word())); } for w in e.like.split(' ') { if lx.find(w).is_none() && !lx.map.keys().any(|k| k.split(' ').any(|x| x == w)) { lx.errors.push(format!("lexicon: \"{}\" is read as \"{}\", but \"{w}\" is not a known word", e.word(), e.like)); } } }
            else if !e.like.is_empty() && !lx.map.contains_key(e.like.as_str()) { lx.errors.push(format!("lexicon: \"{}\" is like unknown \"{}\"", e.word(), e.like)); }
            if !e.young.is_empty() && e.c != Class::Noun { lx.errors.push(format!("lexicon: \"{}\" has young but is not a noun", e.word())); }
            if e.c == Class::Noun && e.base.is_some() { let k = (lx.kind_of(e), e.base); if !lx.by_base.contains_key(&k) || e.word().replace(' ', "_") == e.base.as_str() { lx.by_base.insert(k, i as u32); } }
        }
        for (sign, word) in SIGNS { for w in word.split(' ').filter(|w| !w.is_empty()) { if lx.find(w).is_none() { lx.errors.push(format!("signs: {sign} is read as \"{word}\", but \"{w}\" is not a known word")); } } }
        lx
    }
    pub fn get(&self, ix: u32) -> &Lex { &self.entries[ix as usize] }
    pub fn index(&self, w: &str) -> Option<u32> { self.map.get(w).copied() }
    pub fn exact(&self, w: &str) -> Option<&Lex> { self.map.get(w).map(|i| self.get(*i)) }
    /// The noun that stands for a shipped thing, if any.
    pub fn for_thing(&self, t: Thing) -> Option<&Lex> { self.by_base.get(&(t.kind, t.key)).map(|i| self.get(*i)).or_else(|| self.exact(&t.key.as_str().replace('_', " ")).filter(|e| e.c == Class::Noun && self.kind_of(e) == t.kind)) }
    /// Follow `like` to the entry that holds the real data.
    pub fn root<'a>(&'a self, e: &'a Lex) -> &'a Lex { let mut cur = e; for _ in 0..4 { if cur.like.is_empty() || matches!(cur.c, Class::Alias | Class::Echo) { break; } match self.exact(&cur.like) { Some(n) => cur = n, None => break } } cur }
    pub fn kind_of(&self, e: &Lex) -> ThingKind { let r = self.root(e); e.k.or(e.m.map(|m| m.kind())).or(r.k).or(r.m.map(|m| m.kind())).unwrap_or(ThingKind::Block) }

    /// Look up one word, trying plain endings. Phrases are matched by the caller with `exact`.
    pub fn find(&self, w: &str) -> Option<Hit> {
        if let Some(i) = self.map.get(w) { return Some(Hit { ix: *i, ..Hit::default() }); }
        let n = w.len(); let mut best: Option<Hit> = None;
        let mut try_ = |s: &str, part: bool, pl: bool, neg: bool| { if best.is_none() && s.len() >= 2 && let Some(i) = self.map.get(s) { best = Some(Hit { ix: *i, participle: part, plural: pl, negated: neg, fuzzy: false }); } };
        let cut = |k: usize| &w[..n.saturating_sub(k)];
        let undouble = |s: &str| { let b = s.as_bytes(); if b.len() >= 3 && b[b.len() - 1] == b[b.len() - 2] { Some(s[..s.len() - 1].to_string()) } else { None } };
        if !w.is_ascii() { return None; }
        if w.ends_with("ies") && n > 4 { try_(&format!("{}y", cut(3)), false, true, false); }
        if w.ends_with("ves") && n > 4 { try_(&format!("{}f", cut(3)), false, true, false); try_(&format!("{}fe", cut(3)), false, true, false); }
        if w.ends_with("es") && n > 3 { try_(cut(2), false, true, false); }
        if w.ends_with('s') && n > 3 && !w.ends_with("ss") { try_(cut(1), false, true, false); }
        if w.ends_with("ing") && n > 5 { let s = cut(3); try_(s, true, false, false); try_(&format!("{s}e"), true, false, false); if let Some(u) = undouble(s) { try_(&u, true, false, false); } }
        if w.ends_with("ied") && n > 4 { try_(&format!("{}y", cut(3)), false, false, false); }
        if w.ends_with("ed") && n > 4 { let s = cut(2); try_(s, false, false, false); try_(cut(1), false, false, false); if let Some(u) = undouble(s) { try_(&u, false, false, false); } }
        if w.ends_with("less") && n > 6 { try_(cut(4), false, false, true); }
        if w.ends_with("proof") && n > 7 { try_(cut(5), false, false, true); }
        if w.ends_with("ily") && n > 5 { try_(&format!("{}y", cut(3)), false, false, false); }
        if w.ends_with("ly") && n > 4 { try_(cut(2), false, false, false); }
        for suf in ["ish", "like", "ful", "ness", "est", "er", "en", "y"] { if w.ends_with(suf) && n > suf.len() + 2 { let s = cut(suf.len()); try_(s, false, false, false); try_(&format!("{s}e"), false, false, false); if let Some(u) = undouble(s) { try_(&u, false, false, false); } } }
        for pre in ["un", "non", "in"] { if w.starts_with(pre) && n > pre.len() + 3 { let s = &w[pre.len()..]; if best.is_none() && let Some(i) = self.map.get(s) && matches!(self.get(*i).c, Class::Adj | Class::Verb) { best = Some(Hit { ix: *i, negated: true, ..Hit::default() }); } } }
        best
    }
    /// One letter off, for words of five letters or more.
    pub fn fuzzy(&self, w: &str) -> Option<Hit> {
        if w.len() < 4 || !w.is_ascii() { return None; }
        let mut best: Option<(&str, u32)> = None;
        if w.len() < 6 {
            // short words: only swapped neighbours or one letter lost, and only for words that name or do something
            let sorted = |s: &str| { let mut b = s.as_bytes().to_vec(); b.sort_unstable(); b }; let me = sorted(w);
            for (k, i) in &self.map { let e = self.get(*i); if !k.contains(' ') && (4..=7).contains(&k.len()) && k.as_bytes()[0] == w.as_bytes()[0] && matches!(e.c, Class::Noun | Class::Verb | Class::Adj | Class::Part) && within_one(k.as_bytes(), w.as_bytes()) && (k.len() == w.len() + 1 || (k.len() == w.len() && sorted(k) == me)) && best.is_none_or(|b| k.as_str() < b.0) { best = Some((k.as_str(), *i)); } }
            return best.map(|b| Hit { ix: b.1, fuzzy: true, ..Hit::default() });
        }
        for (k, i) in &self.map { if k.len().abs_diff(w.len()) <= 1 && !k.contains(' ') && k.len() >= 6 && k.as_bytes()[0] == w.as_bytes()[0] && within_one(k.as_bytes(), w.as_bytes()) && best.is_none_or(|b| k.as_str() < b.0) { best = Some((k.as_str(), *i)); } }
        best.map(|b| Hit { ix: b.1, fuzzy: true, ..Hit::default() })
    }
}

fn within_one(a: &[u8], b: &[u8]) -> bool {
    let (a, b) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let mut i = 0; while i < a.len() && a[i] == b[i] { i += 1; }
    if a.len() == b.len() { i < a.len() && (a[i + 1..] == b[i + 1..] || (i + 1 < a.len() && a[i] == b[i + 1] && a[i + 1] == b[i] && a[i + 2..] == b[i + 2..])) } else { a[i..] == b[i + 1..] }
}

/// Lowercase ASCII words; anything else is dropped. Hyphens split words.
pub fn tokens(text: &str, max: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new(); let mut cur = String::new();
    for ch in text.chars() {
        let c = fold(ch);
        if c.is_ascii_alphanumeric() { if cur.len() < 24 { cur.push(c.to_ascii_lowercase()); } } else if c == '\'' { } else { if !cur.is_empty() { out.push(std::mem::take(&mut cur)); }
            if matches!(c, ',' | '.' | ';' | '!' | '?' | ':') && out.last().is_some_and(|l| l != ",") { out.push(",".into()); } }
        if out.len() >= max { break; }
    }
    if !cur.is_empty() && out.len() < max { out.push(cur); }
    while out.last().is_some_and(|l| l == ",") { out.pop(); }
    out
}
fn fold(c: char) -> char {
    match c { 'à'..='å' | 'À'..='Å' => 'a', 'è'..='ë' | 'È'..='Ë' => 'e', 'ì'..='ï' | 'Ì'..='Ï' => 'i', 'ò'..='ö' | 'Ò'..='Ö' => 'o', 'ù'..='ü' | 'Ù'..='Ü' => 'u', 'ñ' | 'Ñ' => 'n', 'ç' | 'Ç' => 'c', '’' | '‘' => '\'', '-' | '–' | '—' | '_' => ' ', c => c }
}

impl Mat {
    /// (props, tags, tool, pattern, step sound)
    pub fn base(self) -> (&'static [(Prop, u8)], &'static [&'static str], ToolClass, Pattern, &'static str) {
        use {Mat::*, Prop as P};
        match self {
            Stone => (&[(P::Solid, 100), (P::Hard, 40), (P::Mass, 60), (P::Opaque, 100)], &["stone", "natural"], ToolClass::Mine, Pattern::Speckle, "step_stone"),
            Soil => (&[(P::Solid, 100), (P::Hard, 10), (P::Mass, 40), (P::Opaque, 100), (P::Fertile, 30), (P::Porous, 30)], &["soil", "natural"], ToolClass::Dig, Pattern::Grain, "step_soil"),
            Sand => (&[(P::Solid, 100), (P::Hard, 8), (P::Mass, 40), (P::Opaque, 100), (P::Loose, 80)], &["sand", "natural"], ToolClass::Dig, Pattern::Grain, "step_sand"),
            Wood => (&[(P::Solid, 100), (P::Hard, 25), (P::Mass, 30), (P::Opaque, 100), (P::Flammable, 50), (P::Fuel, 40), (P::Buoyant, 60)], &["wood"], ToolClass::Chop, Pattern::Bark, "step_wood"),
            Leaf => (&[(P::Solid, 60), (P::Hard, 4), (P::Mass, 5), (P::Opaque, 40), (P::Flammable, 70), (P::Fuel, 10), (P::Alive, 30), (P::Sunfed, 20)], &["leaf", "plant", "natural"], ToolClass::Cut, Pattern::Leaves, "step_grass"),
            Plant => (&[(P::Solid, 5), (P::Hard, 2), (P::Mass, 3), (P::Opaque, 10), (P::Flammable, 60), (P::Fuel, 5), (P::Alive, 40), (P::Sunfed, 30), (P::Growth, 20)], &["plant", "natural"], ToolClass::Cut, Pattern::Leaves, "step_grass"),
            Metal => (&[(P::Solid, 100), (P::Hard, 65), (P::Mass, 80), (P::Opaque, 100), (P::Conductive, 70), (P::Value, 30), (P::Meltable, 20)], &["metal"], ToolClass::Mine, Pattern::Flat, "step_stone"),
            Gem => (&[(P::Solid, 100), (P::Hard, 80), (P::Mass, 50), (P::Opaque, 40), (P::Brittle, 30), (P::Value, 70), (P::Charm, 30)], &["crystal"], ToolClass::Mine, Pattern::Facets, "step_stone"),
            Glass => (&[(P::Solid, 100), (P::Hard, 20), (P::Mass, 30), (P::Opaque, 5), (P::Brittle, 70)], &["glass", "built"], ToolClass::Mine, Pattern::Flat, "step_stone"),
            Liquid => (&[(P::Fluid, 60), (P::Wet, 80), (P::Mass, 30), (P::Opaque, 15)], &["liquid"], ToolClass::None, Pattern::Ripples, "step_water"),
            Gas => (&[(P::Solid, 3), (P::Opaque, 20), (P::Levity, 60), (P::Mass, 1)], &["natural"], ToolClass::None, Pattern::Swirl, "wind"),
            Cloth => (&[(P::Solid, 100), (P::Hard, 8), (P::Mass, 10), (P::Opaque, 100), (P::Flammable, 60), (P::Fuel, 15), (P::Bouncy, 20)], &["cloth", "built"], ToolClass::Cut, Pattern::Weave, "step_wood"),
            Flesh => (&[(P::Solid, 100), (P::Hard, 10), (P::Mass, 40), (P::Opaque, 100), (P::Edible, 40), (P::Decay, 30)], &["natural"], ToolClass::Cut, Pattern::Pores, "step_soil"),
            Food => (&[(P::Edible, 50), (P::Decay, 20), (P::Mass, 5)], &["food"], ToolClass::None, Pattern::Flat, "eat"),
            Ice => (&[(P::Solid, 100), (P::Hard, 25), (P::Mass, 40), (P::Opaque, 25), (P::Cold, 60), (P::Slick, 80), (P::Meltable, 70), (P::Brittle, 30)], &["ice", "natural"], ToolClass::Mine, Pattern::Frost, "step_snow"),
            Fire => (&[(P::Solid, 2), (P::Heat, 80), (P::Glow, 80), (P::Levity, 20), (P::Opaque, 5)], &["light"], ToolClass::None, Pattern::Swirl, "fire"),
            Light => (&[(P::Solid, 100), (P::Hard, 15), (P::Mass, 20), (P::Opaque, 30), (P::Glow, 80)], &["light", "built"], ToolClass::None, Pattern::Flat, "step_stone"),
            Beast => (&[(P::Alive, 40), (P::Speed, 45), (P::Senses, 50), (P::Hunger, 40), (P::Edible, 30), (P::Size, 25), (P::Mass, 35), (P::Strength, 20), (P::Breeds, 20)], &[], ToolClass::None, Pattern::Fur, "growl"),
            Bird => (&[(P::Alive, 20), (P::Speed, 50), (P::Senses, 60), (P::Hunger, 30), (P::Edible, 25), (P::Size, 10), (P::Mass, 8), (P::Flying, 70), (P::Fearful, 40), (P::Breeds, 25)], &["bird"], ToolClass::None, Pattern::Leaves, "bird"),
            Fish => (&[(P::Alive, 15), (P::Speed, 40), (P::Senses, 40), (P::Hunger, 30), (P::Edible, 40), (P::Size, 8), (P::Mass, 8), (P::Swimming, 90), (P::Fearful, 50), (P::Breeds, 30), (P::Wet, 30)], &["fish"], ToolClass::None, Pattern::Scales, "splash"),
            Bug => (&[(P::Alive, 8), (P::Speed, 40), (P::Senses, 40), (P::Hunger, 20), (P::Size, 4), (P::Mass, 2), (P::Breeds, 40), (P::Armor, 15)], &["insect"], ToolClass::None, Pattern::Dots, "hum"),
            Spirit => (&[(P::Alive, 30), (P::Speed, 35), (P::Senses, 60), (P::Levity, 45), (P::Glow, 40), (P::Magic, 40), (P::Stealth, 40), (P::Size, 20), (P::Mass, 2)], &["spirit"], ToolClass::None, Pattern::Swirl, "voice_high"),
            Tool => (&[(P::Hard, 50), (P::Sharp, 30), (P::Mass, 12)], &["tool"], ToolClass::None, Pattern::Flat, "hit"),
            Weapon => (&[(P::Hard, 50), (P::Sharp, 40), (P::Mass, 12), (P::Strength, 10)], &["weapon"], ToolClass::None, Pattern::Flat, "hit"),
            Wear => (&[(P::Hard, 20), (P::Armor, 15), (P::Mass, 10)], &[], ToolClass::None, Pattern::Weave, "step_wood"),
            Trinket => (&[(P::Value, 40), (P::Mass, 5), (P::Charm, 20)], &["treasure"], ToolClass::None, Pattern::Flat, "pickup"),
        }
    }
    pub fn kind(self) -> ThingKind { use Mat::*; match self { Beast | Bird | Fish | Bug | Spirit => ThingKind::Creature, Food | Tool | Weapon | Wear | Trinket => ThingKind::Item, _ => ThingKind::Block } }
}

/// Pictures and a few words in other scripts, read as plain English before anything else.
pub const SIGNS: &[(&str, &str)] = &[
    ("🔥", "fire"), ("🐺", "wolf"), ("🐱", "cat"), ("🐈", "cat"), ("🐶", "dog"), ("🐕", "dog"), ("💧", "water"), ("🌊", "water"), ("❄", "snow"), ("🧊", "ice"), ("⚡", "lightning"), ("🌩", "storm"), ("🌙", "moon"), ("🌕", "moon"), ("☀", "sun"), ("🌞", "sun"), ("⭐", "star"), ("🌟", "star"), ("✨", "sparkles"),
    ("🌳", "tree"), ("🌲", "pine"), ("🌴", "palm"), ("🌸", "flower"), ("🌺", "flower"), ("🌻", "sunflower"), ("🌹", "rose"), ("🌷", "tulip"), ("🍄", "mushroom"), ("🌵", "cactus"), ("🍀", "lucky grass"), ("🌿", "fern"), ("🍂", "leaf"), ("🐉", "dragon"), ("🐲", "dragon"), ("🗡", "sword"), ("⚔", "sword"), ("🛡", "shield"), ("🏹", "bow"), ("🔨", "hammer"), ("⛏", "pickaxe"), ("🪓", "axe"),
    ("🏠", "house"), ("🏡", "house"), ("🏰", "castle"), ("🗼", "tower"), ("⛺", "tent"), ("🌉", "bridge"), ("🐑", "sheep"), ("🐔", "chicken"), ("🐓", "rooster"), ("🐷", "pig"), ("🐖", "pig"), ("🐮", "cow"), ("🐄", "cow"), ("🐸", "frog"), ("🐍", "snake"), ("🕷", "spider"), ("🕸", "web"), ("🐝", "bee"), ("🦋", "butterfly"), ("🐛", "caterpillar"), ("🐜", "ant"), ("🐞", "ladybug"),
    ("🐟", "fish"), ("🐠", "fish"), ("🦈", "shark"), ("🐳", "whale"), ("🐋", "whale"), ("🐬", "dolphin"), ("🐙", "octopus"), ("🦀", "crab"), ("🐢", "turtle"), ("🐌", "snail"), ("🐦", "bird"), ("🦉", "owl"), ("🦅", "eagle"), ("🦆", "duck"), ("🐧", "penguin"), ("🦇", "bat"), ("🦊", "fox"), ("🐻", "bear"), ("🐼", "panda"), ("🐰", "rabbit"), ("🐇", "rabbit"), ("🐭", "mouse"), ("🐹", "hamster"), ("🐿", "squirrel"), ("🦔", "hedgehog"),
    ("🐴", "horse"), ("🐎", "horse"), ("🦄", "unicorn"), ("🦌", "deer"), ("🐐", "goat"), ("🐘", "elephant"), ("🦁", "lion"), ("🐯", "tiger"), ("🐒", "monkey"), ("🐵", "monkey"), ("🦍", "gorilla"), ("🦖", "dinosaur"), ("🦕", "dinosaur"), ("🐊", "crocodile"), ("🦎", "lizard"), ("🐫", "camel"),
    ("👻", "ghost"), ("💀", "skeleton"), ("☠", "skeleton"), ("🧟", "zombie"), ("🧛", "vampire"), ("🧙", "wizard"), ("🧚", "fairy"), ("🧜", "mermaid"), ("👹", "ogre"), ("👺", "goblin"), ("😈", "imp"), ("👽", "strange creature"), ("🤖", "robot"), ("👑", "crown"), ("💎", "gem"), ("💍", "ring"), ("🔔", "bell"), ("🔑", "key"), ("🎩", "hat"), ("👒", "hat"), ("👢", "boots"), ("🧪", "potion"), ("📖", "book"), ("📜", "scroll"), ("🪄", "wand"), ("🕯", "candle"), ("🏮", "lantern"), ("💡", "lantern"), ("🔦", "lantern"),
    ("💣", "bomb"), ("🧨", "firecracker"), ("🎆", "fireworks"), ("🚀", "rocket"), ("🪨", "stone"), ("🪵", "wood"), ("🧱", "brick"), ("🍎", "apple"), ("🍏", "apple"), ("🍒", "cherry"), ("🍓", "strawberry"), ("🍇", "grapes"), ("🍌", "banana"), ("🍞", "bread"), ("🧀", "cheese"), ("🍰", "cake"), ("🎂", "cake"), ("🍪", "cookie"), ("🍩", "donut"), ("🍯", "honey"), ("🥚", "egg"), ("🍖", "meat"), ("🍕", "pizza"), ("🍔", "burger"), ("🥕", "carrot"), ("🌶", "pepper"), ("🎃", "pumpkin"), ("🍭", "lollipop"), ("🍬", "candy"), ("🍫", "chocolate"),
    ("🪶", "feather"), ("🎵", "music"), ("🎶", "music"), ("🥁", "drum"), ("🎺", "trumpet"), ("🎸", "guitar"), ("🎻", "violin"), ("🌈", "rainbow"), ("☁", "cloud"), ("🌧", "rain"), ("🌨", "snow"), ("🌪", "tornado"), ("🌫", "cloud"), ("💨", "wind"), ("🌋", "lava"), ("🏔", "stone"), ("🌑", "darkness"), ("🕳", "void"),
    ("❤", "love"), ("💖", "love"), ("\u{fe0f}", ""), ("😀", "happy"), ("😃", "happy"), ("😄", "happy"), ("😊", "happy"), ("🙂", "happy"), ("😂", "laughs"), ("🤣", "laughs"), ("😡", "angry"), ("😠", "angry"), ("😢", "sad"), ("😭", "sad"), ("😴", "sleepy"), ("💤", "sleepy"), ("😱", "scared"), ("😨", "scared"), ("🥶", "frozen"), ("🥵", "hot"), ("😎", "brave"), ("🤢", "sick"), ("💩", "dung"), ("💥", "explodes"), ("💫", "sparkles"), ("🎁", "gift"), ("⚓", "heavy iron"), ("🧲", "magnet"), ("🪞", "mirror"), ("🧸", "teddy"), ("🎈", "balloon"), ("🪁", "kite"),
    ("大きい", "big"), ("小さい", "small"), ("の", ""), ("的", ""), ("火", "fire"), ("水", "water"), ("木", "tree"), ("石", "stone"), ("土", "soil"), ("金", "gold"), ("犬", "dog"), ("猫", "cat"), ("狼", "wolf"), ("龍", "dragon"), ("竜", "dragon"), ("龙", "dragon"), ("花", "flower"), ("月", "moon"), ("太陽", "sun"), ("日", "sun"), ("星", "star"), ("山", "stone"), ("氷", "ice"), ("冰", "ice"), ("雪", "snow"), ("雨", "rain"), ("風", "wind"), ("风", "wind"), ("魚", "fish"), ("鱼", "fish"), ("鳥", "bird"), ("鸟", "bird"), ("家", "house"), ("城", "castle"), ("剣", "sword"), ("剑", "sword"), ("光", "light"), ("闇", "darkness"), ("大", "big"), ("小", "small"),
    ("волк", "wolf"), ("огонь", "fire"), ("вода", "water"), ("дом", "house"), ("кот", "cat"), ("собака", "dog"), ("дракон", "dragon"), ("меч", "sword"), ("камень", "stone"), ("лёд", "ice"), ("лед", "ice"), ("цветок", "flower"), ("большой", "big"), ("маленький", "small"),
    ("आग", "fire"), ("पानी", "water"), ("घर", "house"), ("कुत्ता", "dog"), ("बिल्ली", "cat"), ("पत्थर", "stone"), ("نار", "fire"), ("ماء", "water"), ("بيت", "house"), ("قط", "cat"), ("كلب", "dog"), ("불", "fire"), ("물", "water"), ("집", "house"), ("고양이", "cat"), ("개", "dog"), ("용", "dragon"),
];
/// Swap pictures and other scripts for English words. Returns the new text and whether anything unreadable is left.
pub fn read_signs(text: &str) -> (String, bool) {
    let mut t = text.replace('ß', "ss");
    for (sign, word) in SIGNS { if t.contains(sign) { t = t.replace(sign, &format!(" {word} ")); } }
    let lost = t.chars().any(|c| !c.is_ascii() && c.is_alphabetic() && fold(c) == c) || t.chars().any(|c| (c as u32) >= 0x1F000);
    (t, lost)
}
