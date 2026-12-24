//! Words to meaning with no AI: the lexicon and the sentence parser. Pure functions of (text, lexicon, listener).
use crate::{data::*, model::*};
use rustc_hash::FxHashMap;
use ws_types::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pron { I, You, We, They }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Role {
    Term(Term), /** "X is a <word>"; true = the word means the opposite */ Pred(Pred, bool), Verb(Pred, bool), Order(Pred),
    Cop, Neg, Det, Aux, Prep, Stop, Quant, Forbid, Urge, Cause, CausedBy, Kin(Sym), Job(Sym), Pron(Pron), Poss(Pron), PossMark,
}
type Roles = ArrayVec<Role, 5>;

#[derive(Clone, Debug, Default)]
pub struct TermInfo { pub name: String, pub plural: String, pub the: bool, pub props: Props, pub tags: ArrayVec<Sym, 6>, pub seen: Seen, pub def: Option<u16> }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cmd { Follow, Stop, Come, GoTo(Term), Give(Term), Misc }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Intent {
    Greet, Farewell, Apologize, Thank, Praise, Insult, Threat, Command(Cmd), TradeOpen(Term), AskAbout(Term), AskWhere(Term), AskFeeling, AskRumor, AskJob, AskBelief(Term),
    AskName, AskMe, AskNeed, AskTime, AskWeather, AskWho, AskLike, Promise(PromiseKind, Term), Yes, No, Claim(Claim), Unknown,
}
#[derive(Clone, Debug)]
pub struct Parsed {
    pub intent: Intent,
    /// Last thing named, for "it" next time.
    pub mention: Term,
    /// A word we did not know, to say back.
    pub word: Option<String>,
    pub two: (Term, Term),
    pub question: bool, pub greeted: bool,
    /// The claim is about something the player just made up: (key, name as said).
    pub coined: Option<(Sym, String)>,
}

/// Who is listening, so "you", "your wife" and "the baker" mean someone.
#[derive(Clone, Default)]
pub struct Ctx { pub listener: Sym, pub last_ref: Term, /** (tie word, person) */ pub ties: ArrayVec<(Sym, Sym), 16> }

#[derive(Clone, Default)]
pub struct Lexicon {
    map: FxHashMap<Box<str>, Roles>,
    fuzzy: FxHashMap<Box<str>, ArrayVec<u32, 4>>, fuzzy_words: Vec<Box<str>>,
    info: FxHashMap<Term, TermInfo>,
    keys: FxHashMap<Sym, Term>,
    kin_cat: FxHashMap<Sym, Sym>,
    jobs: Vec<(Sym, Sym)>,
    pub stamp: (usize, usize, usize, usize, usize),
}

/// What the lexicon needs to know about a person.
pub struct PersonWords<'a> { pub key: Sym, pub name: &'a str, pub first: &'a str, pub job: Sym }

