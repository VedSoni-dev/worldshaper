//! Act III: nine candles, three witnesses drawn from this world, one question, three endings.
use super::{defs::*, pages::{page_of, Where}, flat2, opening, valley_place, Stage, Story};
use ws_types::*;

const PAGE: i64 = 30;
fn fill(t: &str, slots: &[(&str, String)]) -> String {
    // small numbers read as words, and nothing is said about none
    let mut s = t.to_string(); let is = |k: &str, v: &str| slots.iter().any(|x| x.0 == k && x.1 == v);
    if is("errands", "0") { s = s.replace(" You did {errands} of the things I asked.", ""); }
    if is("n", "1") { s = s.replace("There are {n} of them now", "There is only the one").replace("There are {n}.", "There is one."); }
    for (k, v) in slots { s = s.replace(&format!("{{{k}}}"), v); } s }

impl Story {
    /// Where the Hearing is held: the great book, or where the player woke if this world has no room for it.
    fn court(&self) -> BlockPos { self.place(sym!("the_struck_page")).unwrap_or_default() }
    pub(super) fn hearing_step(&mut self, w: &dyn WorldRead, law: &crate::LawState, ops: &mut Vec<Op>) {
        let tick = w.tick(); let day = tick / w.settings().ticks_per_day().max(1);
        if self.ending.is_some() {
            // Afterwards the chronicler has one thing to say a day, until they are said.
            if day > self.after_day && self.notes.is_empty() && (0.1..0.4).contains(&w.time_of_day()) && let Some(e) = story_lib().ending(self.ending) {
                self.after_day = day; let k = Sym::new(&format!("after.{}", e.key)); let n = self.turns.iter().find(|t| t.0 == k).map(|t| t.1).unwrap_or(0);
                if let Some(l) = e.after.get(n as usize) { match self.turns.iter_mut().find(|t| t.0 == k) { Some(t) => t.1 += 1, None => self.turns.push((k, 1)) } let l = l.clone(); self.say("The chronicler", &l); self.record(w, ops, EntryKind::Legend, "A day after the Hearing", &l, 30); }
            }
            return;
        }
        if self.act < 3 { return; }
        let Some(p) = w.entity(EntityId::PLAYER).map(|p| BlockPos::from_vec(p.pos)) else { return }; let page = self.court(); let d = flat2(p, page);
        if self.hearing.stage == Stage::Closed {
            if d > 26 * 26 { self.hearing.waited = 0; return; }
            // nine leaves, or a wait, and then without: that is a statement too
            let got = self.in_pack(); if got < 9 { if self.hearing.waited == 0 { let l = self.voice("hearing_short", w.seed()).replace("{n}", &got.to_string()); self.say("The Hearing", &l); } self.hearing.waited += 1; if self.hearing.waited < 45 { return; } }
            self.hearing.stage = Stage::Open; self.hearing.at = page; self.hearing.next = tick; self.sig += 1;
            // a candle on each of the nine trays
            let base = w.surface_y(page.x, page.z).unwrap_or(page.y).max(page.y); let mut n = 0;
            for x in -30..=30 { for z in -30..=30 { for y in page.y - 3..=base.min(page.y + 14) { let q = BlockPos::new(page.x + x, y, page.z + z); if n < got && w.registry().block(w.cell(q).block()).key == sym!("tally_tray") { self.blocks.push((q.up(), sym!("candle"), true)); n += 1; } } } }
            if self.place(sym!("the_struck_page")).is_none() && let Some(y) = w.surface_y(page.x + 3, page.z + 3) { for i in 0..3 { self.blocks.push((BlockPos::new(page.x + 3 + i, y, page.z + 3), sym!("wool_red"), true)); } }
            for p in self.pages.iter_mut().filter(|p| p.place == Where::Pack) { p.place = Where::Tray; p.at = page; ops.push(Op::TakeItem { from: EntityId::PLAYER, thing: Thing::item(page_of(p.leaf)), count: 1 }); }
            self.out.titles.push(("The Hearing".into(), "The valley has a question.".into(), sym!("act"))); let l = self.voice("hearing_open", w.seed()); self.say("The Hearing", &l); return;
        }
        let far = d > 96 * 96;
        if far != self.hearing.away { self.hearing.away = far; if far && self.hearing.stage != Stage::Question { let l = self.voice("adjourned", w.seed()); self.notes.clear(); self.say("Adjourned", &l); } }
        if far || !self.notes.is_empty() || tick < self.next_note { return; }
        let seed = w.seed();
        let (title, text, next) = match self.hearing.stage {
            Stage::Open => ("The first witness", self.witness_law(w, law), Stage::Law),
            Stage::Law => ("The second witness", self.witness_loved(w), Stage::Loved),
            Stage::Loved => ("The third witness", self.witness_made(w), Stage::Third),
            Stage::Third => { let k = self.has(sym!("t_whole")) || (self.has(sym!("t_voice")) && self.has(sym!("t_own_hand"))); ("The question", self.voice(if k { "question_knows" } else { "question_blind" }, seed), Stage::Question) }
            _ => return,
        };
        self.say(title, &text); self.record(w, ops, EntryKind::Legend, title, &text, 70); self.hearing.stage = next; self.sig += 1;
    }
    fn record(&self, w: &dyn WorldRead, ops: &mut Vec<Op>, kind: EntryKind, title: &str, text: &str, weight: u8) { ops.push(Op::Record(Box::new(HistoryEntry { tick: w.tick(), kind, title: title.into(), text: text.into(), cause: Cause { kind: CauseKind::Setting, ..self.cause("You took the nine leaves back.", self.hearing.at) }, weight, ..Default::default() }))); }

