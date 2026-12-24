//! Turning state into sentences: naming things from a speaker's point of view, picking a line nobody has just heard,
//! filling its slots from what is true right now, and dressing it in the speaker's voice.
use crate::{data::*, model::*, MindState};
use ws_types::rng::hash_str;
use ws_types::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Num { I, You, We, Sing, Plur }
impl Num {
    fn be(self) -> &'static str { match self { Num::I => "am", Num::Sing => "is", _ => "are" } }
    fn s(self, verb: &str) -> String { if self == Num::Sing { if verb == "have" { "has".into() } else if verb.ends_with('s') || verb.ends_with("ch") || verb.ends_with("sh") { format!("{verb}es") } else { format!("{verb}s") } } else { verb.into() } }
    fn plural(self) -> bool { matches!(self, Num::Plur | Num::We) }
}

/// Everything a line may want filled in. Unset parts simply make lines that need them ineligible.
#[derive(Clone)]
pub struct Slots<'a> {
    pub claim: u16, pub subj: Term, pub obj: Term, pub who: Term, pub mem: Option<Memory>, pub belief: u16, pub src: Vid, pub thing: Term, pub n: u32, pub price: u32,
    /// Who is being spoken to: PLAYER, a villager, or NOBODY for the whole square.
    pub to: Vid,
    pub extra: &'a [(&'a str, String)],
}
impl Default for Slots<'_> { fn default() -> Self { Slots { claim: NO_CLAIM, subj: Term::NONE, obj: Term::NONE, who: Term::NONE, mem: None, belief: NO_CLAIM, src: NOBODY, thing: Term::NONE, n: 0, price: 0, to: PLAYER, extra: &[] } } }

pub struct Said { pub text: String, pub hash: u32, /** every line for the moment had been used today */ pub repeat: bool, pub tic: bool, /** opener and closer, so those rest too */ pub more: [u32; 2] }

pub fn cap(s: &str) -> String { let mut c = s.chars(); match c.next() { Some(f) => f.to_uppercase().collect::<String>() + c.as_str(), None => String::new() } }
fn gerund(name: &str) -> String {
    let (head, tail) = name.split_once(' ').map(|(a, b)| (a, Some(b))).unwrap_or((name, None));
    let b = head.as_bytes(); let vowel = |c: u8| b"aeiou".contains(&c);
    let g = if let Some(st) = head.strip_suffix("ie") { format!("{st}ying") }
        else if head.ends_with('e') && !head.ends_with("ee") { format!("{}ing", &head[..head.len() - 1]) }
        else if b.len() >= 3 && !vowel(b[b.len() - 1]) && !b"wxy".contains(&b[b.len() - 1]) && vowel(b[b.len() - 2]) && !vowel(b[b.len() - 3]) && b.len() <= 4 { format!("{head}{}ing", b[b.len() - 1] as char) }
        else { format!("{head}ing") };
    match tail { Some(t) => format!("{g} {t}"), None => g }
}
fn article(name: &str) -> &'static str { if name.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" } }
/// Numbers a villager would say aloud.
pub fn count_word(n: u32) -> String {
    const W: [&str; 13] = ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    match n { 0..=12 => W[n as usize].into(), 13..=19 => "a dozen and more".into(), 20..=39 => "a score and more".into(), 40..=99 => "dozens of".into(), _ => "more than anyone can count of".into() }
}
pub fn paces(m: f32) -> String {
    let p = (m / 0.75).round() as u32;
    match p { 0..=6 => "a few steps".into(), 7..=14 => "ten paces".into(), 15..=24 => "twenty paces".into(), 25..=39 => "thirty paces".into(), 40..=69 => "fifty paces".into(), 70..=129 => "a hundred paces".into(), 130..=260 => "two hundred paces".into(), 261..=600 => "a good quarter hour's walk".into(), _ => "half a morning's walk".into() }
}
/// North is -z, east is +x.
pub fn compass(from: BlockPos, to: BlockPos) -> &'static str {
    let (dx, dz) = ((to.x - from.x) as f32, (to.z - from.z) as f32);
    if dx.abs() < 3.0 && dz.abs() < 3.0 { return "right here"; }
    let a = dx.atan2(-dz).to_degrees(); let a = if a < 0.0 { a + 360.0 } else { a };
    ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"][(((a + 22.5) / 45.0) as usize) % 8]
}

