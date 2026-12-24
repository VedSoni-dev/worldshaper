//! The part of the Proving Ground that lives inside the simulation: the making page (promises inked one by one),
//! versions of things that were tweaked, and what waits for a proof. Deterministic: proofs arrive only as
//! `Command::Ai(AiReply::Pack)`, so a replay of the command log gives the same world without proving anything again.
use crate::{inventory, ops, world::World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ws_create::{look_check, make, promise::{self, Check, Verdict}, repair};
use ws_types::*;

/// Ids of requests that are not forming jobs (tweaks, imports, Director species) carry this bit.
pub const MINE: u32 = 0x4000_0000;
/// Ticks between two promises being inked on the page.
pub const INK_EVERY: u64 = 4;
/// Ticks the finished page stays up.
pub const PAGE_STAYS: u64 = 160;
/// Earlier versions kept per thing, and things with versions.
pub const VERSIONS: usize = 8;
pub const VERSIONED_THINGS: usize = 96;
/// Ticks a tweak, import or Director species waits for its proof before the quick check is used instead.
pub const PENDING_WAIT: u64 = 100;
/// Makings remembered for a richer draft that comes late, and for how long.
pub const RECENT: usize = 8;
pub const LATE_WAIT: u64 = 2400;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Page { id: u32, name: String, words: String, key: Thing, rows: Vec<(String, Option<bool>)>, /** verdicts not yet inked */ ink: Vec<(String, Option<bool>)>, notes: Vec<String>, later: Vec<String>, next_ink: u64, proven: bool, done: bool, thing: Option<Thing>, until: u64 }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
enum Waiting { Tweak, Import, Director }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Pending { id: u32, what: Waiting, creation: Creation, words: String, at: u64 }

/// Saved with the world (blob `proving`) and hashed with it.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct ProvingState {
    /// A `Prover` is listening to this world's `RenderEvent::Ai` requests. Set by whoever runs the world; without
    /// it everything gets the quick check (properties, parts, colours, looks) inside the tick and no trial.
    #[serde(skip)] pub live: bool,
    page: Option<Page>, versions: BTreeMap<Thing, Vec<Creation>>, pending: Vec<Pending>, laws: Vec<(u32, Thing, Vec<Law>)>, /** forming jobs whose trial has not come back */ asked: Vec<u32>, /** makings that formed lately: a richer draft may still arrive for them */ recent: Vec<(u32, Thing, u64)>, serial: u32,
    /// Running totals: proofs that came back, things kept out.
    pub proven: u32, pub refused: u32,
}
impl ProvingState {
    pub fn save(&self) -> Vec<u8> { postcard::to_allocvec(self).unwrap_or_default() }
    /// A broken blob gives a fresh state; sizes are clamped.
    pub fn load(bytes: &[u8]) -> ProvingState {
        let mut s: ProvingState = postcard::from_bytes(bytes).unwrap_or_default();
        while s.versions.len() > VERSIONED_THINGS { let Some(k) = s.versions.keys().next().copied() else { break }; s.versions.remove(&k); }
        for v in s.versions.values_mut() { let n = v.len(); if n > VERSIONS { v.drain(..n - VERSIONS); } }
        s.pending.truncate(16); s.laws.truncate(8); s.asked.truncate(8); s.recent.truncate(RECENT);
        if let Some(p) = &mut s.page { p.rows.truncate(24); p.ink.truncate(24); p.notes.truncate(12); p.later.truncate(12); }
        s
    }
    /// Earlier versions kept of a thing.
    pub fn versions_of(&self, t: Thing) -> usize { self.versions.get(&t).map(|v| v.len()).unwrap_or(0) }
    pub fn waiting(&self) -> usize { self.pending.len() + self.asked.len() }
    pub(crate) fn idle(&self) -> bool { self.page.is_none() && self.pending.is_empty() && self.laws.is_empty() && self.asked.is_empty() }
    fn next_id(&mut self) -> u32 { self.serial = self.serial.wrapping_add(1) & 0x3FFF_FFFF; MINE | self.serial.max(1) }
}

