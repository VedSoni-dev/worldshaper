//! The Proving Ground (docs/PEAK.md 5): nothing the player asks for enters the world unproven.
//! Words -> promises -> drafts -> validation and worth -> a trial in a hidden pocket world -> look checks ->
//! automatic repair and a second trial -> the best draft, with what could not be kept said plainly.
//! How it works, how to tune it, what the lead has to call: docs/build/proving.md.
use std::sync::Arc;
use ws_create::{look_check, make, promise::{self, Check, Promise, Src, Verdict}, repair};
use ws_types::*;

#[path = "proving_arena.rs"] pub mod arena;
#[path = "proving_checks.rs"] pub mod checks;
#[path = "proving_state.rs"] mod state;
#[path = "proving_worker.rs"] mod worker;
#[cfg(test)] #[path = "proving_tests.rs"] mod tests;
pub use state::{hook, ProvingState, MINE};
pub use worker::{Prover, ProverStats, Retry};

/// Run something on the proving state beside the world, the way `mind`, `magic` and `law` are passed.
pub(crate) fn with<R>(w: &mut crate::world::World, f: impl FnOnce(&mut crate::world::World, &mut ProvingState) -> R) -> R { let mut st = std::mem::take(&mut w.proving); let r = f(w, &mut st); w.proving = st; r }
/// Once a tick. Nothing on trial, nothing on the page: one comparison.
pub(crate) fn step(w: &mut crate::world::World) { if !w.proving.idle() { with(w, hook::step); } }

/// One promise and how it came out, before and after mending.
#[derive(Clone, Debug)]
pub struct Row { pub promise: Promise, pub first: Verdict, pub verdict: Verdict }
/// The result of one draft's trial.
#[derive(Clone, Debug)]
pub struct Proof {
    pub creation: Creation, pub rows: Vec<Row>, /** what was mended, plain words */ pub repairs: Vec<String>, /** words nobody understood */ pub unknown: Vec<String>,
    pub score: i32, /** it could not be made safe: do not let it in */ pub refused: Option<String>, pub ms: f32, pub trials: u32, /** what the pocket world told the visitor in the last trial (refusals, toasts), for diagnosis */ pub denied: Vec<String>,
}
impl Proof {
    /// (kept, asked) over what was asked for and understood, before and after mending.
    pub fn kept(&self) -> (u32, u32, u32) { let asked = self.rows.iter().filter(|r| r.promise.asked()); let n = asked.clone().count() as u32; (asked.clone().filter(|r| r.first.kept()).count() as u32, asked.filter(|r| r.verdict.kept()).count() as u32, n) }
    /// The page: one line per promise (`+` kept, `-` not kept with why), then `!` notes. This is what travels in
    /// `AiReply::Pack::note` and what `hook::making` shows, ticked one by one.
    pub fn page(&self) -> String {
        let mut s = String::new();
        for r in self.rows.iter().filter(|r| r.promise.asked() || (r.promise.src == Src::Implied && !matches!(r.verdict, Verdict::Untested))) {
            match &r.verdict { Verdict::Kept => { s.push_str("+ "); s.push_str(&r.promise.text); } Verdict::Broken(why) => { s.push_str("- "); s.push_str(&r.promise.text); s.push_str(" | "); s.push_str(why); } Verdict::Untested => { s.push_str("? "); s.push_str(&r.promise.text); } }
            s.push('\n');
        }
        for r in self.rows.iter().filter(|r| matches!(r.promise.src, Src::Safety | Src::Look) && r.verdict.broken()) { if let Verdict::Broken(why) = &r.verdict { s.push_str(&format!("- {} | {why}\n", r.promise.text)); } }
        for n in self.notes() { s.push_str("! "); s.push_str(&n); s.push('\n'); }
        s
    }
    /// What the page says under the list: what was mended, what could not be kept, what was not understood.
    pub fn notes(&self) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        if let Some(r) = &self.refused { v.push(format!("It was not let into the world: {r}.")); }
        for r in self.rows.iter().filter(|r| r.promise.asked()) { if let Verdict::Broken(why) = &r.verdict { v.push(repair::leftover(&r.promise.text, why)); } }
        let mended: Vec<&str> = self.rows.iter().filter(|r| r.first.broken() && r.verdict.kept()).map(|r| r.promise.text.as_str()).collect();
        if !mended.is_empty() { v.push(format!("Mended on the way: {}.", mended.join(", "))); }
        if !self.unknown.is_empty() { v.push(format!("I did not understand: {}.", self.unknown.join(", "))); }
        v.truncate(8); v
    }
}

