//! What was typed, as the world hears it. Pictures, other languages, borrowed names, rude words, shrugs and jokes
//! become plain words the describer knows, and every change is said out loud. Also the known-vocabulary rule:
//! words for things never met are heard as their closest known cousin.
use crate::{acts::Act, lexicon::{lexicon, read_signs, tokens, Class, Lex, Lexicon}, make, naming};
use ws_types::*;

/// The sentence to describe, what had to be changed to get there, and a fixed name when the answer is a set piece.
#[derive(Default)]
pub struct Heard { pub words: Vec<String>, pub notes: Vec<String>, pub name: Option<String>, /** nothing was typed at all */ pub blank: bool }

/// What the maker has met. `thing` says whether a thing of the world is known; `act` whether a behaviour has been seen.
pub struct Known<'a> { pub thing: &'a dyn Fn(Thing) -> bool, pub act: &'a dyn Fn(Act) -> bool }

const RUDE: &[&str] = &["fuck", "fucking", "fucker", "fucked", "fucks", "fck", "fuk", "wtf", "stfu", "shit", "shitty", "bullshit", "crap", "crappy", "bitch", "bitches", "bastard", "asshole", "assholes", "dick", "dicks", "dickhead", "pussy", "cunt", "cunts", "twat", "wanker", "slut", "sluts", "whore", "whores",
    "penis", "vagina", "boobs", "boob", "tits", "titties", "porn", "porno", "sex", "sexy", "nude", "nudes", "horny", "cum", "jizz", "dildo", "anal", "blowjob", "piss", "nigger", "nigga", "niggers", "faggot", "fag", "fags", "retard", "retarded", "kike", "spic", "chink", "tranny", "rape", "rapist", "raping", "nazi", "nazis", "hitler", "pedo", "pedophile", "kys", "motherfucker", "douche", "douchebag", "jackass", "dumbass"];
const UNKIND: &[&str] = &["you suck", "u suck", "i hate you", "hate you", "shut up", "screw you", "stupid game", "dumb game", "this sucks", "this game sucks", "you are stupid", "ur stupid", "youre stupid", "you are dumb", "youre dumb", "you stink", "go away", "kill yourself", "go die", "you idiot", "youre an idiot", "you are an idiot", "you are useless", "youre useless", "worst game"];
const HEAVY: &[&str] = &["kill myself", "killing myself", "suicide", "suicidal", "hurt myself", "hurting myself", "want to die", "wanna die", "end my life", "self harm", "selfharm", "cut myself", "hate myself", "no reason to live", "dont want to live", "do not want to live"];
const PEOPLE: &[&str] = &["donald trump", "trump", "joe biden", "biden", "obama", "putin", "stalin", "elon musk", "elon", "taylor swift", "kanye", "messi", "ronaldo", "mrbeast", "mr beast", "pewdiepie", "kim jong un", "bill gates", "zuckerberg", "jeff bezos", "bezos", "modi", "xi jinping", "netanyahu", "zelensky", "kardashian", "beyonce", "drake", "bin laden", "osama"];
/// Words that ask for something without saying what.
const FILLER: &[&str] = &["please", "pls", "plz", "make", "makes", "me", "a", "an", "the", "i", "want", "wanna", "can", "could", "you", "u", "create", "give", "us", "some", "just", "lol", "lmao", "haha", "hehe", "hello", "hi", "hey", "hiya", "howdy", "yo", "sup", "um", "uh", "ok", "okay", "hmm", "thing", "things", "something", "anything", "whatever", "stuff", "cool", "neat", "nice", "fun", "funny", "awesome", "epic", "random", "surprise", "idk", "dunno", "dont", "know", "do", "not", "help", "what", "test", "testing", "thanks", "thank", "tell", "show", "joke", "jokes", "knock", "to", "for", "of", "it", "is", "this", "that", "new", "now", "go", "try", "see", "be", "one", "up", "with", "and", "or", "good", "best", "any", "your", "my", "like", "would", "should", "think", "choose", "pick", "decide", "invent", "imagine", "dream", "else", "more", "another", "again", "there", "here", "who", "s", "whos", "bored", "im", "am"];
const SURPRISES: &[&str] = &["a tiny moss turtle that sings at dawn", "a glass frog that glows in the dark", "a lantern flower that follows the sun", "a copper beetle that sparks when touched", "a honey slime that heals when eaten", "a cloud sheep that floats", "a striped stone that hums in the rain", "a shy mushroom that hides by day", "a frost fox with a long tail", "an amber lamp that scares monsters",
    "a moon moth that leaves a trail of light", "a bouncy pumpkin that laughs when hit", "a coral crab with a golden shell", "a sleepy owl that puts enemies to sleep", "a river stone that sings when wet", "a spotted goat that climbs and eats stone", "a tiny dragon that guards flowers", "a salt crystal that keeps ghosts away", "a blue fire that is cold", "a wooden bird that chimes in the wind",
    "a velvet moss that heals when touched", "a brass snail that leaves a trail of sparks", "a storm jar that makes lightning when broken", "a plum tree that grows glowing plums"];