/// The page text that travels in `AiReply::Pack::note`: `+ kept`, `- not kept | why`, `? untested`, `! note`.
fn read_page(note: &str) -> (Vec<(String, Option<bool>)>, Vec<String>) {
    let (mut rows, mut notes) = (Vec::new(), Vec::new());
    for line in note.lines().take(40) {
        let line = ws_types::text::clean(line, 200);
        let Some((mark, rest)) = line.split_once(' ') else { continue };
        let text = rest.split(" | ").next().unwrap_or("").trim().to_string(); if text.is_empty() { continue; }
        match mark { "+" => rows.push((text, Some(true))), "-" => rows.push((text, Some(false))), "?" => rows.push((text, None)), "!" => notes.push(rest.trim().to_string()), _ => {} }
    }
    rows.truncate(24); notes.truncate(12);
    (rows, notes)
}

/// The quick check: what can be judged and mended without a world. Used inside the tick when no `Prover` listens,
/// and as the floor under everything else.
pub fn quick(c: &Creation, words: &str, looks: bool, reg: &Registry) -> (Creation, Vec<(String, Option<bool>)>, Vec<String>) {
    let mut c = c.clone();
    let reading = if words.trim().is_empty() { promise::Reading::default() } else { promise::read(words, c.thing().kind, reg) };
    let mut promises = reading.promises.clone();
    if promises.is_empty() { promises = promise::of_creation(&c, None); }
    if looks { promises.extend(promise::looks(&c, &reading)); }
    let mut notes = Vec::new(); let before = c.clone();
    for p in &promises {
        let v = match &p.check { Check::Look(f) => Some(look_check::check(&c, *f, &reading.colours, reg)), ch => promise::holds(ch, &c, reg) };
        if let Some(Verdict::Broken(_)) = v { let _ = match &p.check { Check::Look(f) => repair::fix_look(&mut c, *f, &reading.colours, reg), ch => repair::fix_static(&mut c, ch, reg) }; }
    }
    if c != before && validate::creation(&mut c, reg).is_err() { c = before; }
    let rows = promises.iter().filter(|p| p.asked()).map(|p| (p.text.clone(), promise::holds(&p.check, &c, reg).and_then(|v| match v { Verdict::Kept => Some(true), Verdict::Broken(_) => Some(false), Verdict::Untested => None }))).collect();
    if !reading.unknown.is_empty() { notes.push(format!("I did not understand: {}.", reading.unknown.join(", "))); }
    (c, rows, notes)
}

fn player_made(w: &World, t: Thing) -> Option<Creation> { w.creations.iter().find(|c| c.1.thing() == t).map(|c| c.1.clone()).filter(|c| !matches!(make::origin(c), Origin::Core | Origin::Director | Origin::Magic)) }
fn page_for(id: u32, c: &Creation, words: &str, rows: Vec<(String, Option<bool>)>) -> Page { Page { id, name: c.name().to_string(), words: words.to_string(), key: c.thing(), rows, ..Default::default() } }

/// What the lead calls (docs/build/proving.md "Hooks"). Every function takes the state beside the world, the way
/// `mind`, `magic` and `law` are passed: `let mut st = std::mem::take(&mut w.proving); hook::x(w, &mut st, ..); w.proving = st;`.
pub mod hook {
    use super::*;