impl MindState {
    pub(crate) fn first_name(&self, v: Vid) -> &str { self.people.get(v as usize).map(|p| p.first.as_str()).unwrap_or("someone") }
    pub(crate) fn vid_of_key(&self, k: Sym) -> Option<Vid> { self.people.iter().position(|p| p.key == k).map(|i| i as Vid) }
    pub(crate) fn term_vid(&self, t: Term) -> Vid { match t.kind { TermKind::Player => PLAYER, TermKind::Person => self.vid_of_key(t.key).unwrap_or(NOBODY), _ => NOBODY } }
    pub(crate) fn vid_term(&self, v: Vid) -> Term { if v == PLAYER { Term::YOU } else { self.people.get(v as usize).map(|p| Term::person(p.key)).unwrap_or(Term::NONE) } }

    /// The plain name of a thing, for lists and chips: "wolf", "the moon", "bread".
    pub fn term_name(&self, t: Term, plural: bool) -> String {
        match t.kind {
            TermKind::None => "nothing".into(), TermKind::Player => "the stranger".into(), TermKind::Village => self.village.clone(),
            TermKind::Person => self.vid_of_key(t.key).map(|v| self.first_name(v).to_string()).unwrap_or_else(|| cap(t.key.as_str())),
            _ => match self.cache.lex.info(t) {
                Some(i) => { let n = if plural { &i.plural } else { &i.name }; if i.the { format!("the {n}") } else { n.clone() } }
                None => t.key.as_str().replace('_', " "),
            },
        }
    }
    /// A thing as `speaker` would say it to `listener`, and how its verb agrees.
    pub(crate) fn np(&self, t: Term, object: bool, speaker: Vid, listener: Vid, one: bool) -> (String, Num) {
        let me = self.vid_term(speaker);
        match t.kind {
            TermKind::None => ("nothing".into(), Num::Sing),
            TermKind::Player => if listener == PLAYER { ("you".into(), Num::You) } else if speaker == PLAYER { (if object { "me" } else { "I" }.into(), Num::I) } else if !self.player.epithet.is_empty() { (self.player.epithet.clone(), Num::Sing) } else { ("the stranger".into(), Num::Sing) },
            TermKind::Person if t == me => (if object { "me" } else { "I" }.into(), Num::I),
            TermKind::Person if listener != PLAYER && listener != NOBODY && t == self.vid_term(listener) => ("you".into(), Num::You),
            TermKind::Person => (self.term_name(t, false), Num::Sing),
            TermKind::Village => if speaker != PLAYER && speaker != NOBODY { (if object { "us" } else { "we" }.into(), Num::We) } else { (self.village.clone(), Num::Sing) },
            TermKind::Act => (gerund(&self.term_name(t, false)), Num::Sing),
            TermKind::Creature => { if one { let n = self.term_name(t, false); (format!("{} {n}", article(&n)), Num::Sing) } else { (self.term_name(t, true), Num::Plur) } }
            TermKind::Block => {
                let i = self.cache.lex.info(t);
                if i.is_some_and(|i| i.the) { (self.term_name(t, false), Num::Sing) } else if i.is_some_and(|i| i.name == "water" || i.name == "stone" || i.name == "log") && !one { (self.term_name(t, i.is_some_and(|i| i.name == "log")), if i.is_some_and(|i| i.name == "log") { Num::Plur } else { Num::Sing }) } else { (self.term_name(t, true), Num::Plur) }
            }
            _ => {
                let i = self.cache.lex.info(t);
                let plural = i.is_some_and(|i| i.name == i.plural && i.name.ends_with('s'));
                (self.term_name(t, false), if plural { Num::Plur } else { Num::Sing })
            }
        }
    }