/// A place to prove things for one world: its definitions, its laws, and what an undisturbed stretch of valley
/// looks like there (measured once, then compared against).
pub struct Ground { pub reg: Arc<Registry>, pub laws: Vec<Law>, base: Option<checks::Wild>, /** ticks of the wild run */ pub wild_ticks: u32, denied: Vec<String> }

impl Ground {
    /// The world's definitions changed. What an undisturbed valley looks like is kept while the laws are the same.
    pub fn renew(&mut self, reg: Arc<Registry>, laws: Vec<Law>) { let same = self.laws.len() == laws.len() && self.laws.iter().zip(&laws).all(|(a, b)| a.id == b.id && a.status == b.status && a.strength == b.strength); if !same { self.base = None; self.laws = laws; } self.reg = reg; }
    pub fn new(reg: Arc<Registry>, laws: Vec<Law>) -> Ground { Ground { reg, laws, base: None, wild_ticks: 500, denied: vec![] } }
    fn base(&mut self) -> checks::Wild { if self.base.is_none() { self.base = Some(checks::wild(&self.reg, &self.laws, &[], self.wild_ticks)); } self.base.unwrap_or_default() }

    /// The promises a draft makes: from the words when there are words, else read off the draft itself.
    pub fn promises(&self, words: &str, c: &Creation) -> (Vec<Promise>, promise::Reading) {
        // no words: a fusion, an import, a Director species, a part. What it does is what it promises.
        let reading = if words.trim().is_empty() { promise::Reading::default() } else { promise::read(words, c.thing().kind, &self.reg) };
        let mut v = reading.promises.clone();
        if v.is_empty() { let base = match make::origin(c) { Origin::Player { parents, .. } => parents.first().map(|t| self.reg.props(*t)), _ => None }; v = promise::of_creation(c, base.as_ref()); }
        v.extend(promise::implied(c)); v.extend(promise::safety(c)); v.extend(promise::looks(c, &reading));
        (v, reading)
    }

    /// Measure every promise of one creation. `parts` are things it names (registered first), `paid` is the
    /// draft that was paid for when `c` is a richer version of it.
    fn measure(&mut self, c: &Creation, parts: &[Creation], promises: &[Promise], colours: &[u32], paid: Option<&Creation>, skip_wild: Option<&[Verdict]>) -> Vec<Verdict> {
        let reg = self.reg.clone();
        let mut out: Vec<Option<Verdict>> = promises.iter().map(|p| match &p.check { Check::Look(f) => Some(look_check::check(c, *f, colours, &reg)), ch => promise::holds(ch, c, &reg) }).collect();
        if let Creation::Building(d) = c {
            let facets = checks::trial_building(&reg, &self.laws, d);
            for (i, p) in promises.iter().enumerate() { if let Check::Works(f) = &p.check { out[i] = facets.iter().find(|x| x.0 == *f).map(|x| x.1.clone()); } }
            return out.into_iter().map(|v| v.unwrap_or(Verdict::Untested)).collect();
        }
        // the behaviour trial, on the eager copy
        let eager = repair::eager(c);
        let needs = checks::Needs::of(&eager, promises);
        // the wild run goes on beside it, on a thread of its own
        let risky: Vec<usize> = promises.iter().enumerate().filter(|(_, p)| matches!(p.check, Check::Safe(_))).map(|x| x.0).collect();
        let base = if risky.is_empty() || skip_wild.is_some() { None } else { Some(self.base()) };
        let with: Vec<Creation> = if base.is_some() { parts.iter().cloned().chain(std::iter::once(repair::brisk(c))).collect() } else { vec![] };
        self.denied.clear();
        let (laws, ticks) = (&self.laws, self.wild_ticks);
        let (mut lab, facts, got) = std::thread::scope(|s| {
            let beside = base.is_some().then(|| s.spawn(|| checks::wild(&reg, laws, &with, ticks)));
            let mut lab = arena::Lab::new(&reg, laws);
            for p in parts { lab.register(p); }
            let facts = if lab.register(&eager).is_some() { checks::tour(&mut lab, &eager, &needs) } else { checks::Facts::default() };
            // a trial that falls over counts as one that did not hold together
            let got = beside.map(|h| h.join().unwrap_or_default());
            (lab, facts, got)
        });
        for (i, p) in promises.iter().enumerate() {
            match &p.check {
                Check::Deed(d) if out[i].is_none() => out[i] = Some(if facts.ran { checks::judge_deed(&lab, d, c).0 } else { Verdict::Broken("it could not be set down".into()) }),
                Check::Works(f) => out[i] = Some(checks::judge_facet(*f, &facts, c)),
                // properties with something to show for themselves are looked at, not only read
                Check::Prop(Prop::Glow, promise::Want::AtLeast(_)) if matches!(c, Creation::Block(_)) && out[i].as_ref().is_some_and(|v| v.kept()) && facts.ran && facts.night_light < 3 => out[i] = Some(Verdict::Broken(format!("it gives almost no light at night ({})", facts.night_light))),
                Check::Prop(Prop::Flying, promise::Want::AtLeast(_)) if matches!(c, Creation::Species(_)) && out[i].as_ref().is_some_and(|v| v.kept()) && facts.ran && facts.air < 5 => out[i] = Some(Verdict::Broken("it never left the ground".into())),
                _ => {}
            }
        }
        self.denied = std::mem::take(&mut lab.denied);
        // the wild run, against an undisturbed one
        if let (Some(got), Some(base)) = (got, base) { for i in risky { if let Check::Safe(r) = &promises[i].check { out[i] = Some(checks::judge_risk(*r, c, &got, &base, paid, &reg)); } } }
        else if let Some(old) = skip_wild { for i in &risky { out[*i] = old.get(*i).cloned(); } }
        out.into_iter().map(|v| v.unwrap_or(Verdict::Untested)).collect()
    }