    /// After `begin_forming` pushed job `id` (fusing and describing both come through it): open the page, and
    /// ask the proving ground for a trial. With no `Prover` listening the quick check has to do, here and now.
    pub fn forming(w: &mut World, st: &mut ProvingState, id: u32) {
        let reg = w.reg.clone(); let live = st.live; let tick = w.tick;
        let Some(j) = w.forming.iter_mut().find(|j| j.id == id) else { return };
        if j.known { return; }
        let words = if j.how == Verb::Describe { j.words.clone() } else { String::new() };
        let mut page = page_for(id, &j.creation, &j.words, Vec::new());
        if live {
            // reading the promises is all the tick pays for; checking and mending happen on the worker
            let asked = if words.is_empty() { promise::of_creation(&j.creation, None) } else { promise::read(&words, j.creation.thing().kind, &reg).promises };
            page.rows = asked.into_iter().filter(|p| p.asked()).map(|p| (p.text, None)).collect();
            w.render.push(RenderEvent::Ai(Box::new(AiRequest::Enrich { id, words, draft: Box::new(j.creation.clone()) })));
            j.waiting_ai = true;
            st.asked.push(id); if st.asked.len() > 8 { st.asked.remove(0); }
        } else {
            let (c, rows, notes) = quick(&j.creation, &words, true, &reg);
            j.creation = c;
            page.rows = rows.iter().map(|r| (r.0.clone(), None)).collect();
            page.ink = rows; page.later = notes; page.proven = true; page.next_ink = tick + INK_EVERY;
        }
        st.page = Some(page);
        w.hud_dirty = true;
    }

    /// First thing in `Command::Ai`: true = the reply was dealt with here.
    pub fn reply(w: &mut World, st: &mut ProvingState, r: &AiReply) -> bool {
        let reg = w.reg.clone();
        match r {
            // an unproven answer for a job that waits for its trial does not get to end the wait
            AiReply::Failed { id } => st.asked.contains(id),
            // with nobody proving, an AI's draft still gets the quick check before it may form
            AiReply::Enriched { id, creation } => {
                if st.live { return true; }
                let Some(j) = w.forming.iter().find(|j| j.id == *id && j.waiting_ai) else { return true };
                let words = if j.how == Verb::Describe { j.words.clone() } else { String::new() };
                let (c, rows, notes) = quick(creation, &words, true, &reg);
                if let Some(p) = st.page.as_mut().filter(|p| p.id == *id) { p.rows = rows.iter().map(|r| (r.0.clone(), None)).collect(); p.ink = rows; p.later = notes; p.next_ink = w.tick + 1; }
                ops::enrich_forming(w, *id, Some(c));
                true
            }
            AiReply::Pack { id, drafts, laws, note } => {
                let (rows, notes) = read_page(note);
                if id & MINE != 0 { return answered(w, st, *id, drafts.first().and_then(|d| d.first()), rows, notes); }
                let Some(ix) = w.forming.iter().position(|j| j.id == *id) else { late(w, st, *id, drafts.first(), laws, rows, notes); return true };
                let first = st.asked.iter().position(|a| a == id).map(|i| st.asked.remove(i)).is_some();
                st.proven += 1;
                if let Some(p) = st.page.as_mut().filter(|p| p.id == *id) { if !first { p.rows.clear(); } p.ink = rows; p.later = notes.clone(); p.notes.clear(); p.proven = true; p.next_ink = w.tick + 1; }
                let Some(draft) = drafts.first().filter(|d| !d.is_empty()) else {
                    if !first { return true; }
                    // kept out: everything offered comes back
                    st.refused += 1;
                    let j = w.forming.remove(ix);
                    for s in j.inputs { w.give_stack(s); }
                    crate::gifts::refund(w, j.wonder);
                    w.fx(j.at.center(), sym!("fizzle"), j.color, 12); w.sound(j.at.center(), sym!("deny"), 0.7, 0.8);
                    let line = notes.first().cloned().unwrap_or_else(|| "It would not hold together.".into());
                    w.toast(j.creation.name(), &line, sym!("page"));
                    if let Some(p) = st.page.as_mut().filter(|p| p.id == *id) { p.done = true; p.until = w.tick + PAGE_STAYS; }
                    w.hud_dirty = true; return true;
                };
                let j = &mut w.forming[ix];
                let main = draft.iter().find(|c| std::mem::discriminant(*c) == std::mem::discriminant(&j.creation)).cloned();
                let key = j.creation.thing();
                add_parts(&mut j.parts, draft, main.as_ref().map(|m| m.thing()), key, &reg);
                j.waiting_ai = true;
                ops::enrich_forming(w, *id, main);
                keep_laws(st, *id, key, laws);
                w.hud_dirty = true; true
            }
            _ => false,
        }
    }
    /// The other pieces of a mod: new things only, sound ones only. A proven version of a part replaces the draft of it.
    fn add_parts(parts: &mut Vec<Creation>, draft: &[Creation], main: Option<Thing>, key: Thing, reg: &Registry) {
        for c in draft.iter().filter(|c| c.thing() != key && Some(c.thing()) != main) {
            let mut c = c.clone(); if reg.exists(c.thing()) { continue; }
            match parts.iter_mut().find(|p| p.thing() == c.thing()) { Some(p) => *p = c, None => if parts.len() < 6 && validate::creation(&mut c, reg).is_ok() { parts.push(c); } }
        }
    }
    fn keep_laws(st: &mut ProvingState, id: u32, key: Thing, laws: &[Law]) { if !laws.is_empty() { st.laws.retain(|l| l.0 != id); if st.laws.len() < 8 { st.laws.push((id, key, laws.iter().take(2).cloned().collect())); } } }
    /// A richer, proven draft that came after the thing had formed: it becomes the next version of it, the first
    /// one a tap away. Not when the player has changed it in the meantime, and never worth more than was paid.
    fn late(w: &mut World, st: &mut ProvingState, id: u32, draft: Option<&Vec<Creation>>, laws: &[Law], rows: Vec<(String, Option<bool>)>, notes: Vec<String>) {
        let Some((_, thing, _)) = st.recent.iter().find(|r| r.0 == id && w.tick <= r.2 + LATE_WAIT).copied() else { return };
        let Some(old) = player_made(w, thing) else { return };
        if st.versions_of(thing) > 0 || w.retired.contains(&thing) { return; }
        let Some(draft) = draft else { return };
        let Some(mut c) = draft.iter().find(|c| std::mem::discriminant(*c) == std::mem::discriminant(&old)).cloned() else { return };
        let main = c.thing();
        let reg = w.reg.clone(); let mut parts = Vec::new(); add_parts(&mut parts, draft, Some(main), thing, &reg);
        crate::proving::rekey(&mut c, &old);
        for p in parts { let o = make::origin(&old).clone(); ops::register(w, p, o); }
        crate::gifts::enrich_cap(w, &old, &mut c);
        if validate::creation(&mut c, &w.reg).is_err() || c == old { return; }
        st.proven += 1;
        let mut page = page_for(id, &c, "", Vec::new()); page.ink = rows; page.later = notes; page.proven = true; page.next_ink = w.tick + 1;
        st.page = Some(page);
        new_version(w, st, old, c);
        keep_laws(st, id, thing, laws);
    }