    /// A claim in the words of `speaker` talking to `listener`: "the moon is a god", "you stole my bread".
    pub fn claim_text(&self, c: &Claim, speaker: Vid, listener: Vid) -> String {
        let (s, n) = self.np(c.subj, false, speaker, listener, false);
        let personal = matches!(c.subj.kind, TermKind::Person | TermKind::Player);
        let o = |one: bool| self.np(c.obj, true, speaker, listener, one).0;
        let w = || self.np(c.what, true, speaker, listener, false).0;
        let be = n.be(); let pl = n.plural();
        let poss = |t: Term| -> String { let me = self.vid_term(speaker); if t == me { "my".into() } else if t.kind == TermKind::Village && speaker != PLAYER { "our".into() } else if (t.kind == TermKind::Player && listener == PLAYER) || (listener < PLAYER && t == self.vid_term(listener)) { "your".into() } else { format!("{}'s", self.np(t, true, speaker, listener, false).0) } };
        let of_whom = |plural: bool, word: &str, words: &str| -> String {
            if c.obj.is_none() { if plural { words.to_string() } else { format!("{} {word}", article(word)) } }
            else if matches!(c.obj.kind, TermKind::Village | TermKind::Player | TermKind::Person) { format!("{} {}", poss(c.obj), if plural { words } else { word }) }
            else { format!("the {} of {}", if plural { words } else { word }, o(false)) }
        };
        match (c.pred, c.neg) {
            (Pred::IsGod, false) => format!("{s} {be} {}", of_whom(pl, "god", "gods")),
            (Pred::IsGod, true) => format!("{s} {be} no {}", if pl { "gods" } else { "god" }),
            (Pred::IsSacred, false) => format!("{s} {be} sacred"), (Pred::IsSacred, true) => format!("{s} {be} nothing holy"),
            (Pred::IsCursed, false) => format!("{s} {be} cursed"), (Pred::IsCursed, true) => format!("{s} {be} not cursed"),
            (Pred::IsLucky, false) => format!("{s} {} luck", n.s("bring")), (Pred::IsLucky, true) => format!("{s} {} no luck at all", n.s("bring")),
            (Pred::IsFriend, false) => format!("{s} {be} {}", of_whom(pl, "friend", "friends")),
            (Pred::IsFriend, true) => format!("{s} {be} no {} of {}", if pl { "friends" } else { "friend" }, if c.obj.is_none() { "anyone's".to_string() } else if c.obj.kind == TermKind::Village { "ours".into() } else if c.obj == self.vid_term(speaker) { "mine".into() } else { poss(c.obj) }),
            (Pred::IsEnemy, false) => format!("{s} {be} {}", of_whom(pl, "enemy", "enemies")),
            (Pred::IsEnemy, true) => format!("{s} {be} no {}", if pl { "enemies" } else { "enemy" }),
            (Pred::IsDangerous, false) => format!("{s} {be} dangerous"), (Pred::IsDangerous, true) => format!("{s} {be} nothing to fear"),
            (Pred::IsSafe, false) => format!("{s} {be} harmless"), (Pred::IsSafe, true) => format!("{s} {be} not safe"),
            (Pred::IsFood, false) => format!("{s} {be} good to eat"), (Pred::IsFood, true) => format!("{s} {be} not for eating"),
            (Pred::IsPoison, false) => format!("{s} {be} poison"), (Pred::IsPoison, true) => format!("{s} {be} no poison"),
            (Pred::IsValuable, false) => format!("{s} {be} precious"), (Pred::IsValuable, true) => format!("{s} {be} worthless"),
            (Pred::IsForbidden, neg) => {
                if c.what.kind == TermKind::Act { let act = self.term_name(c.what, false); let obj = self.np(c.subj, true, speaker, listener, false).0; format!("{} may {act} {obj}", if neg { "anyone" } else { "nobody" }) }
                else { format!("{s} {be} {}", if neg { "allowed" } else { "forbidden" }) }
            }
            (Pred::IsWise, false) => format!("{s} {be} wise"), (Pred::IsWise, true) => format!("{s} {be} {}", if pl { "fools" } else { "a fool" }),
            (Pred::Causes, neg) => {
                let verb = if personal { "made" } else { "bring" };
                if neg { if personal { format!("{s} never made {}", o(false)) } else { format!("{s} {} not bring {}", n.s("do"), o(false)) } }
                else if personal { format!("{s} {verb} {}", o(false)) } else { format!("{s} {} {}", n.s(verb), o(false)) }
            }
            (Pred::Stole, neg) => {
                let what = if c.all { "everything".to_string() } else if c.what.is_some() { w() } else { String::new() };
                let verb = if neg { "never stole" } else { "stole" };
                match (c.obj.is_some(), what.is_empty()) {
                    (true, true) => format!("{s} {verb} from {}", o(false)), (true, false) => if c.all { format!("{s} {verb} everything from {}", o(false)) } else { format!("{s} {verb} {} {}", poss(c.obj), what) },
                    (false, false) => format!("{s} {verb} {what}"), (false, true) => if neg { format!("{s} {be} no {}", if pl { "thieves" } else { "thief" }) } else { format!("{s} {be} {}", if pl { "thieves" } else { "a thief" }) },
                }
            }
            (Pred::Killed, neg) => { if c.obj.is_some() { format!("{s} {} {}", if neg { "never killed" } else { "killed" }, o(personal)) } else if neg { format!("{s} never killed anyone") } else { format!("{s} {be} {}", if pl { "killers" } else { "a killer" }) } }
            (Pred::Lied, neg) => {
                if neg { format!("{s} {be} no {}", if pl { "liars" } else { "liar" }) } else if c.obj.is_some() { format!("{s} lied to {}", o(false)) } else if c.what.is_some() { format!("{s} lied about {}", w()) } else { format!("{s} {be} {}", if pl { "liars" } else { "a liar" }) }
            }
            (Pred::Helped, neg) => { if c.obj.is_some() { format!("{s} {} {}", if neg { "never helped" } else { "helped" }, o(false)) } else if neg { format!("{s} never helped a soul") } else { format!("{s} did right by this village") } }
            (Pred::Owns, neg) => format!("{s} {} {}", if neg { format!("{} not have", n.s("do")) } else { n.s("have") }, if c.obj.is_some() { o(true) } else { "something hidden".into() }),
            (Pred::Loves, neg) => format!("{s} {} {}", n.s(if neg { "hate" } else { "love" }), if c.obj.is_some() { o(false) } else { "nobody".into() }),
        }
    }