    /// The worst law of the player's making: the largest, the longest in force, gone or not.
    fn witness_law(&mut self, w: &dyn WorldRead, law: &crate::LawState) -> String {
        let harm = |l: &Law| l.dials.iter().map(|d| match d.dial { Dial::VillagerJoy | Dial::GrowthRate | Dial::DropRate | Dial::Warmth => 100u32.saturating_sub(d.v), Dial::PredatorRate | Dial::DarkRate | Dial::HungerRate | Dial::StormRate | Dial::DecayRate | Dial::TradePrice | Dial::MiscastRate => d.v.saturating_sub(100), _ => 0 }).sum::<u32>() + l.mods.iter().filter(|m| matches!(m.prop, Prop::Aggressive | Prop::Dread | Prop::Toxic | Prop::Fearful | Prop::Hunger) && matches!(m.op, Math::Add | Math::Set | Math::Max)).map(|m| m.v as u32).sum::<u32>() + l.rules.len() as u32 * 12;
        let best = law.laws.iter().filter(|l| (l.cause.actor_id == EntityId::PLAYER || l.cause.actor == "you" || matches!(l.cause.kind, CauseKind::Deed | CauseKind::Neglect | CauseKind::Creation | CauseKind::Words)) && !l.key.as_str().starts_with("story.") && l.expires.is_none()).max_by_key(|l| (harm(l) + law.cause_detail(l.id).map(|c| (c.tier as u32) * 60).unwrap_or(0) + if matches!(l.status, LawStatus::Active | LawStatus::Locked) { 20 } else { 0 }, std::cmp::Reverse(l.id)));
        let Some(l) = best else { return self.voice("witness_law_none", w.seed()) };
        let live = matches!(l.status, LawStatus::Active | LawStatus::Locked);
        let slots = [("law", l.name.clone()), ("text", opening(&l.text, 130)), ("cause", opening(&l.cause.line, 110)), ("days", (w.tick().saturating_sub(l.born) / w.settings().ticks_per_day().max(1)).max(1).to_string())];
        let t = self.voice(if live { "witness_law" } else { "witness_law_undone" }, w.seed()); fill(&t, &slots)
    }
    fn witness_loved(&mut self, w: &dyn WorldRead) -> String {
        let done = |k: Sym| self.errands.done_for(k) as u32;
        let best = self.gave.iter().map(|g| (g.0, g.1 as u32 + 4 * done(g.0))).max_by_key(|g| (g.1, std::cmp::Reverse(g.0)));
        let Some((k, _)) = best.filter(|b| b.1 >= 3) else { return self.voice("witness_nobody", w.seed()) };
        self.hearing.loved = k; let hits = self.hits.iter().find(|h| h.0 == k).map(|h| h.1).unwrap_or(0); let times = |n: u32| match n { 1 => "once".to_string(), 2 => "twice".to_string(), n => format!("{n} times") };
        let slots = [("who", self.name_of(k)), ("gifts", self.given(k).to_string()), ("errands", done(k).to_string()), ("blows", times(hits as u32))];
        let t = self.voice(if hits > 0 { "witness_loved_struck" } else { "witness_loved" }, w.seed()); fill(&t, &slots)
    }
    /// The strangest creature this game has put into the world, or tamed, or hunted.
    fn witness_made(&mut self, w: &dyn WorldRead) -> String {
        let reg = w.registry(); let odd = |d: &SpeciesDef| d.props.iter().count() * 4 + d.rules.len() * 20;
        let made = reg.species.iter().filter(|d| matches!(d.origin, Origin::Player { .. })).max_by_key(|d| (odd(d), std::cmp::Reverse(d.key)));
        let fate = reg.species.iter().filter(|d| d.origin == Origin::Director).max_by_key(|d| (odd(d), std::cmp::Reverse(d.key)));
        let tame = self.fed.iter().filter(|f| reg.species_ix.contains_key(&f.0)).max_by_key(|f| (f.1, std::cmp::Reverse(f.0))).filter(|f| f.1 >= 3);
        let hunted = self.killed.iter().filter(|f| reg.species_ix.contains_key(&f.0)).max_by_key(|f| (f.1, std::cmp::Reverse(f.0)));
        let (pool, key, n) = if let Some(d) = made { ("witness_made", d.key, w.count_species(d.key).max(1)) } else if let Some(d) = fate { ("witness_fate", d.key, w.count_species(d.key).max(1)) } else if let Some(f) = tame { ("witness_tamed", f.0, f.1) } else if let Some(f) = hunted { ("witness_hunted", f.0, f.1) } else { return self.voice("witness_none", w.seed()) };
        let d = reg.species(key); let things = d.map(|d| if d.plural.is_empty() { format!("{}s", d.name) } else { d.plural.clone() }.to_lowercase()).unwrap_or_default();
        let words = match d.map(|d| &d.origin) { Some(Origin::Player { words, .. }) if !words.is_empty() => text::clean(words, 80), _ => things.clone() };
        // It comes. It stands at the edge of the page.
        let t = self.voice(pool, w.seed()); fill(&t, &[("words", words), ("things", things), ("n", n.to_string())])
    }