    /// `Command::Tweak { thing, words }`: change something you made, in words. It goes through the gate again.
    pub fn tweak(w: &mut World, st: &mut ProvingState, thing: Thing, words: &str) {
        let words = ws_types::text::clean(words, limits::DESCRIBE_LEN); if words.is_empty() || w.player.dead { return; }
        let Some(cur) = player_made(w, thing) else { inventory::deny(w, "You can only change what was made here."); return };
        if w.settings.mode != GameMode::Creative { for (g, need) in ops::making_needs(&cur, false) { if need > 0 && crate::gifts::level(w, g) < need { ops::refuse(w, g, need); return; } } }
        if st.pending.iter().any(|p| p.what == Waiting::Tweak && p.creation.thing() == thing) { inventory::deny(w, "It is still changing."); return; }
        if st.live && st.pending.len() < 8 {
            let id = st.next_id();
            w.render.push(RenderEvent::Ai(Box::new(AiRequest::Enrich { id, words: format!("tweak:{words}"), draft: Box::new(cur.clone()) })));
            st.pending.push(Pending { id, what: Waiting::Tweak, creation: cur.clone(), words: words.clone(), at: w.tick });
            st.page = Some(page_for(id, &cur, &words, vec![]));
            let at = w.player.eye_pos() + w.player.look() * 2.0;
            w.render.push(RenderEvent::Forming { at, size: 0.6, kind: thing.kind, ticks: 20, color: make::look(&cur).base });
            w.hud_dirty = true; return;
        }
        let (c, rows, notes) = tweak_now(&cur, &words, &w.reg);
        let mut page = page_for(0, &c, &words, rows.iter().map(|r| (r.0.clone(), None)).collect());
        page.ink = rows; page.later = notes; page.proven = true; page.next_ink = w.tick + 1;
        st.page = Some(page);
        new_version(w, st, cur, c);
    }
    /// `Command::Untweak { thing }`: one tap back.
    pub fn untweak(w: &mut World, st: &mut ProvingState, thing: Thing) {
        let Some(prev) = st.versions.get_mut(&thing).and_then(|v| v.pop()) else { inventory::deny(w, "There is nothing earlier to go back to."); return };
        if st.versions.get(&thing).is_some_and(|v| v.is_empty()) { st.versions.remove(&thing); }
        let origin = make::origin(&prev).clone(); let name = prev.name().to_string();
        if ops::register(w, prev, origin).is_some() { w.toast(&name, "Back to how it was.", sym!("page")); let at = BlockPos::from_vec(w.player.pos); w.emit(at, EntityId::PLAYER, EventKind::CreationStage { thing, stage: st.versions_of(thing).min(255) as u8 }); w.hud_dirty = true; }
    }