    /// The whole gate for one draft: validate, measure, mend what failed, measure again, say what is left.
    pub fn prove(&mut self, words: &str, draft: &Creation, parts: &[Creation], paid: Option<&Creation>) -> Proof {
        let t0 = std::time::Instant::now();
        let reg = with_parts(&self.reg, parts);
        let mut c = draft.clone();
        if let Err(e) = validate::creation(&mut c, &reg) { return Proof { creation: c, rows: vec![], repairs: vec![], unknown: vec![], score: -10_000, refused: Some(format!("its plan is not sound ({})", e.0)), ms: 0.0, trials: 0, denied: vec![] }; }
        let (promises, reading) = self.promises(words, &c);
        let colours = reading.colours.clone();
        let first = self.measure(&c, parts, &promises, &colours, paid, None);
        let mut now = first.clone(); let mut repairs: Vec<String> = Vec::new(); let mut trials = 1;
        let mut tries: Vec<u8> = vec![0; promises.len()];
        for round in 0..4u8 {
            if !now.iter().any(|v| v.broken()) { break; }
            let mut changed = false; let mut rules_changed = false; let before = c.clone();
            for (i, p) in promises.iter().enumerate() {
                let Verdict::Broken(_) = &now[i] else { continue };
                let note = match &p.check {
                    Check::Look(f) => repair::fix_look(&mut c, *f, &colours, &reg),
                    Check::Deed(d) => { let miss = if d.not { repair::Miss::Forbidden } else if repair::rules_for(&c, d).is_empty() { repair::Miss::NoRule } else { repair::Miss::Silent }; let n = repair::fix_deed(&mut c, d, miss, tries[i], &reg); tries[i] += 1; n }
                    Check::Works(f) => if tries[i] == 0 { tries[i] = 1; repair::fix_facet(&mut c, *f, &reg) } else { None },
                    Check::Safe(r) => { let n = if tries[i] < 3 { repair::fix_risk(&mut c, *r, tries[i], &reg) } else { None }; tries[i] += 1; n }
                    ch => if tries[i] == 0 { tries[i] = 1; repair::fix_static(&mut c, ch, &reg) } else { None },
                };
                if let Some(n) = note { changed = true; if !n.is_empty() && !repairs.contains(&n) { repairs.push(n); } }
            }
            if !changed || c == before { break; }
            if validate::creation(&mut c, &reg).is_err() { c = before; break; }
            if let Some(p) = paid { ws_create::worth::clamp_to(&mut c, ws_create::worth::of_creation(p, &reg), &reg); }
            rules_changed |= make::rules(&c) != make::rules(&before) || make::props(&c) != make::props(&before) || matches!(c, Creation::Building(_));
            // looks alone need no second trial
            if !rules_changed { for (i, p) in promises.iter().enumerate() { now[i] = match &p.check { Check::Look(f) => look_check::check(&c, *f, &colours, &reg), ch => promise::holds(ch, &c, &reg).unwrap_or_else(|| now[i].clone()) }; } continue; }
            let risk_broken = promises.iter().zip(&now).any(|(p, v)| matches!(p.check, Check::Safe(_)) && v.broken());
            let last = round == 3;
            let old = now.clone();
            now = self.measure(&c, parts, &promises, &colours, paid, if risk_broken || last || round == 0 { None } else { Some(&old) });
            trials += 1;
        }
        // one more wild run if the last mending touched the rules after safety was judged
        // a thing that still harms the valley is stripped of what does the harm, and if that is not enough, kept out
        let mut refused = None;
        if promises.iter().zip(&now).any(|(p, v)| matches!(p.check, Check::Safe(_)) && v.broken()) {
            let before = c.clone();
            defang(&mut c);
            if c != before && validate::creation(&mut c, &reg).is_ok() { repairs.push("what did the harm was taken out of it".into()); now = self.measure(&c, parts, &promises, &colours, paid, None); trials += 1; }
            // still trouble: it keeps its looks and its name and loses its tricks. Something always comes of the words.
            if promises.iter().zip(&now).any(|(p, v)| matches!(p.check, Check::Safe(_)) && v.broken()) && let Some(r) = make::rules_mut(&mut c) && !r.is_empty() { r.clear(); if matches!(c, Creation::Spell(_)) { let _ = repair::fix_facet(&mut c, promise::Facet::Casts, &reg); } let _ = validate::creation(&mut c, &reg); repairs.push("its tricks were taken away: the valley could not live beside them".into()); now = self.measure(&c, parts, &promises, &colours, paid, None); trials += 1; }
            if let Some((p, Verdict::Broken(why))) = promises.iter().zip(&now).find(|(p, v)| matches!(p.check, Check::Safe(promise::Risk::Houses | promise::Risk::FoodWeb | promise::Risk::Stops | promise::Risk::Budget)) && v.broken()) { refused = Some(format!("it would not \"{}\" ({why})", p.text)); }
        }
        let rows: Vec<Row> = promises.into_iter().zip(first).zip(now).map(|((promise, first), verdict)| Row { promise, first, verdict }).collect();
        let score = repair::score(&rows.iter().map(|r| (r.promise.src, r.verdict.clone())).collect::<Vec<_>>(), repairs.len()) - if refused.is_some() { 5000 } else { 0 };
        Proof { creation: c, rows, repairs, unknown: reading.unknown, score, refused, ms: t0.elapsed().as_secs_f32() * 1000.0, trials, denied: std::mem::take(&mut self.denied) }
    }