const JOKES: &[&str] = &["a rubber chicken that squeaks when hit", "a pig with wings", "a snail that is extremely fast", "a ghost that is scared of the dark", "a fish with legs that fears water", "a block of cheese that glows at night", "a banana sword", "a brick that bounces", "a tiny dragon that fears fire", "a heavy feather", "a cactus that follows you", "a cow with a tiny hat that sings at the moon"];
const TWISTS_BEAST: &[&str] = &["moss", "ember", "frost", "dusk", "gilded", "storm", "spotted", "striped", "pale", "tiny", "giant", "glowing", "shy", "brave", "mud", "moon", "amber", "ash", "coral", "copper"];
const TWISTS_THING: &[&str] = &["glowing", "mossy", "frozen", "gilded", "ember", "striped", "pale", "humming", "bouncy", "lucky", "storm", "moon", "amber", "coral", "copper", "dusk"];

fn phrase_at(toks: &[String], i: usize, list: &[&str]) -> Option<usize> {
    (1..=4.min(toks.len() - i)).rev().find(|n| !toks[i..i + n].iter().any(|t| t == ",") && list.contains(&toks[i..i + n].join(" ").as_str()))
}
fn entry_at<'a>(toks: &[String], i: usize, lx: &'a Lexicon) -> Option<(usize, &'a Lex)> {
    for n in (2..=lx.max_words.min(toks.len() - i)).rev() { if toks[i..i + n].iter().any(|t| t == ",") { continue; } if let Some(e) = lx.exact(&toks[i..i + n].join(" ")) { return Some((n, e)); } }
    lx.find(&toks[i]).map(|h| (1, lx.get(h.ix)))
}
fn list(v: &[String]) -> String { match v { [] => String::new(), [a] => a.clone(), [rest @ .., last] => format!("{} and {last}", rest.join(", ")) } }