    /// The question has been asked: what the player's hands do now is the answer. Two strokes, so that nobody ends an age by dropping a torch.
    pub(super) fn answer(&mut self, w: &dyn WorldRead, ev: &Event, to: Sym, ops: &mut Vec<Op>) {
        use EventKind::*;
        if ev.actor != EntityId::PLAYER || self.ending.is_some() { return; } let near = flat2(ev.pos, self.hearing.at) <= PAGE * PAGE;
        let end = match &ev.kind {
            BlockBroken { block } if near && block.as_str().contains("red") => { self.hearing.red += 1; if self.hearing.red == 1 { self.say("The red banner", "That was one thread of it. Tear another and I will take it as your answer, and strike the name."); } (self.hearing.red >= 2).then_some(sym!("strike")) }
            BlockPlaced { .. } if near => { self.hearing.laid += 1; if self.hearing.laid == 1 { self.say("On the page", "You have set something down on the open page. Set another beside it and I will take it as your answer: you mean to keep writing."); } (self.hearing.laid >= 2).then_some(sym!("keep")) }
            Gave { thing, .. } if to.is_some() && thing.key == sym!("history_book") => Some(sym!("share")),
            Said { words, .. } if to.is_some() && super::has_words(words, &["share the pen", "take the pen", "take the book", "keep the book", "the book is yours", "the pen is yours", "write it with me", "write with me"].map(String::from)) => Some(sym!("share")),
            _ => None,
        };
        if let Some(k) = end { self.end(w, k, to, ops); }
    }
    fn end(&mut self, w: &dyn WorldRead, key: Sym, to: Sym, ops: &mut Vec<Op>) {
        let Some(e) = story_lib().ending(key) else { return }; let tick = w.tick();
        self.ending = key; self.ended = tick; self.after_day = tick / w.settings().ticks_per_day().max(1); self.hearing.stage = Stage::Answered; self.sig += 1;
        self.hearing.loved = to; let who = if to.is_some() { self.name_of(to) } else { "a neighbour".into() }; let text = fill(&e.text, &[("who", who)]);
        self.notes.clear(); self.say(&e.title, &text); self.out.titles.push((e.title.clone(), String::new(), sym!("ending"))); self.record(w, ops, EntryKind::Legend, &e.title, &text, 100);
        let at = w.entity(EntityId::PLAYER).map(|p| BlockPos::from_vec(p.pos)).unwrap_or(self.at);
        if let Some(l) = &e.law { let mut l = l.clone(); l.strength = 60; l.cause = Cause { kind: CauseKind::Setting, ..self.cause("You were asked what you would do with the pen, and answered.", at) }; ops.push(Op::ProposeLaw(Box::new(l))); }
        ops.push(Op::Ripple { at, color: 0xB8452E });
        let dy = w.settings().sea_level as i32 - 96;
        for (place, x, y, z, block) in &e.blocks {
            let p = if place.as_str() == "page" { self.hearing.at } else if w.settings().classic_valley && let Some((a, b, c)) = valley_place(place.as_str()) { BlockPos::new(a, b + dy, c) } else { continue };
            self.blocks.push((p.offset(*x as i32, *y as i32, *z as i32), *block, false));
        }
    }
    /// Blocks wait until their place is loaded. A chair is looked for near its spot; nothing else is ever dug out.
    pub(super) fn lay_blocks(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        if self.blocks.is_empty() { return; } let reg = w.registry(); let air = sym!("air");
        self.blocks.retain(|(at, k, soft)| {
            if !w.loaded(*at) { return true; }
            if *k == air { let isit = |q: BlockPos| { let b = reg.block(w.cell(q).block()).key; b == sym!("chair") || b.as_str().contains("red") }; let spot = (0..125).map(|i| at.offset(i % 5 - 2, i / 25 - 2, i / 5 % 5 - 2)).filter(|q| isit(*q)).min_by_key(|q| (q.dist2(*at), *q)); if let Some(q) = spot { ops.push(Op::SetBlock { at: q, to: air, soft: false }); } return false; }
            let to = if !soft { let mut q = *at; while q.y < at.y + 6 && reg.bprops(w.cell(q).block()).get(Prop::Solid) >= 50 && reg.block(w.cell(q).block()).key != *k { q = q.up(); } q } else { *at };
            ops.push(Op::SetBlock { at: to, to: *k, soft: true }); ops.push(Op::Fx { at: to, fx: sym!("glow_motes"), color: 0xE8C88A, sound: Sym::NONE }); false
        });
    }
    /// A law landed after the end: who answers for it now?
    pub(super) fn after_law(&mut self, w: &dyn WorldRead, law: &crate::LawState, id: LawId) {
        if self.ending.is_none() { return; } let Some(l) = law.law(id).filter(|l| !l.tags.iter().any(|t| matches!(t.as_str(), "story" | "echo" | "temp"))) else { return }; let name = l.name.clone();
        let line = match self.ending.as_str() {
            "strike" => self.voice("struck_law", w.seed()), "keep" => self.voice("kept_law", w.seed()),
            _ => { let v = &ws_content::content().villagers; let line = self.voice("countersign", w.seed()); let who = if v.is_empty() || !w.settings().classic_valley { "Somebody in the square".to_string() } else { v[(id.0 as usize) % v.len()].name.clone() }; format!("It was put to {who}, who said: {line}") }
        };
        self.say(&name, &line);
    }
}