    /// Would this law be safe to let loose? Enacted in a pocket valley and compared with an undisturbed one.
    pub fn prove_law(&mut self, law: &Law) -> Result<Law, String> {
        let mut l = law.clone();
        validate::law(&mut l, &self.reg).map_err(|e| format!("it is not a sound law ({})", e.0))?;
        l.status = LawStatus::Active; l.scope = LawScope::World;
        let base = self.base();
        let mut laws = self.laws.clone(); laws.push(l.clone());
        let got = checks::wild(&self.reg, &laws, &[], self.wild_ticks);
        if !got.ran { return Err("the trial ground could not hold it".into()); }
        if got.house * 100 < base.house * 97 { return Err(format!("{} blocks of a hut were gone", base.house.saturating_sub(got.house))); }
        if got.prey + 2 < base.prey && got.prey * 3 < base.prey * 2 { return Err(format!("only {} of {} animals were left", got.prey, base.prey)); }
        if got.dropped > base.dropped || got.peak_evals > limits::RULE_EVALS_PER_TICK / 2 || got.ents > base.ents + 40 { return Err("the valley could not keep up with it".into()); }
        Ok(l)
    }
}

/// This world with the other pieces of a mod in it: a rule that names one of them is sound there, and only there.
pub(crate) fn with_parts(reg: &Arc<Registry>, parts: &[Creation]) -> Arc<Registry> {
    if parts.is_empty() { return reg.clone(); }
    let mut r = Registry::clone(reg); for p in parts { r.insert(p.clone(), true); } r.rebuild(&[]); Arc::new(r)
}
/// A rule that harms, and that no promise accounts for.
fn uncalled(r: &Rule, asked: &[Promise]) -> bool {
    use ws_create::acts::Act::*;
    let Some(d) = promise::deed_of(r) else { return false };
    if !matches!(d.act, Explode | Ignite | Shock | Poison | Harm | Freeze | Break | Corrode | Wither | Storm | Launch | Teleport | Steal | Thorn | Hunt) { return false; }
    !asked.iter().any(|p| match &p.check { Check::Deed(x) => !x.not && (repair::same_act(x.act, d.act) || x.alt.iter().any(|a| repair::same_act(*a, d.act))), Check::Prop(k, promise::Want::AtLeast(_) | promise::Want::About(_)) => matches!((k, d.act), (Prop::Aggressive | Prop::Dread, _) | (Prop::Heat | Prop::Flammable, Ignite) | (Prop::Cold, Freeze) | (Prop::Charged, Shock) | (Prop::Toxic, Poison) | (Prop::Explosive, Explode) | (Prop::Sharp, Harm | Thorn)), _ => false })
}
/// Take out of a thing whatever can wreck blocks or multiply, as a last resort.
fn defang(c: &mut Creation) {
    if let Some(p) = make::props_mut(c) { for k in [Prop::Explosive, Prop::Corrosive, Prop::Spread, Prop::Breeds] { p.set(k, 0); } p.set(Prop::Heat, p.get(Prop::Heat).min(30)); p.set(Prop::Aggressive, p.get(Prop::Aggressive).min(20)); p.set(Prop::Toxic, p.get(Prop::Toxic).min(15)); }
    if let Some(r) = make::rules_mut(c) { r.retain(|r| !r.effects.iter().any(|e| matches!(e, Effect::Explode { .. } | Effect::Break { .. } | Effect::Spread { .. } | Effect::Spawn { .. } | Effect::SetBlock { .. } | Effect::SetFlag { flag: Flag::Burning, on: true, .. } | Effect::Weather { .. }))); }
    if let Creation::Species(d) = c { d.damage = d.damage.min(4); }
}