impl Lexicon {
    pub fn build(reg: &Registry, people: &[PersonWords], coined: &[Coined]) -> Lexicon {
        let d = data(); let mut lx = Lexicon::default();
        // Fixed words.
        for (list, role) in [("cop", Role::Cop), ("neg", Role::Neg), ("det", Role::Det), ("aux", Role::Aux), ("prep", Role::Prep), ("stop", Role::Stop), ("quant", Role::Quant), ("forbid", Role::Forbid), ("urge", Role::Urge), ("cause", Role::Cause), ("caused_by", Role::CausedBy)] {
            for w in d.list(list) { lx.add(w, role); }
        }
        for (w, r) in [("i", Role::Pron(Pron::I)), ("me", Role::Pron(Pron::I)), ("myself", Role::Pron(Pron::I)), ("my", Role::Poss(Pron::I)), ("mine", Role::Poss(Pron::I)), ("you", Role::Pron(Pron::You)), ("yourself", Role::Pron(Pron::You)), ("your", Role::Poss(Pron::You)), ("yours", Role::Poss(Pron::You)),
            ("we", Role::Pron(Pron::We)), ("us", Role::Pron(Pron::We)), ("our", Role::Poss(Pron::We)), ("ours", Role::Poss(Pron::We)), ("he", Role::Pron(Pron::They)), ("she", Role::Pron(Pron::They)), ("they", Role::Pron(Pron::They)), ("it", Role::Pron(Pron::They)), ("him", Role::Pron(Pron::They)),
            ("them", Role::Pron(Pron::They)), ("her", Role::Poss(Pron::They)), ("his", Role::Poss(Pron::They)), ("their", Role::Poss(Pron::They)), ("its", Role::Poss(Pron::They))] { lx.add(w, r); }
        // The possessive mark is a token of its own after normalising ("dov's" -> "dov 's").
        lx.map.entry("'s".into()).or_default().push(Role::PossMark);
        for w in d.list("kin") { if let Some((word, cat)) = w.split_once(':') { let c = Sym::new(cat); lx.add(word, Role::Kin(c)); lx.kin_cat.insert(Sym::slug(word), c); } }
        for (i, p) in d.preds.iter().enumerate() {
            let pr = Pred::ALL[i];
            for w in &p.words { lx.add(w, Role::Pred(pr, false)); } for w in &p.anti { lx.add(w, Role::Pred(pr, true)); }
            for w in &p.verbs { lx.add(w, Role::Verb(pr, false)); } for w in &p.anti_verbs { lx.add(w, Role::Verb(pr, true)); }
            for w in &p.orders { lx.add(w, Role::Order(pr)); }
        }
        for j in &d.jobs { for w in &j.words { lx.add(w, Role::Job(j.key)); } }
        // Things with words of their own.
        for (i, t) in d.terms.iter().enumerate() {
            let term = match t.kind { TermKind::Player => Term::YOU, TermKind::Village => Term::VILLAGE, k => Term::new(k, t.key) };
            // "the moon" is found as "moon" (articles are skipped while reading), so a longer name such as
            // "the founder's oak" is never cut short by "the founder".
            let keep_the = t.key.as_str().starts_with("the_");
            for w in &t.words { lx.add(if keep_the { w } else { w.strip_prefix("the ").unwrap_or(w) }, Role::Term(term)); }
            lx.keys.insert(t.key, term);
            let plural = if t.plural.is_empty() { plural_of(&t.name) } else { t.plural.clone() };
            lx.info.insert(term, TermInfo { name: t.name.clone(), plural, the: t.the, props: t.props, tags: t.tags.iter().copied().take(6).collect(), seen: t.seen, def: Some(i as u16) });
        }
        // Everything in the registry answers to its own name.
        let reg_thing = |lx: &mut Lexicon, kind: TermKind, key: Sym, name: &str, plural: &str, tags: &[Sym], props: Props| {
            if key.is_none() || name.is_empty() { return; }
            let term = Term::new(kind, key); let lname = norm_word(name);
            // A word the authored terms already use keeps its authored meaning ("stone", "wood").
            if !lx.has_term(&lname) { lx.add(&lname, Role::Term(term)); }
            if !plural.is_empty() { let lp = norm_word(plural); if !lx.has_term(&lp) { lx.add(&lp, Role::Term(term)); } }
            lx.keys.entry(key).or_insert(term);
            lx.info.entry(term).or_insert_with(|| TermInfo { name: lname.clone(), plural: if plural.is_empty() { plural_of(&lname) } else { norm_word(plural) }, the: false, props, tags: tags.iter().copied().take(6).collect(), seen: Seen::Near, def: None });
        };
        for s in &reg.species { reg_thing(&mut lx, TermKind::Creature, s.key, &s.name, &s.plural, &s.tags, s.props); }
        for b in reg.blocks.iter().skip(1) { reg_thing(&mut lx, TermKind::Block, b.key, &b.name, "", &b.tags, b.props); }
        for it in &reg.items { reg_thing(&mut lx, TermKind::Item, it.key, &it.name, "", &it.tags, it.props); }
        // People.
        for p in people {
            let term = Term::person(p.key);
            lx.keys.insert(p.key, term);
            lx.add(&norm_word(p.first), Role::Term(term)); lx.add(&norm_word(p.name), Role::Term(term));
            if let Some(pi) = d.persona(p.key) { for n in &d.personas[pi as usize].nick { lx.add(n, Role::Term(term)); } }
            lx.info.insert(term, TermInfo { name: p.first.to_string(), plural: p.first.to_string(), ..Default::default() });
            lx.jobs.push((p.job, p.key));
        }
        for c in coined {
            let term = Term::new(TermKind::Coined, c.key);
            lx.add(&c.name, Role::Term(term)); lx.keys.insert(c.key, term);
            lx.info.insert(term, TermInfo { name: c.name.clone(), plural: plural_of(&c.name), the: true, ..Default::default() });
        }
        // Typo index: single words of five letters or more that carry meaning.
        let mut words: Vec<&str> = lx.map.iter().filter(|(w, r)| w.len() >= 5 && !w.contains(' ') && r.iter().any(|x| matches!(x, Role::Term(_) | Role::Pred(..) | Role::Verb(..)))).map(|(w, _)| &**w).collect();
        words.sort_unstable();
        let words: Vec<Box<str>> = words.into_iter().map(Box::from).collect();
        for (i, w) in words.iter().enumerate() {
            let mut put = |k: &str| { let e = lx.fuzzy.entry(k.into()).or_default(); if !e.is_full() && !e.contains(&(i as u32)) { e.push(i as u32); } };
            put(w);
            for (ci, c) in w.char_indices() { let mut s = String::with_capacity(w.len()); s.push_str(&w[..ci]); s.push_str(&w[ci + c.len_utf8()..]); put(&s); }
        }
        lx.fuzzy_words = words;
        lx.stamp = (reg.blocks.len(), reg.items.len(), reg.species.len(), people.len(), coined.len());
        lx
    }
    fn add(&mut self, phrase: &str, role: Role) {
        let n = normalize(phrase).0; if n.is_empty() { return; }
        let e = self.map.entry(n.into_boxed_str()).or_default();
        if !e.contains(&role) { let _ = e.try_push(role); }
    }
    fn has_term(&self, w: &str) -> bool { self.map.get(w).is_some_and(|r| r.iter().any(|x| matches!(x, Role::Term(_)))) }
    pub fn roles(&self, w: &str) -> Option<&Roles> { self.map.get(w) }
    pub fn info(&self, t: Term) -> Option<&TermInfo> { self.info.get(&t) }
    /// The term a content key means: "wolf", "moon", "odra".
    pub fn by_key(&self, k: Sym) -> Term { if k.is_none() { Term::NONE } else if k.as_str() == "you" { Term::YOU } else { self.keys.get(&k).copied().unwrap_or(Term::new(TermKind::Concept, k)) } }
    pub fn knows_key(&self, k: Sym) -> bool { self.keys.contains_key(&k) }
    pub fn kin_category(&self, tie: Sym) -> Sym { self.kin_cat.get(&tie).copied().unwrap_or(tie) }
    pub fn person_with_job(&self, job: Sym) -> Option<Sym> { self.jobs.iter().find(|j| j.0 == job).map(|j| j.1) }
    /// Effective properties: the registry's when it knows the thing (laws included), else the authored fallback.
    pub fn props(&self, t: Term, reg: &Registry) -> Props {
        if let Some(th) = t.thing() && reg.exists(th) { return reg.props(th); }
        self.info.get(&t).map(|i| i.props).unwrap_or_default()
    }
    pub fn has_tag(&self, t: Term, tag: Sym, reg: &Registry) -> bool {
        self.info.get(&t).is_some_and(|i| i.tags.contains(&tag)) || t.thing().is_some_and(|th| reg.tags(th).contains(&tag))
    }
    /// One-letter typos of words of five letters or more.
    fn fuzzy_roles(&self, w: &str) -> Option<&Roles> {
        if w.len() < 5 || !w.is_ascii() { return None; }
        let mut best: Option<u32> = None;
        let mut check = |k: &str, this: &Lexicon| { if let Some(c) = this.fuzzy.get(k) { for &i in c { if near(w, &this.fuzzy_words[i as usize]) && best.is_none_or(|b| i < b) { best = Some(i); } } } };
        check(w, self);
        let mut buf = String::with_capacity(w.len());
        for i in 0..w.len() { buf.clear(); buf.push_str(&w[..i]); buf.push_str(&w[i + 1..]); check(&buf, self); }
        best.and_then(|i| self.map.get(&*self.fuzzy_words[i as usize]))
    }
}