    /// What the player did, as a verb phrase without its subject: "felled nine trees", "hit Hesk".
    pub(crate) fn deed_text(&self, m: &Memory, speaker: Vid) -> Option<String> {
        if m.who != Term::YOU { return None; }
        let me = self.vid_term(speaker);
        let whom = |t: Term| if t == me || t.is_none() { "me".to_string() } else { self.np(t, true, speaker, PLAYER, true).0 };
        Some(match m.kind {
            MemKind::Harmed => format!("hit {}", whom(m.what)), MemKind::Robbed => format!("stole from {}", whom(m.what)), MemKind::Insulted => format!("insulted {}", whom(m.what)), MemKind::Threatened => format!("threatened {}", whom(m.what)),
            MemKind::SawKill => { let n = self.player.kills.iter().find(|k| k.0 == m.what.key).map(|k| k.1 as u32).unwrap_or(1); if n <= 1 { format!("killed {}", self.np(m.what, true, speaker, PLAYER, true).0) } else { format!("killed {} {}", count_word(n), self.term_name(m.what, true)) } }
            MemKind::SawDestroy => {
                if m.n > 0 && m.what.kind == TermKind::Concept { format!("felled {} {}", count_word(self.player.felled.max(1)), if self.player.felled > 1 { "trees" } else { "tree" }) }
                else if m.mine && m.what.is_some() { format!("broke my {}", self.term_name(m.what, false)) }
                else if self.player.dug > 12 { format!("dug up {} blocks of the valley", count_word(self.player.dug)) } else { format!("broke {}", self.np(m.what, true, speaker, PLAYER, true).0) }
            }
            MemKind::SawBuild => { let t = Term::new(TermKind::Block, self.player.top_placed); if self.player.placed > 3 && self.player.top_placed.is_some() { format!("stacked up {} blocks of {}", count_word(self.player.placed), self.cache.lex.info(t).map(|i| i.name.clone()).unwrap_or_else(|| "something".into())) } else { "started building things".into() } }
            MemKind::Gifted => format!("gave {} {}", whom(if m.n == 0 { Term::NONE } else { self.vid_term((m.n - 1).min(255) as Vid) }), self.np(m.what, true, speaker, PLAYER, false).0),
            MemKind::Helped => "brought what was asked, when it was asked".into(),
            MemKind::Told if (m.claim as usize) < self.claims.len() => format!("said that {}", self.claim_text(&self.claims[m.claim as usize].claim, speaker, PLAYER)),
            MemKind::Lied if (m.claim as usize) < self.claims.len() => format!("lied to us that {}", self.claim_text(&self.claims[m.claim as usize].claim, speaker, PLAYER)),
            MemKind::Lied => "lied to us".into(),
            MemKind::SawMiracle => if m.n == 1 { "died and came walking back".into() } else if self.player.last_made.is_empty() { "did something no one can explain".into() } else { format!("made {} out of nothing", self.player.last_made) },
            MemKind::Praised => "had a kind word for everyone".into(), MemKind::Traded => "traded fair at the stall".into(),
            MemKind::Promise => format!("made a promise about {}", self.np(m.what, true, speaker, PLAYER, false).0), MemKind::Broke => format!("broke a promise about {}", self.np(m.what, true, speaker, PLAYER, false).0),
            MemKind::Feast => "rang the bell".into(),
            MemKind::SawPlant => { let n = self.player.planted.max(1); if n <= 1 { format!("planted {}", self.np(m.what, true, speaker, PLAYER, false).0) } else { format!("planted {} {}", count_word(n), self.term_name(m.what, false)) } }
            MemKind::SawWear => "came down to the square dressed for a war nobody has told us about".into(),
            _ => return None,
        })
    }