/// What the built-in imagination makes of a sentence: the thing, what it invents on the way, further things the
/// sentence names ("... plus a red key") and the laws it asks for.
pub struct Drafted { pub main: Creation, pub main_words: String, pub parts: Vec<Creation>, pub more: Vec<(String, Creation)>, pub laws: Vec<(String, Option<Law>)>, pub notes: Vec<String> }
pub fn draft(words: &str, reg: &Registry) -> Result<Drafted, String> {
    let pieces = promise::pieces(words);
    let mut it = pieces.iter().filter(|p| !p.starts_with("law:"));
    let first = it.next().cloned().unwrap_or_else(|| words.to_string());
    let (m, parts) = ws_create::describe_parts(&first, reg)?;
    let mut d = Drafted { main: m.creation, main_words: first, parts: parts.into_iter().take(4).map(|p| p.creation).collect(), more: vec![], laws: vec![], notes: m.notes };
    let mut r2: Option<Registry> = None;
    for p in it.take(4) {
        let reg_now: &Registry = r2.as_ref().unwrap_or(reg);
        if let Ok(x) = ws_create::describe(p, reg_now) { if x.creation.thing() != d.main.thing() && !d.more.iter().any(|m| m.1.thing() == x.creation.thing()) { let mut r = r2.take().unwrap_or_else(|| reg.clone()); r.insert(x.creation.clone(), true); r.rebuild(&[]); r2 = Some(r); d.more.push((p.clone(), x.creation)); } }
    }
    for p in pieces.iter().filter_map(|p| p.strip_prefix("law:")) { d.laws.push((p.to_string(), ws_create::truth_to_law(p, reg))); }
    Ok(d)
}