/// Edit distance <= 1, or one swap of neighbours.
fn near(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a == b { return true; }
    let (la, lb) = (a.len(), b.len());
    if la.abs_diff(lb) > 1 { return false; }
    let mut i = 0; while i < la.min(lb) && a[i] == b[i] { i += 1; }
    if la == lb { a[i + 1..] == b[i + 1..] || (i + 1 < la && a[i] == b[i + 1] && a[i + 1] == b[i] && a[i + 2..] == b[i + 2..]) }
    else if la > lb { a[i + 1..] == b[i..] } else { a[i..] == b[i + 1..] }
}

pub fn plural_of(s: &str) -> String {
    if s.ends_with("s") || s.ends_with("x") || s.ends_with("ch") || s.ends_with("sh") { format!("{s}es") }
    else if let Some(st) = s.strip_suffix('y') && !st.ends_with(['a', 'e', 'o', 'u']) { format!("{st}ies") }
    else if let Some(st) = s.strip_suffix("f") { format!("{st}ves") }
    else { format!("{s}s") }
}
fn norm_word(s: &str) -> String { normalize(s).0 }

const CONTRACTIONS: &[(&str, &str)] = &[
    ("isn't", "is not"), ("aren't", "are not"), ("don't", "do not"), ("doesn't", "does not"), ("didn't", "did not"), ("can't", "can not"), ("cannot", "can not"), ("won't", "will not"), ("wasn't", "was not"), ("weren't", "were not"),
    ("shouldn't", "should not"), ("wouldn't", "would not"), ("couldn't", "could not"), ("mustn't", "must not"), ("haven't", "have not"), ("hasn't", "has not"), ("ain't", "is not"), ("shan't", "shall not"),
    ("isnt", "is not"), ("arent", "are not"), ("dont", "do not"), ("doesnt", "does not"), ("didnt", "did not"), ("cant", "can not"), ("wont", "will not"), ("wasnt", "was not"), ("werent", "were not"), ("shouldnt", "should not"),
    ("wouldnt", "would not"), ("couldnt", "could not"), ("mustnt", "must not"), ("havent", "have not"), ("hasnt", "has not"), ("aint", "is not"),
    ("i'm", "i am"), ("im", "i am"), ("i've", "i have"), ("ive", "i have"), ("i'll", "i will"), ("i'd", "i would"), ("you're", "you are"), ("youre", "you are"), ("you've", "you have"), ("you'll", "you will"), ("you'd", "you would"),
    ("we're", "we are"), ("we've", "we have"), ("we'll", "we will"), ("they're", "they are"), ("theyre", "they are"), ("they've", "they have"), ("they'll", "they will"),
    ("it's", "it is"), ("that's", "that is"), ("thats", "that is"), ("what's", "what is"), ("whats", "what is"), ("who's", "who is"), ("whos", "who is"), ("where's", "where is"), ("wheres", "where is"), ("there's", "there is"), ("theres", "there is"),
    ("he's", "he is"), ("she's", "she is"), ("here's", "here is"), ("how's", "how is"), ("hows", "how is"), ("let's", "let us"), ("thou", "you"), ("thee", "you"), ("thy", "your"), ("ye", "you"), ("u", "you"), ("ur", "your"), ("r", "are"),
];

/// Lowercase, strip punctuation, expand contractions, cap at 160 characters and 24 words. Returns (text, had a question mark).
pub fn normalize(text: &str) -> (String, bool) {
    let mut out = String::with_capacity(text.len().min(200)); let mut q = false; let mut word = String::new(); let mut n = 0usize;
    let flush = |word: &mut String, out: &mut String, n: &mut usize| {
        if word.is_empty() || *n >= 24 { word.clear(); return; }
        let w = word.trim_matches('\'');
        if w.is_empty() { word.clear(); return; }
        let mut push = |s: &str, out: &mut String| { for part in s.split(' ') { if *n >= 24 { break; }
        if !out.is_empty() { out.push(' '); } out.push_str(part); *n += 1; } };
        if let Some((_, to)) = CONTRACTIONS.iter().find(|c| c.0 == w) { push(to, out); }
        else if let Some(st) = w.strip_suffix("'s") { if !st.is_empty() { push(st, out); push("'s", out); } }
        else if let Some(st) = w.strip_suffix("s'") { if !st.is_empty() { push(st, out); push("'s", out); } }
        else if let Some(st) = w.strip_suffix("n't") { if !st.is_empty() { push(st, out); push("not", out); } }
        else if let Some(st) = w.strip_suffix("'re") { push(st, out); push("are", out); }
        else if let Some(st) = w.strip_suffix("'ll") { push(st, out); push("will", out); }
        else if let Some(st) = w.strip_suffix("'ve") { push(st, out); push("have", out); }
        else if w.contains('\'') { let s: String = w.chars().filter(|c| *c != '\'').collect(); push(&s, out); }
        else { push(w, out); }
        word.clear();
    };
    for c in text.chars().take(160) {
        let c = if c == '\u{2019}' || c == '\u{2018}' || c == '`' { '\'' } else { c };
        if c.is_alphanumeric() { for l in c.to_lowercase() { word.push(l); } }
        else if c == '\'' { word.push('\''); }
        else { if c == '?' { q = true; } flush(&mut word, &mut out, &mut n); }
    }
    flush(&mut word, &mut out, &mut n);
    (out, q)
}