    /// `Command::Import(c)`: quick check at once, then its trial; it is registered when the proof comes back.
    pub fn import(w: &mut World, st: &mut ProvingState, c: &Creation) {
        let mut c = c.clone(); if validate::creation(&mut c, &w.reg).is_err() { inventory::deny(w, "That creation does not fit this world."); return; }
        let (c2, _, _) = quick(&c, "", true, &w.reg);
        if !st.live || st.pending.len() >= 8 { finish_import(w, c2); return; }
        let id = st.next_id();
        w.render.push(RenderEvent::Ai(Box::new(AiRequest::Enrich { id, words: "import:".into(), draft: Box::new(c2.clone()) })));
        st.pending.push(Pending { id, what: Waiting::Import, creation: c2, words: String::new(), at: w.tick });
    }
    /// `Op::Register` from the Director: the species goes in at once with the quick check (the Director spawns
    /// it in the same breath), and is replaced by the mended one if its trial finds fault.
    pub fn director(w: &mut World, st: &mut ProvingState, c: Creation) -> Creation {
        let mut c = c; if validate::creation(&mut c, &w.reg).is_err() { return c; }
        let (c2, _, _) = quick(&c, "", true, &w.reg);
        if st.live && st.pending.len() < 8 && !w.reg.exists(c2.thing()) {
            let id = st.next_id();
            w.render.push(RenderEvent::Ai(Box::new(AiRequest::Enrich { id, words: "director:".into(), draft: Box::new(c2.clone()) })));
            st.pending.push(Pending { id, what: Waiting::Director, creation: c2.clone(), words: String::new(), at: w.tick });
        }
        c2
    }