    /// A memory as a clause in the rememberer's words: "you hit me", "a wolf took three of my flock".
    pub(crate) fn mem_text(&self, v: Vid, m: &Memory, listener: Vid) -> Option<String> {
        let p = &self.people[v as usize];
        if m.text > 0 && let Some(per) = data().personas.get(p.persona as usize) && let Some(md) = per.memories.get(m.text as usize - 1) { return Some(md.text.clone()); }
        if m.kind == MemKind::Robbed && m.who != Term::YOU && let Some(loss) = self.loss_text(v) { return Some(loss); }
        if m.who == Term::YOU { return self.deed_text(m, v).map(|d| if listener == PLAYER { format!("you {d}") } else { format!("{} {d}", self.np(Term::YOU, false, v, listener, false).0) }); }
        let (who, _) = self.np(m.who, false, v, listener, false);
        Some(match m.kind {
            MemKind::Harmed => format!("{who} went for me"), MemKind::Robbed => format!("{who} took what was mine"), MemKind::Insulted => format!("{who} made a fool of me"),
            MemKind::Told | MemKind::Lied if (m.claim as usize) < self.claims.len() => format!("{who} told me {}", self.claim_text(&self.claims[m.claim as usize].claim, v, listener)),
            MemKind::Helped => format!("{who} stood by me"), MemKind::Gifted => format!("{who} gave me {}", self.np(m.what, true, v, listener, false).0), MemKind::Death => format!("{who} is gone"),
            MemKind::SawTheft => format!("I saw {who} taking from {}", self.np(m.what, true, v, listener, false).0),
            MemKind::SawKill => format!("{who} killed {}", self.np(m.what, true, v, listener, true).0),
            _ => return None,
        })
    }
    /// What this person says they are missing because of someone's secret.
    pub(crate) fn loss_text(&self, v: Vid) -> Option<String> {
        let key = self.people[v as usize].key;
        self.people.iter().find_map(|t| { let s = self.secret_of(t)?; if s.1 == key && t.secret_state & S_NOTICED != 0 && !s.0.loss.is_empty() { Some(s.0.loss.clone()) } else { None } })
    }
    pub(crate) fn need_text(i: usize) -> &'static str {
        ["I had something in my belly", "I could sleep one night through", "the wood kept to itself", "somebody stopped to talk now and then", "there was honest work to put my hands to", "something new happened for once"][i.min(5)]
    }
    /// How this villager addresses the player.
    pub(crate) fn address(&self, v: Vid, salt: u64) -> String {
        let p = &self.people[v as usize]; let aff = p.affinity(PLAYER);
        if p.grudge(PLAYER) { return "you".into(); }
        // Spoken to your face, "the Talker" is just "Talker".
        if !self.player.epithet.is_empty() && (!salt.is_multiple_of(3) || aff >= 40) { return cap(self.player.epithet.strip_prefix("the ").unwrap_or(&self.player.epithet)); }
        if aff >= 40 { "friend".into() } else { "stranger".into() }
    }
    /// The player deed this villager knows best.
    pub(crate) fn known_deed(&self, v: Vid) -> Option<Memory> {
        self.people[v as usize].mem.iter().filter(|m| m.who == Term::YOU && self.deed_text(m, v).is_some() && m.kind != MemKind::Told).max_by_key(|m| (m.weight, m.tick)).copied()
    }
    /// The god (or holy thing) this villager would swear by.
    pub(crate) fn god_of(&self, v: Vid) -> Option<Term> {
        let p = &self.people[v as usize];
        p.beliefs.iter().filter(|b| b.conviction()).filter_map(|b| self.claims.get(b.claim as usize)).filter(|c| c.claim.pred == Pred::IsGod && !c.claim.neg && !c.old).map(|c| c.claim.subj).next()
    }

    fn slot(&self, v: Vid, s: &Slots, name: &str, salt: u64) -> Option<String> {
        if let Some((_, val)) = s.extra.iter().find(|e| e.0 == name) { return if val.is_empty() { None } else { Some(val.clone()) }; }
        let p = &self.people[v as usize];
        let term = |t: Term, obj: bool| if t.is_none() { None } else { Some(self.np(t, obj, v, s.to, false).0) };
        match name {
            "you" => Some(self.address(v, salt)),
            "epithet" => if self.player.epithet.is_empty() { None } else { Some(self.player.epithet.clone()) },
            "claim" => self.claims.get(s.claim as usize).map(|c| self.claim_text(&c.claim, v, s.to)),
            "belief" => self.claims.get(s.belief as usize).map(|c| self.claim_text(&c.claim, v, s.to)),
            "subj" => term(s.subj, false), "obj" => term(s.obj, true), "thing" | "what" => term(s.thing, true),
            "it" => if s.subj.is_none() { None } else { Some(if self.np(s.subj, true, v, s.to, false).1.plural() { "them" } else { "it" }.into()) },
            "who" => term(s.who, true),
            "mem" => s.mem.as_ref().and_then(|m| self.mem_text(v, m, s.to)),
            "src" => if s.src == PLAYER { Some("you".into()) } else if s.src == NOBODY || s.src == v { None } else { Some(self.first_name(s.src).to_string()) },
            "kin" => p.rel.iter().filter(|r| r.other < PLAYER && r.affinity >= 30).max_by_key(|r| (r.affinity, std::cmp::Reverse(r.other))).map(|r| self.first_name(r.other).to_string()),
            "tie" => { let o = self.term_vid(s.who); p.rel(o).filter(|r| r.tie.is_some()).map(|r| match r.tie.as_str() { "friend" => "a friend of mine".to_string(), "rival" => "no friend of mine".to_string(), t => format!("my {t}") }) }
            "job" => { let o = self.term_vid(s.who); let j = if o < PLAYER { self.people[o as usize].job } else { p.job }; Some(data().jobs[data().job(j) as usize].name.to_lowercase()) }
            "name" => Some(p.name.clone()), "first" => Some(p.first.clone()), "bio" => if p.bio.is_empty() { None } else { Some(p.bio.clone()) },
            "village" => Some(self.village.clone()),
            "need" => { let i = (0..5).min_by_key(|i| p.needs[*i])?; if p.need(i) < 60 { Some(Self::need_text(i).into()) } else { None } }
            // Nobody recites the village's line about themselves.
            "lore" => self.cache.lex.info(s.subj).and_then(|i| i.def).map(|d| data().terms[d as usize].lore.clone()).filter(|l| !l.is_empty() && !l.contains(p.first.as_str())),
            "deed" => { let m = s.mem.filter(|m| m.who == Term::YOU).or_else(|| self.known_deed(v))?; self.deed_text(&m, v) }
            "loss" => self.loss_text(v),
            "god" => self.god_of(v).map(|g| cap(&self.np(g, true, v, s.to, false).0)),
            "n" => if s.n == 0 { None } else { Some(count_word(s.n)) },
            "price" => if s.price == 0 { None } else { Some(s.price.to_string()) },
            "count" => if s.n == 0 { None } else { Some(count_word(s.n)) },
            "act" => if s.thing.kind == TermKind::Act { Some(self.term_name(s.thing, false)) } else { None },
            _ => None,
        }
    }

    fn fill(&self, v: Vid, s: &Slots, template: &str, salt: u64) -> Option<String> {
        let mut out = String::with_capacity(template.len() + 32); let mut rest = template;
        while let Some(a) = rest.find('{') {
            out.push_str(&rest[..a]);
            let b = rest[a..].find('}')? + a;
            let name = &rest[a + 1..b];
            let upper = name.starts_with(|c: char| c.is_ascii_uppercase());
            let val = self.slot(v, s, &name.to_ascii_lowercase(), salt)?;
            if upper { out.push_str(&cap(&val)); } else { out.push_str(&val); }
            rest = &rest[b + 1..];
        }
        out.push_str(rest);
        Some(out)
    }

    /// Pick and fill a line for an act. `dress` adds the voice's opener, closer and the speaker's tic.
    /// Nobody says the same line twice in a day: lines they used are passed over, and when every line for the moment has
    /// been used the one said longest ago comes back (`Said::repeat`; barks then stay silent instead).
    pub(crate) fn say(&self, v: Vid, act: &str, why: &str, s: &Slots, tick: u64, salt: u64, dress: bool) -> Option<Said> {
        let d = data(); let p = self.people.get(v as usize)?;
        let (act_s, why_s) = (Sym::try_new(act)?, Sym::try_new(why)?);
        let persona = d.personas.get(p.persona as usize);
        let mut rng = Rng::new(self.seed, tick, p.id.0 as u64, hash_str(act) ^ salt);
        let hash = |t: &str| (hash_str(t) & 0xFFFF_FFFF) as u32;
        let voice = &d.voices[d.voice(p.voice) as usize];
        let day = self.hticks.max(1) * 24; let now = self.now;
        let said_at = |h: u32| p.said.iter().find(|x| x.0 == h && now.saturating_sub(x.1) < day).map(|x| x.1);
        let in_the_air = |h: u32| self.recent.iter().any(|x| x.0 == h && now.saturating_sub(x.1) < 1200);
        // Their own lines weigh most, then their voice's, then anyone's. Word swaps of the voice only touch shared lines:
        // a line written for one person is already in their voice.
        let mut pick = |why_s: Sym, allow_repeat: bool| -> Option<(String, u32, bool, bool, bool)> {
            let mut cand: ArrayVec<(&str, u32), 32> = ArrayVec::new();
            if let Some(per) = persona { for l in &per.lines { if l.a == act_s && l.w == why_s { let _ = cand.try_push((&l.t, 8)); } } }
            for &i in d.lines_for(act_s, why_s) { let l = &d.lines[i as usize]; if l.v.is_none() { let _ = cand.try_push((&l.t, 1)); } else if l.v == p.voice { let _ = cand.try_push((&l.t, 2)); } }
            let mut ok: ArrayVec<(String, u32, u32, bool, u32), 32> = ArrayVec::new();
            for (t, w) in cand {
                let h = hash(t); let used = said_at(h);
                if !allow_repeat && (used.is_some() || (w != 8 && in_the_air(h))) { continue; }
                let own = w == 8;
                let swapped; let tt: &str = if w == 1 { swapped = swap_words(t, &voice.swaps); &swapped } else { t };
                let lower_ok = !t.starts_with(['{', '*', '\'', '…']) && !t.starts_with("I ") && !t.starts_with("I'");
                if let Some(f) = self.fill(v, s, tt, salt ^ tick) { ok.push((f, h, w, own || !lower_ok, used.unwrap_or(0))); }
            }
            if allow_repeat {
                // Everything has been said today: the stalest line is the least tiresome.
                let i = (0..ok.len()).min_by_key(|i| (ok[*i].4, *i))?;
                let (f, h, w, keep_case, used) = ok.swap_remove(i); return Some((f, h, w == 8, keep_case, used != 0));
            }
            // Four times in five, someone with a line of their own for the moment uses it.
            if ok.iter().any(|o| o.2 == 8) && ok.iter().any(|o| o.2 != 8) && rng.below(5) != 0 { ok.retain(|o| o.2 == 8); }
            let ws: ArrayVec<u32, 32> = ok.iter().map(|o| o.2).collect();
            let i = rng.weighted(&ws)?;
            let (f, h, w, keep_case, _) = ok.swap_remove(i); Some((f, h, w == 8, keep_case, false))
        };
        let (mut text, hash0, own, keep_case, repeat) = pick(why_s, false).or_else(|| if why.is_empty() { None } else { pick(Sym::NONE, false) }).or_else(|| pick(why_s, true)).or_else(|| pick(Sym::NONE, true))?;
        let mut rng = Rng::new(self.seed, tick, p.id.0 as u64, salt ^ 0x51);
        let tic = persona.map(|x| &x.tic).filter(|t| !t.text.is_empty());
        let mut led = false; let mut ticced = false; let mut more = [0u32; 2];
        let calm = !matches!(act, "threatened" | "scold" | "deny" | "confess" | "cb") && !matches!(why, "afraid" | "beast" | "caught" | "caught_out" | "doors" | "hit_me" | "lied" | "proved" | "statue" | "sick");
        // A tic is a habit, not a hiccup: never on two lines running, and each person has a few ways of doing it.
        if let Some(t) = tic && calm && (dress || why == "work") && p.tic_gap >= 2 && rng.below(100) < t.pct as u32 && !text.contains('*') {
            let n = 1 + t.alts.len() as u32; let k = rng.below(n) as usize;
            let word: &str = if k == 0 { &t.text } else { &t.alts[k - 1] };
            ticced = true;
            match t.at {
                TicAt::Start => { text = format!("{word} {text}"); led = true; }
                TicAt::End => { if let Some(st) = text.strip_suffix('.') { text = format!("{st}, {word}."); } else { text = format!("{text} {}.", cap(word)); } }
                TicAt::Action => { if rng.below(2) == 0 { text = format!("{word} {text}"); led = true; } else { text = format!("{text} {word}"); } }
                TicAt::Trail => { if let Some(st) = text.strip_suffix('.') { text = format!("{st}{word}"); } else { ticced = false; } }
            }
        }
        if dress && calm && !own && text.len() < 150 {
            let r = rng.below(100);
            if r < 28 && !led && !voice.openers.is_empty() {
                let o = &voice.openers[rng.below(voice.openers.len() as u32) as usize];
                let oh = hash(o) ^ 0x6f70;
                if !text.starts_with(o.trim_end_matches([',', '.', ':', '…'])) && said_at(oh).is_none() {
                    // "Oh, you're the one..." not "Oh, You're the one...". Names keep their capital.
                    let first = text.split([' ', ',', '.', '!', '?', '\'']).next().unwrap_or("");
                    let name = first == self.village || self.people.iter().any(|x| x.first == first) || d.terms.iter().any(|t| t.name.starts_with(first) && first.len() > 2 && first.starts_with(|c: char| c.is_uppercase()) && t.name.starts_with(|c: char| c.is_uppercase()));
                    if o.ends_with(',') && !keep_case && !name { let mut c = text.chars(); if let Some(f) = c.next() { text = f.to_lowercase().collect::<String>() + c.as_str(); } }
                    text = format!("{o} {text}"); more[0] = oh;
                }
            }
            else if (28..50).contains(&r) && !voice.closers.is_empty() && !text.ends_with('…') {
                let c = &voice.closers[rng.below(voice.closers.len() as u32) as usize];
                let ch = hash(c) ^ 0x636c;
                if said_at(ch).is_none() { text = format!("{text} {c}"); more[1] = ch; }
            }
        }
        Some(Said { text: tidy(&text), hash: hash0, repeat, tic: ticced, more })
    }

    /// Note that a line was said, so neither they nor anyone near repeats it soon.
    pub(crate) fn remember_line(&mut self, v: Vid, said: &Said) {
        let now = self.now;
        if self.recent.is_full() { let i = (0..self.recent.len()).min_by_key(|i| self.recent[*i].1).unwrap_or(0); self.recent.swap_remove(i); }
        self.recent.push((said.hash, now));
        let Some(p) = self.people.get_mut(v as usize) else { return; };
        for h in [said.hash, said.more[0], said.more[1]] {
            if h == 0 { continue; }
            if let Some(x) = p.said.iter_mut().find(|x| x.0 == h) { x.1 = now; continue; }
            if p.said.is_full() { let i = (0..p.said.len()).min_by_key(|i| p.said[*i].1).unwrap_or(0); p.said.swap_remove(i); }
            p.said.push((h, now));
        }
        p.tic_gap = if said.tic { 0 } else { p.tic_gap.saturating_add(1) };
    }
}