#[derive(Clone, Debug, Default)]
struct Tok { roles: Roles, /** first raw word */ at: u8, len: u8 }
impl Tok {
    fn is(&self, f: impl Fn(&Role) -> bool) -> bool { self.roles.iter().any(f) }
    fn term(&self) -> Option<Term> { self.roles.iter().find_map(|r| if let Role::Term(t) = r { Some(*t) } else { None }) }
    fn act(&self) -> Option<Term> { self.roles.iter().find_map(|r| match r { Role::Term(t) if t.kind == TermKind::Act => Some(*t), _ => None }) }
    fn noun(&self) -> Option<Term> { self.roles.iter().find_map(|r| match r { Role::Term(t) if t.kind != TermKind::Act => Some(*t), _ => None }).or_else(|| self.act()) }
    fn order(&self) -> Option<Pred> { self.roles.iter().find_map(|r| if let Role::Order(p) = r { Some(*p) } else { None }) }
    fn verb(&self) -> Option<(Pred, bool)> { self.roles.iter().find_map(|r| if let Role::Verb(p, n) = r { Some((*p, *n)) } else { None }) }
    fn unknown(&self) -> bool { self.roles.is_empty() }
    fn cop(&self) -> bool { self.is(|r| *r == Role::Cop) }
    fn neg(&self) -> bool { self.is(|r| matches!(r, Role::Neg | Role::Forbid)) && !self.is(|r| matches!(r, Role::Urge)) }
    fn filler(&self) -> bool { !self.roles.is_empty() && self.roles.iter().all(|r| matches!(r, Role::Det | Role::Stop | Role::Aux | Role::Quant | Role::Prep | Role::Urge | Role::Cop)) }
}

struct Sentence<'a> { lx: &'a Lexicon, ctx: &'a Ctx, raw: Vec<&'a str>, toks: Vec<Tok>, mention: Term, coined: Option<(Sym, String)>, quant: bool }

#[derive(Clone, Copy, Default)]
struct Np { term: Term, owner: Term }

impl<'a> Sentence<'a> {
    fn new(lx: &'a Lexicon, ctx: &'a Ctx, norm: &'a str) -> Self {
        let raw: Vec<&str> = norm.split(' ').filter(|s| !s.is_empty()).collect();
        let mut toks = Vec::with_capacity(raw.len()); let mut i = 0; let mut buf = String::new();
        while i < raw.len() {
            let mut hit = None;
            for n in (1..=4usize.min(raw.len() - i)).rev() {
                buf.clear(); for (k, w) in raw[i..i + n].iter().enumerate() { if k > 0 { buf.push(' '); } buf.push_str(w); }
                if let Some(r) = lx.roles(&buf) { hit = Some((r.clone(), n, false)); break; }
                // Plural of the last word: wolves, berries, foxes, gods.
                let last = raw[i + n - 1]; let head = buf.len() - last.len();
                let mut found = None;
                for sing in singulars(last) { let mut s = String::with_capacity(buf.len()); s.push_str(&buf[..head]); s.push_str(&sing); if let Some(r) = lx.roles(&s) { found = Some(r.clone()); break; } }
                if let Some(r) = found { hit = Some((r, n, true)); break; }
            }
            if hit.is_none() && let Some(r) = lx.fuzzy_roles(raw[i]) { hit = Some((r.clone(), 1, false)); }
            let (roles, n, _plural) = hit.unwrap_or((Roles::new(), 1, false));
            toks.push(Tok { roles, at: i as u8, len: n as u8 }); i += n;
        }
        Sentence { lx, ctx, raw, toks, mention: Term::NONE, coined: None, quant: false }
    }
    fn pron(&self, p: Pron) -> Term { match p { Pron::I => Term::YOU, Pron::You => Term::person(self.ctx.listener), Pron::We => Term::VILLAGE, Pron::They => self.ctx.last_ref } }
    fn text(&self, t: &Tok) -> String { self.raw[t.at as usize..(t.at + t.len) as usize].join(" ") }
    fn kin(&self, owner: Term, cat: Sym) -> Option<Term> {
        if owner != Term::person(self.ctx.listener) { return None; }
        self.ctx.ties.iter().find(|(tie, _)| self.lx.kin_category(*tie) == cat || (cat.as_str() == "kin" && tie.is_some())).map(|(_, who)| Term::person(*who))
    }
    /// A noun phrase starting at `i`: determiners, an owner, then a known thing, a person, or (if allowed) a made-up name.
    fn np(&mut self, mut i: usize, coin: bool) -> Option<(Np, usize)> {
        let mut owner = Term::NONE; let start = i;
        loop {
            let t = self.toks.get(i)?;
            if let Some(p) = t.roles.iter().find_map(|r| if let Role::Poss(p) = r { Some(*p) } else { None }) {
                // "her"/"mine" alone can be the whole phrase.
                let next_is_noun = self.toks.get(i + 1).is_some_and(|n| n.noun().is_some() || n.is(|r| matches!(r, Role::Kin(_) | Role::Job(_) | Role::Det)));
                if next_is_noun { owner = self.pron(p); i += 1; continue; }
                let term = self.pron(p); if term.is_none() { return None; }
                return Some((Np { term, owner: Term::NONE }, i + 1));
            }
            if t.is(|r| matches!(r, Role::Quant)) { self.quant = true; i += 1; continue; }
            if t.is(|r| matches!(r, Role::Det)) && t.noun().is_none() { i += 1; continue; }
            // "three of Maro's sheep", "one of the wolves"
            if i == start && t.is(|r| *r == Role::Stop) && t.noun().is_none() && self.toks.get(i + 1).is_some_and(|n| n.is(|r| *r == Role::Prep)) { i += 2; continue; }
            // A mangled article ("teh moon") in front of something we know.
            if i == start && t.unknown() && self.raw[t.at as usize].len() <= 3 && self.toks.get(i + 1).is_some_and(|n| n.noun().is_some()) { i += 1; continue; }
            break;
        }
        let t = self.toks.get(i)?.clone();
        if owner.is_some() && let Some(cat) = t.roles.iter().find_map(|r| if let Role::Kin(c) = r { Some(*c) } else { None }) && let Some(who) = self.kin(owner, cat) {
            self.mention = who; return Some((Np { term: who, owner: Term::NONE }, i + 1));
        }
        if let Some(j) = t.roles.iter().find_map(|r| if let Role::Job(j) = r { Some(*j) } else { None }) && t.noun().is_none() && let Some(k) = self.lx.person_with_job(j) {
            let who = Term::person(k); self.mention = who; return Some((Np { term: who, owner }, i + 1));
        }
        // "the sky whale": a known word leading into unknown ones before the verb is a new name, not the known thing.
        if coin && t.noun().is_some() && self.toks.get(i + 1).is_some_and(|n| n.unknown()) {
            let mut j = i + 1; while j < self.toks.len() && j < i + 3 && self.toks[j].unknown() { j += 1; }
            if self.toks.get(j).is_none_or(|n| n.cop() || n.is(|r| matches!(r, Role::Cause))) {
                let name = self.raw[t.at as usize..(self.toks[j - 1].at + self.toks[j - 1].len) as usize].join(" ");
                let key = Sym::slug(&name);
                if key.is_some() && name.split(' ').all(|w| w.len() >= 3) { let term = Term::new(TermKind::Coined, key); self.coined = Some((key, name)); self.mention = term; return Some((Np { term, owner }, j)); }
            }
        }
        if let Some(term) = t.noun() {
            // "Dov's logs": the first noun is the owner.
            if self.toks.get(i + 1).is_some_and(|n| n.is(|r| *r == Role::PossMark)) && let Some((inner, j)) = self.np_tail(i + 2) { self.mention = term; return Some((Np { term: inner, owner: term }, j)); }
            if term.kind != TermKind::Act { self.mention = term; }
            return Some((Np { term, owner }, i + 1));
        }
        if let Some(p) = t.roles.iter().find_map(|r| if let Role::Pron(p) = r { Some(*p) } else { None }) {
            let term = self.pron(p); if term.is_none() { return None; }
            return Some((Np { term, owner }, i + 1));
        }
        if coin && t.unknown() {
            // Up to three unknown words in a row become a name: "the sky whale".
            let mut j = i; let mut name = String::new();
            while j < self.toks.len() && j < i + 3 && self.toks[j].unknown() { let w = self.raw[self.toks[j].at as usize]; if w.len() < 3 || w.chars().any(|c| c.is_ascii_digit()) { break; }
            if !name.is_empty() { name.push(' '); } name.push_str(w); j += 1; }
            if name.is_empty() { return None; }
            let key = Sym::slug(&name); if key.is_none() { return None; }
            let term = Term::new(TermKind::Coined, key);
            self.coined = Some((key, name)); self.mention = term;
            return Some((Np { term, owner }, j));
        }
        None
    }
    fn np_tail(&mut self, i: usize) -> Option<(Term, usize)> { let mut k = i; while self.toks.get(k).is_some_and(|t| t.is(|r| matches!(r, Role::Det)) && t.noun().is_none()) { k += 1; } let t = self.toks.get(k)?; t.noun().map(|n| (n, k + 1)) }
    fn first_unknown(&self) -> Option<String> { self.toks.iter().find(|t| t.unknown() && self.raw[t.at as usize].len() >= 3).map(|t| self.text(t)) }
    fn any_term(&self) -> Term {
        for t in &self.toks {
            if let Some(n) = t.roles.iter().find_map(|r| match r { Role::Term(t) if t.kind != TermKind::Act => Some(*t), _ => None }) { return n; }
            if let Some(j) = t.roles.iter().find_map(|r| if let Role::Job(j) = r { Some(*j) } else { None }) && let Some(k) = self.lx.person_with_job(j) { return Term::person(k); }
        }
        for t in &self.toks { if let Some(p) = t.roles.iter().find_map(|r| if let Role::Pron(Pron::They) = r { Some(Pron::They) } else { None }) && self.pron(p).is_some() { return self.pron(p); } }
        Term::NONE
    }
    fn skip(&self, mut i: usize, f: impl Fn(&Tok) -> bool) -> usize { while self.toks.get(i).is_some_and(&f) { i += 1; } i }