/// The outcome of a whole ask: the chosen draft, proven, with everything that comes with it.
pub struct Outcome { pub id: u32, pub main: Proof, pub extras: Vec<Proof>, pub laws: Vec<Law>, pub notes: Vec<String>, pub ms: f32, pub drafts: u8 }
impl Outcome {
    pub fn score(&self) -> i32 { self.main.score + self.extras.iter().map(|e| e.score / 4).sum::<i32>() }
    /// The result as the one thing the real world accepts: a command, to be logged like any other.
    pub fn command(&self) -> Command { Command::Ai(Box::new(self.reply())) }
    pub fn reply(&self) -> AiReply {
        let mut note = self.main.page();
        for e in &self.extras { note.push_str(&format!("! With it: {}.\n", e.creation.name())); for n in e.notes().into_iter().take(2) { note.push_str(&format!("! {}: {n}\n", e.creation.name())); } }
        for l in &self.laws { note.push_str(&format!("! A law comes with it: {}.\n", l.name)); }
        for n in &self.notes { note.push_str("! "); note.push_str(n); note.push('\n'); }
        if note.len() > 3800 { let mut cut = 3800; while !note.is_char_boundary(cut) { cut -= 1; } note.truncate(cut); }
        let mut draft: Vec<Creation> = vec![self.main.creation.clone()];
        draft.extend(self.extras.iter().filter(|e| e.refused.is_none()).map(|e| e.creation.clone()));
        AiReply::Pack { id: self.id, drafts: if self.main.refused.is_some() { vec![] } else { vec![draft] }, laws: self.laws.clone(), note }
    }
}