    /// Once a tick, beside `ops::forming_step`.
    pub fn step(w: &mut World, st: &mut ProvingState) {
        let tick = w.tick;
        // a trial that never came back: the quick check has to do before the job runs out of time
        let mut i = 0;
        while i < st.asked.len() {
            let id = st.asked[i]; let reg = w.reg.clone();
            let Some(j) = w.forming.iter_mut().find(|j| j.id == id) else { st.asked.remove(i); continue };
            if tick + 2 < j.deadline { i += 1; continue; }
            let words = if j.how == Verb::Describe { j.words.clone() } else { String::new() };
            let (c, rows, mut notes) = quick(&j.creation, &words, true, &reg);
            j.creation = c; j.waiting_ai = false; st.asked.remove(i);
            notes.push("The proving ground did not answer in time: only its looks and properties were checked.".into());
            if let Some(p) = st.page.as_mut().filter(|p| p.id == id) { p.ink = rows; p.later = notes; p.proven = true; p.next_ink = tick; }
        }
        if let Some(p) = &mut st.page {
            if p.proven && !p.ink.is_empty() && tick >= p.next_ink {
                let (text, v) = p.ink.remove(0);
                match p.rows.iter_mut().find(|r| r.0 == text && r.1.is_none()) { Some(r) => r.1 = v, None => if p.rows.len() < 24 { p.rows.push((text, v)) } }
                p.next_ink = tick + INK_EVERY;
                let at = w.player.eye_pos(); w.render.push(RenderEvent::Sound { at, sound: sym!("page"), gain: 0.35, pitch: if v == Some(false) { 0.8 } else { 1.1 } });
                w.hud_dirty = true;
            }
            if p.proven && p.ink.is_empty() && !p.later.is_empty() { p.notes.append(&mut p.later); w.hud_dirty = true; }
            if !p.done && p.id & MINE == 0 && p.id != 0 && !w.forming.iter().any(|j| j.id == p.id) {
                p.done = true; p.thing = Some(p.key).filter(|t| w.reg.exists(*t)); p.until = tick + PAGE_STAYS;
                if !p.proven { p.proven = true; p.notes.push("It came apart before it was finished. What went in came back.".into()); }
                if let Some(t) = p.thing { if st.recent.len() >= RECENT { st.recent.remove(0); } st.recent.push((p.id, t, tick)); }
                w.hud_dirty = true;
            }
            if p.done && p.ink.is_empty() && tick >= p.until { st.page = None; w.hud_dirty = true; }
        }
        // laws that came with a mod are proposed once its thing exists
        if !st.laws.is_empty() {
            let mut i = 0;
            while i < st.laws.len() {
                let (id, key) = (st.laws[i].0, st.laws[i].1);
                if w.forming.iter().any(|j| j.id == id) { i += 1; continue; }
                let (_, _, laws) = st.laws.remove(i);
                if !w.reg.exists(key) { continue; }
                let at = BlockPos::from_vec(w.player.pos); let name = w.reg.name(key).to_string();
                for mut l in laws { l.cause = Cause { kind: CauseKind::Creation, actor: "you".into(), actor_id: EntityId::PLAYER, line: format!("It came with what you made: {name}."), at, thing: Some(key), ..Default::default() }; w.ops.push(Op::ProposeLaw(Box::new(l))); }
            }
        }
        // a proof that never came: the quick check has to do
        if !st.pending.is_empty() && st.pending.iter().any(|p| tick >= p.at + PENDING_WAIT) {
            let late: Vec<Pending> = st.pending.iter().filter(|p| tick >= p.at + PENDING_WAIT).cloned().collect();
            st.pending.retain(|p| tick < p.at + PENDING_WAIT);
            for p in late { match p.what {
                Waiting::Tweak => { let (c, rows, notes) = tweak_now(&p.creation, &p.words, &w.reg); if let Some(pg) = st.page.as_mut().filter(|pg| pg.id == p.id) { pg.ink = rows; pg.later = notes; pg.proven = true; } new_version(w, st, p.creation, c); }
                Waiting::Import => { finish_import(w, p.creation); }
                Waiting::Director => {}
            } }
        }
    }

    /// `HudView::making`.
    pub fn making(st: &ProvingState) -> Option<MakingView> {
        let p = st.page.as_ref()?;
        let total = (p.rows.len() + p.ink.iter().filter(|i| !p.rows.iter().any(|r| r.0 == i.0)).count()).max(1);
        let inked = p.rows.iter().filter(|r| r.1.is_some()).count();
        let pct = if !p.proven { 5 } else if p.ink.is_empty() { 100 } else { (10 + inked * 90 / total).min(99) as u8 };
        Some(MakingView { name: p.name.clone(), words: p.words.clone(), pct, promises: p.rows.clone(), notes: p.notes.clone(), done: p.done && p.ink.is_empty(), thing: p.thing })
    }
}