    /// "never cut the old oak", "we must feed the wolves", "worship the moon".
    fn imperative(&mut self) -> Option<Claim> {
        let mut i = self.skip(0, |t| t.is(|r| *r == Role::Stop) && t.roles.len() == 1);
        let t0 = self.toks.get(i)?.clone();
        if t0.is(|r| *r == Role::Forbid) && !t0.cop() {
            i = self.skip(i + 1, |t| t.is(|r| *r == Role::Aux) && t.act().is_none() && t.order().is_none());
            let t = self.toks.get(i)?.clone();
            if let Some(act) = t.act() {
                let j = self.skip(i + 1, |t| t.is(|r| *r == Role::Prep) && t.noun().is_none());
                return Some(match self.np(j, true) { Some((np, _)) => Claim::new(np.term, Pred::IsForbidden).with(act), None => Claim::new(act, Pred::IsForbidden) });
            }
            if let Some(p) = t.order() { let j = self.skip(i + 1, |t| t.is(|r| *r == Role::Prep) && t.noun().is_none()); let (np, _) = self.np(j, true)?; return Some(Claim::new(np.term, p).negated()); }
            return None;
        }
        if t0.is(|r| *r == Role::Urge) { i = self.skip(i + 1, |t| t.is(|r| *r == Role::Aux) && t.order().is_none()); }
        let t = self.toks.get(i)?.clone();
        // A bare order must open the sentence: "fear the dark", not "wolves fear fire".
        let p = t.order()?;
        if t.is(|r| matches!(r, Role::Pron(_))) { return None; }
        let j = self.skip(i + 1, |t| t.is(|r| *r == Role::Prep) && t.noun().is_none());
        let (np, _) = self.np(j, true)?;
        Some(Claim::new(np.term, p))
    }