/// Whole-word swaps of the voice on a line template (slots are filled afterwards, so names and claims are never touched).
fn swap_words(text: &str, swaps: &[(String, String)]) -> String {
    let mut out = text.to_string();
    for (from, to) in swaps {
        let lower = out.to_lowercase(); let mut at = 0; let mut res = String::with_capacity(out.len() + 8); let mut changed = false; let b = lower.as_bytes();
        while let Some(i) = lower[at..].find(from.as_str()) {
            let a = at + i; let e = a + from.len();
            let edge = |c: u8| !(c.is_ascii_alphanumeric() || c == b'\'' || c >= 0x80);
            if (a == 0 || edge(b[a - 1])) && (e == b.len() || edge(b[e])) && lower.is_char_boundary(a) && out.len() == lower.len() {
                res.push_str(&out[at..a]);
                if out[a..].starts_with(|c: char| c.is_uppercase()) { res.push_str(&cap(to)); } else { res.push_str(to); }
                changed = true;
            } else { res.push_str(&out[at..e.min(out.len())]); }
            at = e;
        }
        if changed {
            res.push_str(&out[at..]); out = res;
            // Keep "a"/"an" right after a swap changed the next word's first sound.
            let vowel = to.starts_with(['a', 'e', 'i', 'o', 'u']);
            let (wrong, right) = if vowel { (format!(" a {to}"), format!(" an {to}")) } else { (format!(" an {to}"), format!(" a {to}")) };
            out = out.replace(&wrong, &right).replace(&cap(wrong.trim_start()), &cap(right.trim_start()));
        }
    }
    out
}

/// Capitalise sentence starts, tidy spaces, keep it bubble sized. Text between asterisks is a gesture and stays as written.
pub(crate) fn tidy(s: &str) -> String {
    let mut out = String::with_capacity(s.len()); let mut start = true; let mut prev = ' '; let mut gesture = false;
    for c in s.chars() {
        if c == ' ' && prev == ' ' { continue; }
        if c == '*' { gesture = !gesture; out.push(c); if !gesture { start = true; } prev = c; continue; }
        if gesture { out.push(c); prev = c; continue; }
        if start && c.is_alphabetic() { for u in c.to_uppercase() { out.push(u); } start = false; }
        else { out.push(c); if c.is_alphanumeric() || c == '\'' || c == ',' || (c == '…' && prev != ' ' && !matches!(prev, '.' | '!' | '?')) { start = false; } }
        if matches!(c, '.' | '!' | '?' | ':') { start = true; }
        prev = c;
    }
    let out = out.trim().to_string();
    if out.chars().count() > limits::SAY_LEN { out.chars().take(limits::SAY_LEN - 1).collect::<String>() + "…" } else { out }
}