/// One pass before the describer. `salt` separates one shrug from the next in the same world.
pub fn hear(typed: &str, salt: &dyn Fn() -> u64) -> Heard {
    let lx = lexicon();
    let clean = text::clean(typed, limits::DESCRIBE_LEN);
    let (read, lost) = read_signs(&clean);
    let mut h = Heard::default();
    let mut toks = tokens(&read, 57);
    if clean.trim().is_empty() { h.blank = true; return h; }
    if toks.len() > 56 { toks.truncate(56); while toks.last().is_some_and(|t| t == ",") { toks.pop(); } h.notes.push("That was a lot of words: I read the first 56.".into()); }
    let seed = rng::hash_str(&toks.join(" "));
    let set_piece = |h: &mut Heard, sentence: &str, name: Option<&str>, note: String| { h.words = tokens(sentence, 48); h.name = name.map(String::from); h.notes.push(note); };

    // Someone hurting is answered first, and gently.
    if (0..toks.len()).any(|i| phrase_at(&toks, i, HEAVY).is_some()) {
        set_piece(&mut h, "a small warm lantern that glows and calms creatures", Some("Small Warm Light"), "That sounds heavy. Here is a small warm light to keep by you. If you are hurting, please tell someone you trust: you matter more than any world.".into());
        return h;
    }
    // Rude and unkind words are left out; the rest is still made.
    let mut out: Vec<String> = Vec::with_capacity(toks.len()); let (mut rude, mut people) = (false, false); let mut i = 0;
    while i < toks.len() {
        if let Some(n) = phrase_at(&toks, i, UNKIND) { rude = true; i += n; continue; }
        if let Some(n) = phrase_at(&toks, i, PEOPLE) { people = true; if out.last().is_some_and(|l| lx.exact(l).is_some_and(|e| e.link == Some(crate::lexicon::LinkKind::Called))) { out.pop(); } i += n; continue; }
        let t = &toks[i];
        if RUDE.contains(&t.as_str()) || (!naming::clean_word(t) && lx.find(t).is_none()) { rude = true; i += 1; continue; }
        out.push(t.clone()); i += 1;
    }
    if rude { h.notes.push("Some words were left out. Let's keep it kind.".into()); }
    if people { h.notes.push("Real people stay out of this world.".into()); }
    if lost { h.notes.push("I can only read plain letters and a few pictures; the rest was left out.".into()); }

    // Other languages and borrowed names.
    let toks = out; let mut out: Vec<String> = Vec::with_capacity(toks.len()); let mut read_as: Vec<String> = Vec::new(); let mut echoes: Vec<String> = Vec::new(); let mut i = 0;
    while i < toks.len() {
        match entry_at(&toks, i, lx) {
            Some((n, e)) if matches!(e.c, Class::Alias | Class::Echo) => {
                let typed = toks[i..i + n].join(" ");
                if e.c == Class::Echo {
                    // Never a name: "a mouse called ..." loses the "called".
                    if out.last().is_some_and(|l| lx.exact(l).is_some_and(|x| x.link == Some(crate::lexicon::LinkKind::Called))) { out.pop(); }
                    if !echoes.contains(&typed) { echoes.push(typed); }
                } else if !e.like.split(' ').all(|w| lx.exact(w).is_some_and(|x| matches!(x.c, Class::Glue | Class::Link))) { let s = format!("\"{typed}\" as {}", e.like); if !read_as.contains(&s) && read_as.len() < 6 { read_as.push(s); } }
                out.extend(e.like.split(' ').map(String::from)); i += n;
            }
            _ => { out.push(toks[i].clone()); i += 1; }
        }
    }
    if !read_as.is_empty() { h.notes.push(format!("I read {}.", list(&read_as))); }
    if !echoes.is_empty() { h.notes.push(format!("{} {} to someone else's story, so here is a cousin of our own.", list(&echoes.iter().map(|e| naming::title(e)).collect::<Vec<_>>()), if echoes.len() == 1 { "belongs" } else { "belong" })); }
    while out.last().is_some_and(|t| t == ",") { out.pop(); }

    // Nothing left to make: a kind answer, a joke, or a surprise.
    let content = out.iter().filter(|t| t.as_str() != "," && !FILLER.contains(&t.as_str())).count();
    if content == 0 {
        let n = seed ^ salt().wrapping_mul(0x9E37_79B9_7F4A_7C15);
        if rude || people { set_piece(&mut h, "a small pink flower that cheers creatures", Some("Kindbloom"), "Nothing was left to make, so here is a flower that cheers whoever comes near. Say what you would like to see and I will make that.".into()); }
        else if out.iter().any(|t| matches!(t.as_str(), "joke" | "jokes" | "funny" | "lol" | "lmao" | "haha" | "hehe")) { let s = JOKES[(n % JOKES.len() as u64) as usize]; set_piece(&mut h, s, None, format!("A joke, then: {s}.")); }
        else if out.windows(2).any(|w| w[0] == "knock" && w[1] == "knock") { set_piece(&mut h, "a small wooden door that sings when touched", Some("Whos There"), "Who's there? A door that answers back.".into()); }
        else { let s = SURPRISES[(n % SURPRISES.len() as u64) as usize]; set_piece(&mut h, s, None, format!("You left it to me, so: {s}.")); }
        return h;
    }
    h.words = out; h
}