    /// "S is [not] a P", "S stole W from O", "S brings O", "O is caused by S".
    fn declarative(&mut self) -> Option<Claim> {
        let i0 = self.skip(0, |t| t.is(|r| *r == Role::Stop) && t.noun().is_none() && !t.is(|r| matches!(r, Role::Pron(_) | Role::Poss(_))));
        let (s, mut i) = self.np(i0, true)?;
        let coined_subject = self.coined.clone();
        let mut neg = false; let subj = s.term;
        while let Some(t) = self.toks.get(i).cloned() {
            if t.is(|r| *r == Role::CausedBy) { let j = i + 1; let (o, _) = self.np(j, false)?; return Some(Claim { neg, ..Claim::new(o.term, Pred::Causes).about(subj) }); }
            let later_verb = self.toks[i + 1..].iter().take(3).any(|n| n.verb().is_some() || n.is(|r| matches!(r, Role::Cause | Role::CausedBy)) || n.roles.iter().any(|r| matches!(r, Role::Pred(..))));
            if t.cop() {
                let mut j = i + 1; let mut obj = Term::NONE;
                loop {
                    let n = self.toks.get(j).cloned()?;
                    if n.neg() && !n.roles.iter().any(|r| matches!(r, Role::Pred(..))) { neg = !neg; j += 1; continue; }
                    if let Some(p) = n.roles.iter().find_map(|r| if let Role::Poss(p) = r { Some(*p) } else { None }) && self.toks.get(j + 1).is_some_and(|x| x.roles.iter().any(|r| matches!(r, Role::Pred(..)))) { obj = self.pron(p); j += 1; continue; }
                    if n.roles.iter().any(|r| matches!(r, Role::Pred(..))) { break; }
                    if n.is(|r| matches!(r, Role::Det | Role::Aux | Role::Quant | Role::Stop)) && n.verb().is_none() && !n.is(|r| matches!(r, Role::CausedBy)) && n.noun().is_none() { if n.is(|r| *r == Role::Quant) { self.quant = true; } j += 1; continue; }
                    break;
                }
                let n = self.toks.get(j)?.clone();
                if n.is(|r| *r == Role::CausedBy) { let (o, _) = self.np(j + 1, false)?; return Some(Claim { neg, ..Claim::new(o.term, Pred::Causes).about(subj) }); }
                let preds: ArrayVec<(Pred, bool), 4> = n.roles.iter().filter_map(|r| if let Role::Pred(p, a) = r { Some((*p, *a)) } else { None }).collect();
                if !preds.is_empty() {
                    let personal = matches!(subj.kind, TermKind::Person | TermKind::Player);
                    let pick = preds.iter().copied().find(|(p, _)| personal == matches!(p, Pred::IsWise | Pred::Lied | Pred::Stole | Pred::Killed | Pred::IsFriend | Pred::IsEnemy | Pred::Helped | Pred::IsGod)).unwrap_or(preds[0]);
                    // "X is the god of Y", "a friend to us"
                    if let Some(pr) = self.toks.get(j + 1) && pr.is(|r| *r == Role::Prep) && let Some((o, _)) = self.np(j + 2, false) { obj = o.term; }
                    self.coined = coined_subject;
                    return Some(Claim { subj, pred: pick.0, obj, what: Term::NONE, neg: neg ^ pick.1, all: self.quant });
                }
                if n.verb().is_some() || n.is(|r| *r == Role::Cause) { i = j; continue; }
                return None;
            }
            if t.is(|r| *r == Role::Cause) && !(t.is(|r| *r == Role::Aux) && later_verb) {
                let j = self.skip(i + 1, |t| t.is(|r| *r == Role::Prep) && t.noun().is_none());
                let (o, _) = self.np(j, coined_subject.is_none())?;
                self.coined = self.coined.take().or(coined_subject);
                return Some(Claim { neg, ..Claim::new(subj, Pred::Causes).about(o.term) });
            }
            if let Some((p, anti)) = t.verb() && !(t.is(|r| *r == Role::Aux) && later_verb) {
                if coined_subject.is_some() { return None; }
                let mut j = i + 1; let mut c = Claim::new(subj, p); c.neg = neg ^ anti;
                let from = self.toks.get(j).is_some_and(|t| t.is(|r| *r == Role::Prep) && t.noun().is_none());
                if from { j += 1; }
                if let Some((o, k)) = self.np(j, false) {
                    let personish = |t: Term| matches!(t.kind, TermKind::Person | TermKind::Player | TermKind::Village);
                    match p {
                        Pred::Stole => {
                            if o.owner.is_some() { c.obj = o.owner; c.what = o.term; } else if personish(o.term) { c.obj = o.term; } else { c.what = o.term; }
                            // "stole logs from Dov"
                            if c.obj.is_none() && self.toks.get(k).is_some_and(|t| t.is(|r| *r == Role::Prep)) && let Some((v, _)) = self.np(k + 1, false) { c.obj = v.term; }
                        }
                        Pred::Killed if o.owner.is_some() && matches!(o.term.kind, TermKind::Item | TermKind::Block) => { c.pred = Pred::Stole; c.obj = o.owner; c.what = o.term; }
                        Pred::Lied => { if personish(o.term) { c.obj = o.term; } else { c.what = o.term; } }
                        _ => { c.obj = o.term; if o.owner.is_some() { c.what = o.owner; } }
                    }
                }
                c.all = self.quant;
                return Some(c);
            }
            if t.neg() { neg = !neg; i += 1; continue; }
            if t.filler() || t.is(|r| matches!(r, Role::Aux | Role::Stop | Role::Quant)) { if t.is(|r| *r == Role::Quant) { self.quant = true; } i += 1; continue; }
            break;
        }
        // Two things and no verb we know: "the moon is a wolf".
        None
    }
}

fn singulars(w: &str) -> ArrayVec<String, 4> {
    let mut v = ArrayVec::new();
    if w.len() < 3 { return v; }
    if let Some(s) = w.strip_suffix("ves") { v.push(format!("{s}f")); v.push(format!("{s}fe")); }
    if let Some(s) = w.strip_suffix("ies") { v.push(format!("{s}y")); }
    if let Some(s) = w.strip_suffix("es") && !v.is_full() { v.push(s.to_string()); }
    if let Some(s) = w.strip_suffix('s') && !w.ends_with("ss") && !v.is_full() { v.push(s.to_string()); }
    v
}