impl Ground {
    /// Built-in imagination, proven: what `Command::Describe` should become.
    pub fn gate_words(&mut self, id: u32, words: &str, sim_draft: Option<&Creation>) -> Result<Outcome, String> {
        let t0 = std::time::Instant::now();
        let reg = self.reg.clone();
        let mut d = draft(words, &reg)?;
        // the forming job already holds a draft (shrunk to what was paid, perhaps): that one is the thing on trial
        let paid = sim_draft.cloned();
        if let Some(s) = sim_draft && std::mem::discriminant(s) == std::mem::discriminant(&d.main) { d.main = s.clone(); }
        let mut notes = Vec::new();
        let main = self.prove(&d.main_words, &d.main, &d.parts, paid.as_ref());
        let mut extras: Vec<Proof> = Vec::new();
        for p in &d.parts { extras.push(self.prove("", p, &[], None)); }
        for (w, c) in &d.more { extras.push(self.prove(w, c, &[], None)); }
        let mut laws = Vec::new();
        for (text, l) in d.laws { match l { Some(l) => match self.prove_law(&l) { Ok(l) => laws.push(l), Err(why) => notes.push(format!("The law \"{text}\" was left out: {why}.")) }, None => notes.push(format!("I could not make a law of \"{text}\".")) } }
        Ok(Outcome { id, main, extras, laws, notes, ms: t0.elapsed().as_secs_f32() * 1000.0, drafts: 1 })
    }
    /// Drafts that came without the game's own imagination: an AI pack (up to three drafts of several creations
    /// plus laws), a fusion, a Director species, an import. Each is proven; the best scoring draft wins.
    pub fn gate_drafts(&mut self, id: u32, words: &str, drafts: &[Vec<Creation>], laws: &[Law], paid: Option<&Creation>) -> Option<Outcome> {
        let t0 = std::time::Instant::now();
        let mut best: Option<Outcome> = None; let mut n = 0u8;
        for d in drafts.iter().take(3) {
            let Some(main_ix) = (match paid { Some(p) => d.iter().position(|c| std::mem::discriminant(c) == std::mem::discriminant(p)), None => if d.is_empty() { None } else { Some(0) } }) else { continue };
            n += 1;
            let mut main_c = d[main_ix].clone();
            if let Some(p) = paid { rekey(&mut main_c, p); }
            // what the draft in play already does for a promise, a richer one must not lose
            if !words.trim().is_empty() && let Some(p) = paid { for q in promise::read(words, main_c.thing().kind, &self.reg).promises { if let Check::Deed(x) = &q.check && !x.not && repair::rules_for(&main_c, x).is_empty() { for i in repair::rules_for(p, x) { let r = make::rules(p)[i].clone(); if let Some(v) = make::rules_mut(&mut main_c) { if v.len() >= limits::RULES_PER_DEF { v.pop(); } v.insert(0, r); } } } } }
            // nobody asked for it to blow up: dangerous habits a model added on its own are left out
            if !words.trim().is_empty() && let Some(p) = paid { let asked = promise::read(words, main_c.thing().kind, &self.reg).promises; let had = make::rules(p).to_vec(); if let Some(r) = make::rules_mut(&mut main_c) { r.retain(|r| had.contains(r) || !uncalled(r, &asked)); } }
            let others: Vec<Creation> = d.iter().enumerate().filter(|(i, c)| *i != main_ix && c.thing() != main_c.thing() && !self.reg.exists(c.thing())).map(|x| x.1.clone()).take(5).collect();
            if let Some(p) = paid { let reg = with_parts(&self.reg, &others); ws_create::worth::clamp_to(&mut main_c, ws_create::worth::of_creation(p, &reg), &reg); }
            let main = self.prove(words, &main_c, &others, paid);
            let extras: Vec<Proof> = others.iter().map(|c| self.prove("", c, &[], None)).collect();
            let o = Outcome { id, main, extras, laws: vec![], notes: vec![], ms: 0.0, drafts: 0 };
            if best.as_ref().is_none_or(|b| o.score() > b.score()) { best = Some(o); }
        }
        let mut o = best?;
        for l in laws.iter().take(2) { match self.prove_law(l) { Ok(l) => o.laws.push(l), Err(why) => o.notes.push(format!("The law \"{}\" was left out: {why}.", l.name)) } }
        o.ms = t0.elapsed().as_secs_f32() * 1000.0; o.drafts = n;
        Some(o)
    }
    /// A change in words to something that exists: applied, then through the gate like anything new.
    pub fn gate_tweak(&mut self, id: u32, current: &Creation, words: &str) -> Outcome {
        let t0 = std::time::Instant::now();
        let reg = self.reg.clone();
        let tw = repair::tweak::tweak(current, words, &reg);
        // on trial: what the tweak promised, plus everything any such thing must manage
        let mut c = tw.creation.clone();
        let _ = validate::creation(&mut c, &reg);
        ws_create::worth::clamp_to(&mut c, grown(ws_create::worth::of_creation(current, &reg)), &reg);
        let mut main = self.prove("", &c, &[], None);
        // judge the tweak's own promises on the proven result
        let lab_rows: Vec<Row> = tw.promises.iter().map(|p| { let v = promise::holds(&p.check, &main.creation, &reg).unwrap_or(Verdict::Kept); Row { promise: p.clone(), first: v.clone(), verdict: v } }).collect();
        main.rows.retain(|r| !r.promise.asked() || !lab_rows.iter().any(|l| l.promise.text == r.promise.text));
        let mut rows = lab_rows; rows.append(&mut main.rows); main.rows = rows;
        main.unknown = tw.unknown;
        Outcome { id, main, extras: vec![], laws: vec![], notes: tw.notes, ms: t0.elapsed().as_secs_f32() * 1000.0, drafts: 1 }
    }
}
fn grown(w: ws_create::worth::Worth) -> ws_create::worth::Worth { ws_create::worth::Worth { total: w.total + w.total / 4 + 40, value: w.value + w.value / 4 + 20, hard: w.hard.max(ws_create::worth::FREE_HARD) + 10 } }
/// A richer draft keeps the identity of the one it replaces.
pub(crate) fn rekey(c: &mut Creation, like: &Creation) {
    match (c, like) { (Creation::Block(d), Creation::Block(o)) => { d.key = o.key; d.origin = o.origin.clone(); } (Creation::Item(d), Creation::Item(o)) => { d.key = o.key; d.origin = o.origin.clone(); } (Creation::Species(d), Creation::Species(o)) => { d.key = o.key; d.origin = o.origin.clone(); } (Creation::Spell(d), Creation::Spell(o)) => { d.key = o.key; d.origin = o.origin.clone(); } (Creation::Building(d), Creation::Building(o)) => { d.key = o.key; d.origin = o.origin.clone(); } _ => {} }
}