fn tweak_now(cur: &Creation, words: &str, reg: &Registry) -> (Creation, Vec<(String, Option<bool>)>, Vec<String>) {
    let tw = repair::tweak::tweak(cur, words, reg);
    let (c, _, _) = quick(&tw.creation, "", true, reg);
    let rows = tw.promises.iter().map(|p| (p.text.clone(), promise::holds(&p.check, &c, reg).map(|v| v.kept()))).collect();
    (c, rows, tw.notes)
}
fn new_version(w: &mut World, st: &mut ProvingState, old: Creation, mut new: Creation) {
    let thing = old.thing();
    super::rekey(&mut new, &old);
    if new == old { inventory::deny(w, "Nothing about it changed."); if let Some(p) = &mut st.page { p.done = true; p.until = w.tick + PAGE_STAYS; } w.hud_dirty = true; return; }
    let origin = make::origin(&old).clone(); let name = new.name().to_string();
    if ops::register(w, new, origin).is_none() { inventory::deny(w, "It would not take the change."); return; }
    let v = st.versions.entry(thing).or_default(); v.push(old); if v.len() > VERSIONS { v.remove(0); }
    while st.versions.len() > VERSIONED_THINGS { let Some(k) = st.versions.keys().find(|k| **k != thing).copied() else { break }; st.versions.remove(&k); }
    w.toast(&name, "Changed. The earlier one is kept.", sym!("page"));
    let at = BlockPos::from_vec(w.player.pos);
    w.emit(at, EntityId::PLAYER, EventKind::CreationStage { thing, stage: st.versions_of(thing).min(255) as u8 });
    w.fx(w.player.eye_pos() + w.player.look() * 2.0, sym!("stars"), 0, 8);
    if let Some(p) = &mut st.page { p.done = true; p.thing = Some(thing); p.until = w.tick + PAGE_STAYS; }
    w.hud_dirty = true;
}
fn finish_import(w: &mut World, c: Creation) {
    let name = c.name().to_string();
    if let Some(t) = ops::register(w, c, Origin::Imported) { w.toast(&name, "Added to this world.", sym!("page")); let at = BlockPos::from_vec(w.player.pos); w.emit(at, EntityId::PLAYER, EventKind::CreationStage { thing: t, stage: 0 }); w.hud_dirty = true; }
    else { inventory::deny(w, "That creation does not fit this world."); }
}
/// A proof for something that is not a forming job.
fn answered(w: &mut World, st: &mut ProvingState, id: u32, proven: Option<&Creation>, rows: Vec<(String, Option<bool>)>, notes: Vec<String>) -> bool {
    let Some(i) = st.pending.iter().position(|p| p.id == id) else { return true };
    let p = st.pending.remove(i);
    st.proven += 1;
    if let Some(pg) = st.page.as_mut().filter(|pg| pg.id == id) { pg.ink = rows; pg.later = notes.clone(); pg.proven = true; pg.next_ink = w.tick + 1; }
    let Some(c) = proven else {
        st.refused += 1;
        let line = notes.first().cloned().unwrap_or_else(|| "It would not hold together.".into());
        match p.what { Waiting::Director => { ops::retire(w, p.creation.thing()); } _ => { w.toast(&p.creation.name().to_string(), &line, sym!("page")); } }
        if let Some(pg) = st.page.as_mut().filter(|pg| pg.id == id) { pg.done = true; pg.until = w.tick + PAGE_STAYS; }
        w.hud_dirty = true; return true;
    };
    let mut c = c.clone(); super::rekey(&mut c, &p.creation);
    if validate::creation(&mut c, &w.reg).is_err() { return true; }
    match p.what {
        Waiting::Tweak => { let old = player_made(w, p.creation.thing()).unwrap_or(p.creation); new_version(w, st, old, c); }
        Waiting::Import => finish_import(w, c),
        Waiting::Director => { if c != p.creation && w.reg.exists(c.thing()) { let _ = ops::register(w, c, Origin::Director); } }
    }
    true
}