fn has_phrase(s: &str, p: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(i) = s[from..].find(p) {
        let a = from + i; let b = a + p.len();
        if (a == 0 || s.as_bytes()[a - 1] == b' ') && (b == s.len() || s.as_bytes()[b] == b' ') { return Some(a); }
        from = a + 1; if from >= s.len() { break; }
    }
    None
}
/// Longest phrase of the list that opens the text; returns what follows it.
fn starts<'a>(s: &'a str, list: &[String]) -> Option<&'a str> {
    let mut best: Option<&str> = None; let mut len = 0;
    for p in list { if p.len() > len && s.starts_with(p.as_str()) && (s.len() == p.len() || s.as_bytes()[p.len()] == b' ') { best = Some(s[p.len()..].trim_start()); len = p.len(); } }
    best
}
fn contains(s: &str, list: &[String]) -> bool { list.iter().any(|p| has_phrase(s, p).is_some()) }
fn words(s: &str) -> usize { s.split(' ').filter(|w| !w.is_empty()).count() }

/// How a sentence was cut into words and what each could mean. For content authors chasing a misread.
pub fn debug_tokens(lx: &Lexicon, text: &str, ctx: &Ctx) -> Vec<String> {
    let (norm, _) = normalize(text);
    let sen = Sentence::new(lx, ctx, &norm);
    sen.toks.iter().map(|t| format!("{} {:?}", sen.text(t), t.roles)).collect()
}