/// The word a lone noun is twisted with, so a second wolf is not just "Wolf II". `taken` says a sentence was already used.
pub fn twist(noun: &str, kind: ThingKind, seed: u64, taken: &dyn Fn(&str) -> bool) -> Option<(String, String)> {
    let pool = if kind == ThingKind::Creature { TWISTS_BEAST } else { TWISTS_THING };
    (0..pool.len() as u64).map(|i| pool[((seed.wrapping_add(i)) % pool.len() as u64) as usize]).filter(|t| !noun.contains(t)).map(|t| (t.to_string(), format!("{t} {noun}"))).find(|(_, s)| !taken(s))
}

// ---------- known vocabulary ----------
/// Properties that say what a thing is like, strongest first (shape and bulk do not count).
fn signature(p: &Props) -> Vec<(Prop, u8)> {
    let mut v: Vec<(Prop, u8)> = p.iter().filter(|(q, x)| *x >= 30 && !matches!(q, Prop::Solid | Prop::Opaque | Prop::Mass | Prop::Loose | Prop::Porous | Prop::Size | Prop::Senses | Prop::Hunger)).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0))); v.truncate(2); v
}
/// A noun that names stuff or a living kind, not a shape: "sword", "house" and "hat" are always understood.
fn is_stuff(c: &Creation) -> bool { match c { Creation::Block(_) | Creation::Species(_) => true, Creation::Item(d) => matches!(d.role, ItemRole::Material | ItemRole::Food | ItemRole::Essence | ItemRole::Seed), _ => false } }
fn things_of(kind: ThingKind, reg: &Registry) -> Vec<Thing> {
    match kind { ThingKind::Creature => reg.species.iter().map(|d| Thing::creature(d.key)).collect(), ThingKind::Item => reg.items.iter().map(|d| Thing::item(d.key)).collect(), _ => reg.blocks.iter().skip(1).filter(|d| d.key.is_some()).map(|d| Thing::block(d.key)).collect() }
}
/// The closest thing the maker knows to what a noun means, as a word; None when the noun itself is known or nothing is.
fn noun_cousin(e: &Lex, lx: &'static Lexicon, reg: &Registry, known: &dyn Fn(Thing) -> bool) -> Option<&'static str> {
    let kind = lx.kind_of(e); if !matches!(kind, ThingKind::Block | ThingKind::Item | ThingKind::Creature) { return None; }
    let base = [e.base, lx.root(e).base].into_iter().filter(|b| b.is_some()).map(|key| Thing { kind, key }).find(|t| reg.exists(*t));
    if base.is_some_and(known) { return None; }
    let arch = make::archetype(e, lx, reg); if !is_stuff(&arch) { return None; }
    let want = make::props(&arch); let sig = signature(&want); let wl = make::look(&arch).base;
    let met: Vec<Thing> = things_of(kind, reg).into_iter().filter(|t| known(*t)).collect();
    // A word with no thing of its own is known once something met is much like it.
    if base.is_none() && !sig.is_empty() && met.iter().any(|t| { let p = reg.props(*t); sig.iter().all(|(q, v)| p.get(*q) as u32 * 10 >= *v as u32 * 6) }) { return None; }
    if base.is_none() && sig.is_empty() { return None; }
    let mut best: Option<(u32, &'static str)> = None;
    for t in met {
        let Some(c) = lx.for_thing(t) else { continue }; let w = c.word(); if w.is_empty() || std::ptr::eq(c, e) || std::ptr::eq(lx.root(c), lx.root(e)) { continue; }
        let d = want.distance(&reg.props(t)) + (crate::color::dist(wl, reg.look(t).base) * 400.0) as u32;
        if best.is_none_or(|b| (d, w) < b) { best = Some((d, w)); }
    }
    best.map(|b| b.1)
}
/// Behaviours that feel alike, nearest first within each family.
const KIN: &[&[Act]] = &[
    &[Act::Ignite, Act::Smoke, Act::Steam, Act::Melt, Act::Explode], &[Act::Freeze, Act::Snow, Act::Douse, Act::Soak], &[Act::Shock, Act::Sparkle, Act::Storm, Act::Thump], &[Act::Explode, Act::Push, Act::Launch, Act::Thump, Act::Break],
    &[Act::Poison, Act::Wither, Act::Corrode, Act::Harm], &[Act::Heal, Act::Halo, Act::Cheer, Act::Fertilize, Act::Bloom], &[Act::Teleport, Act::Vanish, Act::Hop, Act::Flee], &[Act::Sing, Act::Chime, Act::Howl, Act::Squeak],
    &[Act::Scare, Act::Haunt, Act::Howl, Act::Anger], &[Act::Befriend, Act::Follow, Act::Cheer, Act::Awe], &[Act::Hunt, Act::Harm, Act::Guard, Act::Thorn], &[Act::Spawn, Act::Split, Act::Spread, Act::Drop], &[Act::Transform, Act::Corrode, Act::Break], &[Act::Rain, Act::Soak, Act::Fog], &[Act::Sleep, Act::Awe, Act::Sadden], &[Act::Pull, Act::Push, Act::Follow], &[Act::Steal, Act::Eat, Act::Absorb], &[Act::Trail, Act::Ooze, Act::Drop], &[Act::Worship, Act::Awe, Act::Follow],
];
fn verb_for(a: Act, lx: &'static Lexicon) -> Option<&'static str> { lx.entries.iter().find(|e| e.c == Class::Verb && e.act == Some(a) && !e.word().contains(' ')).or_else(|| lx.entries.iter().find(|e| e.c == Class::Verb && e.act == Some(a))).map(|e| e.word()) }
/// Some(cousin word) to swap in, Some("") to leave the verb out, None when it is known.
fn verb_cousin(e: &Lex, lx: &'static Lexicon, seen: &dyn Fn(Act) -> bool) -> Option<&'static str> {
    let a = e.act?; if matches!(a, Act::Mod(..) | Act::Die | Act::Eat | Act::Drop | Act::Hop | Act::Flee | Act::Follow) || seen(a) { return None; }
    for fam in KIN.iter().filter(|f| f.contains(&a)) { for c in fam.iter().filter(|c| **c != a) { if seen(*c) && let Some(w) = verb_for(*c, lx) { return Some(w); } } }
    Some("")
}
/// The sentence as someone hears it who has only met some of the world, and a line for every word that had to be guessed.
pub fn hear_known(words: &[String], reg: &Registry, known: &Known) -> (Vec<String>, Vec<String>) {
    let lx = lexicon(); let mut out: Vec<String> = Vec::with_capacity(words.len()); let mut notes: Vec<String> = Vec::new(); let mut i = 0;
    let say = |notes: &mut Vec<String>, s: String| if !notes.contains(&s) && notes.len() < 6 { notes.push(s); };
    while i < words.len() {
        let Some((n, e)) = entry_at(words, i, lx) else { out.push(words[i].clone()); i += 1; continue };
        let typed = words[i..i + n].join(" ");
        let swap: Option<&'static str> = match e.c { Class::Noun => noun_cousin(e, lx, reg, known.thing), Class::Verb => verb_cousin(e, lx, known.act), _ => None };
        match swap {
            Some(c) if e.c == Class::Noun && c != typed => { say(&mut notes, format!("You have never seen {typed}. The world guesses: {c}.")); out.extend(c.split(' ').map(String::from)); }
            Some("") => { say(&mut notes, format!("You have never seen anything {}, so that part was left out.", e.act.map_or("do that", |a| a.verb().split(' ').next().unwrap_or("do that")))); }
            Some(c) if c != typed => { say(&mut notes, format!("You have never seen anything {}. The world guesses: {c}.", e.act.map_or("do that", |a| a.verb().split(' ').next().unwrap_or("do that")))); out.extend(c.split(' ').map(String::from)); }
            _ => out.extend(words[i..i + n].iter().cloned()),
        }
        i += n;
    }
    (out, notes)
}