/// The whole parser. Deterministic; allocates only small strings.
pub fn parse(lx: &Lexicon, text: &str, ctx: &Ctx) -> Parsed {
    let d = data();
    let (norm, question) = normalize(text);
    let mut out = Parsed { intent: Intent::Unknown, mention: Term::NONE, word: None, two: (Term::NONE, Term::NONE), question, greeted: false, coined: None };
    if norm.is_empty() { return out; }
    let mut s: &str = &norm;
    let term_of = |rest: &str, out: &mut Parsed| -> Term {
        if rest.is_empty() { return Term::NONE; }
        let mut sen = Sentence::new(lx, ctx, rest);
        let t = match sen.np(0, false) { Some((np, _)) => np.term, None => sen.any_term() };
        if t.is_some() { out.mention = t; } else { out.word = sen.first_unknown(); }
        t
    };
    macro_rules! done { ($i:expr) => {{ out.intent = $i; return out; }}; }

    if contains(s, d.list("threat")) { done!(Intent::Threat); }
    if let Some(rest) = starts(s, d.list("greet")) { if words(rest) <= 2 { done!(Intent::Greet); } out.greeted = true; s = rest; }
    if let Some(rest) = starts(s, d.list("farewell")) && words(rest) <= 2 { done!(Intent::Farewell); }
    if (starts(s, d.list("apologize")).is_some() || has_phrase(s, "sorry").is_some()) && words(s) <= 8 { done!(Intent::Apologize); }
    if (starts(s, d.list("thank")).is_some() || has_phrase(s, "thank you").is_some()) && words(s) <= 7 { done!(Intent::Thank); }
    if contains(s, d.list("insult_phrase")) { done!(Intent::Insult); }
    if contains(s, d.list("affection")) { done!(Intent::Praise); }
    // Questions with fixed shapes.
    if contains(s, d.list("ask_me")) { done!(Intent::AskMe); }
    if contains(s, d.list("ask_name")) { done!(Intent::AskName); }
    if contains(s, d.list("ask_feeling")) { done!(Intent::AskFeeling); }
    if contains(s, d.list("ask_job")) { done!(Intent::AskJob); }
    if contains(s, d.list("ask_need")) { done!(Intent::AskNeed); }
    if contains(s, d.list("ask_time")) { done!(Intent::AskTime); }
    if contains(s, d.list("ask_weather")) { done!(Intent::AskWeather); }
    if contains(s, d.list("ask_like")) { done!(Intent::AskLike); }
    if contains(s, d.list("ask_who")) { let _ = term_of(s, &mut out); done!(Intent::AskWho); }
    if let Some(rest) = starts(s, d.list("ask_belief")) { let t = term_of(rest, &mut out); if t.is_some() || out.word.is_some() { done!(Intent::AskBelief(t)); } }
    if let Some(rest) = starts(s, d.list("ask_where")) { let t = term_of(rest, &mut out); done!(Intent::AskWhere(t)); }
    if let Some(rest) = starts(s, d.list("ask_about")) { let t = term_of(rest, &mut out); if t.is_some() || out.word.is_some() { done!(Intent::AskAbout(t)); } }
    if contains(s, d.list("ask_rumor")) && words(s) <= 8 { done!(Intent::AskRumor); }
    if let Some(rest) = starts(s, d.list("promise")) {
        let has = |w: &str| has_phrase(s, w).is_some();
        let kind = if has("never") || has("not") { PromiseKind::Spare } else if has("bring") || has("give") || has("fetch") || has("get you") || has("find") || has("pay") || has("return") { PromiseKind::Bring } else if has("protect") || has("guard") || has("help") || has("keep") { PromiseKind::Guard } else { PromiseKind::Word };
        let mut sen = Sentence::new(lx, ctx, rest);
        // The thing promised is the last real noun: "I will bring you bread".
        let mut what = Term::NONE;
        for t in &sen.toks { if let Some(n) = t.roles.iter().find_map(|r| match r { Role::Term(t) if t.kind != TermKind::Act => Some(*t), _ => None }) { what = n; } }
        if what.is_none() { what = sen.any_term(); }
        sen.mention = what; out.mention = what;
        done!(Intent::Promise(kind, what));
    }

    let mut sen = Sentence::new(lx, ctx, s);
    let n = sen.toks.len();
    // "you are wonderful" / "you fool" / "idiot!"
    {
        let praise = d.list("praise"); let insult = d.list("insult");
        let you_at = sen.toks.iter().position(|t| t.is(|r| *r == Role::Pron(Pron::You)));
        let tail = |from: usize| -> String { sen.raw[sen.toks.get(from).map(|t| t.at as usize).unwrap_or(sen.raw.len())..].join(" ") };
        if let Some(y) = you_at && y <= 1 {
            let mut j = y + 1; let mut neg = false;
            if sen.toks.get(j).is_some_and(|t| t.cop()) { j += 1; }
            while sen.toks.get(j).is_some_and(|t| t.is(|r| matches!(r, Role::Det | Role::Neg | Role::Quant)) && !t.roles.iter().any(|r| matches!(r, Role::Pred(..)))) { if sen.toks[j].neg() { neg = !neg; } j += 1; }
            let rest = tail(j);
            let rest_det = tail(j.saturating_sub(1));
            let bare = rest.strip_prefix("a ").or_else(|| rest.strip_prefix("an ")).or_else(|| rest.strip_prefix("the ")).or_else(|| rest.strip_prefix("such a ")).unwrap_or(&rest);
            let hit = |list: &[String]| !rest.is_empty() && list.iter().any(|p| rest == *p || bare == *p || rest.starts_with(&format!("{p} ")) || bare.starts_with(&format!("{p} ")) || rest_det == *p);
            let accuse = sen.toks.get(j).is_some_and(|t| t.roles.iter().any(|r| matches!(r, Role::Pred(Pred::Stole | Pred::Lied | Pred::Killed | Pred::IsGod | Pred::IsCursed | Pred::IsEnemy | Pred::IsDangerous, _))));
            if !accuse && j < n + 1 { if hit(insult) { done!(if neg { Intent::Praise } else { Intent::Insult }); }
            if hit(praise) && j > y + 1 { done!(if neg { Intent::Insult } else { Intent::Praise }); } }
        }
        if n <= 3 && you_at.is_none() && sen.toks.iter().all(|t| t.term().is_none()) && insult.iter().any(|p| has_phrase(s, p).is_some()) && !sen.toks.iter().any(|t| t.cop()) { done!(Intent::Insult); }
    }
    // "is the moon a god?" asks; it does not tell.
    if sen.toks.first().is_some_and(|t| t.cop() || (t.is(|r| *r == Role::Aux) && question)) && !sen.toks.first().is_some_and(|t| t.is(|r| matches!(r, Role::Forbid | Role::Urge))) {
        let me = Term::person(ctx.listener);
        // "do you eat mushrooms?" is about mushrooms; "is the moon a god?" about the moon.
        let about = sen.toks.iter().skip(1).filter_map(|t| t.roles.iter().find_map(|r| match r { Role::Term(t) if t.kind != TermKind::Act => Some(*t), _ => None })).find(|t| *t != me);
        if let Some(t) = about { out.mention = t; done!(Intent::AskBelief(t)); }
        if let Some((np, _)) = sen.np(1, false) && sen.toks.first().is_some_and(|t| t.cop()) { out.mention = np.term; done!(Intent::AskBelief(np.term)); }
    }
    if let Some(c) = sen.imperative() { out.mention = sen.mention; out.coined = sen.coined.take(); done!(Intent::Claim(c)); }
    sen.coined = None; sen.quant = false;
    // Orders to the listener.
    let no_statement = !sen.toks.iter().skip(1).any(|t| t.cop() || t.verb().is_some() || t.is(|r| matches!(r, Role::Cause | Role::CausedBy))) || n <= 3;
    let trade_words = |sen: &Sentence, out: &mut Parsed| -> Intent { let mut t = Term::NONE; for k in &sen.toks { if let Some(x) = k.roles.iter().find_map(|r| match r { Role::Term(t) if matches!(t.kind, TermKind::Item | TermKind::Block) => Some(*t), _ => None }) { t = x; } } out.mention = t; Intent::TradeOpen(t) };
    if no_statement && contains(s, d.list("trade")) { let i = trade_words(&sen, &mut out); done!(i); }
    if no_statement {
        if let Some(rest) = starts(s, d.list("cmd_give")) && !rest.is_empty() {
            let rest = rest.strip_prefix("me ").or_else(|| rest.strip_prefix("us ")).unwrap_or(rest);
            if rest != "me" { let t = term_of(rest, &mut out); if t.is_some() || out.word.is_some() { done!(Intent::Command(Cmd::Give(t))); } }
        }
        if starts(s, d.list("cmd_follow")).is_some() { done!(Intent::Command(Cmd::Follow)); }
        if let Some(rest) = starts(s, d.list("cmd_go")) && !rest.is_empty() { let t = term_of(rest, &mut out); if t.is_some() { done!(Intent::Command(Cmd::GoTo(t))); } }
        if starts(s, d.list("cmd_stop")).is_some_and(|r| words(r) <= 2) { done!(Intent::Command(Cmd::Stop)); }
        if starts(s, d.list("cmd_come")).is_some_and(|r| words(r) <= 2) { done!(Intent::Command(Cmd::Come)); }
        if starts(s, d.list("cmd_misc")).is_some_and(|r| words(r) <= 2) { done!(Intent::Command(Cmd::Misc)); }
    }
    if let Some(c) = sen.declarative() {
        // A made-up subject only counts for things you can be, not things you did.
        let ok = sen.coined.is_none() || !c.pred.is_charge();
        if ok { out.mention = sen.mention; out.coined = sen.coined.take(); done!(Intent::Claim(c)); }
    }
    sen.coined = None;
    if contains(s, d.list("trade")) { let i = trade_words(&sen, &mut out); done!(i); }
    if d.list("yes").iter().any(|p| s == p) { done!(Intent::Yes); }
    if d.list("no").iter().any(|p| s == p) { done!(Intent::No); }
    if starts(s, d.list("cmd_stop")).is_some() && n <= 3 { done!(Intent::Command(Cmd::Stop)); }
    if out.greeted && n <= 3 { done!(Intent::Greet); }
    // Nothing fits. Keep whatever we recognised so the reply can echo it.
    let mut terms = sen.toks.iter().filter_map(|t| t.roles.iter().find_map(|r| match r { Role::Term(t) if t.kind != TermKind::Act => Some(*t), _ => None }));
    let a = terms.next().unwrap_or(Term::NONE); let b = terms.find(|t| *t != a).unwrap_or(Term::NONE);
    out.two = (a, b); out.mention = if a.is_some() { a } else { sen.any_term() };
    out.word = sen.first_unknown();
    if question && out.mention.is_some() { done!(Intent::AskAbout(out.mention)); }
    out
}
