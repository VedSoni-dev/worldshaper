//! The player says something to a villager. Parse it, let it change them, and answer from what is true of them right now.
use crate::{belief::*, data::*, lex::*, model::*, voice::*, MindState};
use ws_types::rng::hash2;
use ws_types::*;

impl MindState {
    /// A reply in the talk box. About a third of the time something on their mind slips out after it.
    pub(crate) fn reply(&mut self, v: Vid, act: &str, why: &str, s: &Slots, salt: u64, ops: &mut Vec<Op>) -> bool {
        let tick = self.now as u64;
        let Some(said) = self.say(v, act, why, s, tick, salt, true) else { return false; };
        self.remember_line(v, &said);
        let mut text = said.text;
        let p = &self.people[v as usize];
        let mut rng = Rng::new(self.seed, tick, p.id.0 as u64, 0xcb ^ salt);
        if rng.below(100) < 30 && text.chars().count() < 150 && !matches!(act, "confess" | "scold" | "threatened" | "deny" | "farewell") {
            let now = self.now; let day = self.hticks * 24;
            let recent = p.mem.iter().filter(|m| m.who == Term::YOU && m.text == 0 && m.src == NOBODY && now.saturating_sub(m.tick) < day && m.weight >= 40 && s.mem.is_none_or(|x| x != **m) && m.kind != MemKind::Told).max_by_key(|m| m.weight).copied();
            let outside_night = !(5.5..19.5).contains(&self.hour) && p.activity != Activity::Sleep;
            let feud = self.factions.iter().find(|f| f.alive && f.kind == FactionKind::Feud && (f.sides.0 == p.clan || f.sides.1 == p.clan)).map(|f| self.factions[if f.sides.0 == p.clan { f.sides.1 } else { f.sides.0 } as usize].name.clone());
            let extra = [("clan", feud.clone().unwrap_or_default())];
            let cs = Slots { mem: recent, extra: &extra, ..Default::default() };
            let why2 = if p.need(HUNGER) < 30 { "hungry" } else if p.need(REST) < 20 { "tired" } else if p.mood == MoodKind::Afraid { "afraid" } else if recent.is_some_and(|m| m.kind.bad()) { "mem" } else if recent.is_some() { "mem_good" }
                else if matches!(self.weather, WeatherKind::Rain | WeatherKind::Storm) { "rain" } else if outside_night { "night" } else if self.god_of(v).is_some() { "faith" } else if feud.is_some() { "feud" } else if self.ledger.lean { "lean" } else if p.need(COMPANY) < 40 { "lonely" } else { "" };
            if !why2.is_empty() && let Some(cb) = self.say(v, "cb", why2, &cs, tick, salt ^ 0x11, false) { text = tidy(&format!("{} {}", text.trim_end_matches('…'), cb.text)); }
        }
        self.utter(v, text, true, ops);
        true
    }

    fn time_word(&self) -> &'static str { let h = self.hour; if (5.0..11.0).contains(&h) { "morning" } else if (11.0..13.5).contains(&h) { "noon" } else if (13.5..17.0).contains(&h) { "afternoon" } else if (17.0..21.0).contains(&h) { "evening" } else { "night" } }
    fn activity_place(&self, o: Vid) -> &'static str {
        match self.people[o as usize].activity { Activity::Work | Activity::Trade => "at work", Activity::Gather | Activity::Socialize | Activity::Haul => "on the square", Activity::Sleep | Activity::Eat | Activity::Hide => "at home", Activity::Worship => "at prayers", Activity::Secret => "off on some business nobody's meant to ask about", Activity::Follow => "trailing after you", Activity::Watch => "keeping watch over something", _ => "wandering about" }
    }
    fn top_bad_mem(&self, v: Vid) -> Option<Memory> { self.people[v as usize].mem.iter().filter(|m| m.who == Term::YOU && m.kind.bad()).max_by_key(|m| (m.weight, m.tick)).copied() }
    fn seller_of(&self, thing: Thing, not: Vid) -> Option<Vid> { (0..self.people.len() as Vid).find(|o| *o != not && !self.people[*o as usize].dead && self.job_of(*o).sells.contains(&thing)) }

    /// Things in sight of this conversation: nearby creatures and named places. Used for "the subject is right there".
    fn look_around(&mut self, v: Vid, w: &dyn WorldRead) {
        self.seen_near.clear();
        let pos = self.people[v as usize].pos;
        let mut near = std::mem::take(&mut self.cache.near); near.clear();
        w.near(pos.center(), 24.0, 16, &mut near);
        for e in &near { if e.kind == Kinds::CREATURE { let t = Term::new(TermKind::Creature, e.species); if !self.seen_near.contains(&t) && !self.seen_near.is_full() { self.seen_near.push(t); } } }
        self.cache.near = near;
        for t in &data().terms {
            if !matches!(t.kind, TermKind::Place | TermKind::Concept) || t.seen != Seen::Near { continue; }
            let term = Term::new(t.kind, t.key);
            if let Some(p) = self.place_of(term) && p.dist2(pos) <= 20 * 20 && !self.seen_near.is_full() { self.seen_near.push(term); }
        }
    }

    pub(crate) fn player_says(&mut self, v: Vid, words: &str, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let now = self.now; let reg = w.registry();
        if self.people[v as usize].dead { return; }
        let said = ws_types::text::clean(words, limits::SAY_LEN);
        if said.is_empty() { return; }
        let lx = self.cache.lex.clone();
        let ctx = {
            let p = &self.people[v as usize];
            Ctx { listener: p.key, last_ref: p.convo.last_ref, ties: p.rel.iter().filter(|r| r.tie.is_some() && r.other < PLAYER).map(|r| (r.tie, self.people[r.other as usize].key)).collect() }
        };
        let mut parsed = parse(&lx, &said, &ctx);
        // A name the player just invented becomes a thing people can believe in.
        if let Some((key, name)) = parsed.coined.take()
            && !lx.knows_key(key) {
                if self.coined.len() < MAX_COINED { self.coined.push(Coined { key, name }); self.build_lexicon(reg); }
                else { parsed.intent = Intent::Unknown; parsed.word = Some(name); }
            }
        self.look_around(v, w);
        self.update_epithet();
        let first_ever = self.player.words == 0;
        let was_met;
        {
            let r = self.rel_mut(v, PLAYER); was_met = r.flags & R_MET != 0; r.flags |= R_MET;
            let p = &mut self.people[v as usize];
            p.convo.lines.push((true, said.clone())); if p.convo.lines.len() > 6 { p.convo.lines.remove(0); }
            p.convo.said = p.convo.said.saturating_add(1); p.convo.readout.clear(); p.convo.last_claim = NO_CLAIM;
            p.add_need(COMPANY, 8);
        }
        self.player.words += 1;
        let salt = self.people[v as usize].convo.said as u64;
        let me = self.vid_term(v);
        let asleep = self.people[v as usize].activity == Activity::Sleep;
        let rel = self.rel_of(v, PLAYER);
        let (aff, fear, grudge) = (rel.affinity as i32, rel.fear as i32, rel.flags & R_GRUDGE != 0);
        let traits = self.people[v as usize].traits;
        let bad_mem = self.top_bad_mem(v);
        let mut intent_name = "unknown";

        match parsed.intent {
            Intent::Greet => {
                intent_name = "greet";
                let liar = { let id = self.find_claim(&Claim::new(Term::YOU, Pred::Lied)); id != NO_CLAIM && self.people[v as usize].conf(id) >= 40 };
                let deed = self.known_deed(v);
                let p = &self.people[v as usize];
                let roll = hash2(self.seed ^ now as u64, v as u64) % 100;
                let again = was_met && p.convo.greeted_day == self.day + 1 && now.saturating_sub(p.convo.last_tick) < 600;
                let why = if grudge && bad_mem.is_some() { "grudge" } else if fear >= 50 || p.mood == MoodKind::Afraid { "afraid" } else if liar { "liar" } else if !was_met { "first" } else if again { "again" }
                    else if !self.player.epithet.is_empty() && p.convo.greeted_day == 0 && roll < 60 { "known" } else if deed.is_some_and(|m| !m.shared) && roll < 70 { "deed" } else if aff >= 40 { "friend" } else if aff <= -20 { "cold" } else { match self.time_word() { "morning" => "morning", "evening" => "evening", "night" => "night", _ => "day" } };
                let why = if asleep && !matches!(why, "grudge" | "afraid") { "night" } else { why };
                let s = Slots { mem: if why == "grudge" { bad_mem } else { deed }, src: deed.map(|m| m.src).unwrap_or(NOBODY), ..Default::default() };
                if !self.reply(v, "greet", why, &s, salt, ops) { self.reply(v, "greet", "day", &Slots::default(), salt, ops); }
                if why == "deed" && let Some(d) = deed && let Some(m) = self.people[v as usize].mem.iter_mut().find(|m| **m == d) { m.shared = true; }
                if !was_met { self.affect(v, PLAYER, 2, 0, 0); }
                self.people[v as usize].convo.greeted_day = self.day + 1;
            }
            Intent::Farewell => { intent_name = "farewell"; let why = if !(5.0..20.5).contains(&self.hour) { "night" } else if aff >= 40 { "friend" } else if aff <= -20 { "cold" } else { "" }; self.reply(v, "farewell", why, &Slots::default(), salt, ops); }
            Intent::Apologize => {
                intent_name = "apologize";
                let day3 = self.hticks * 72; let last = self.people[v as usize].convo.sorry_tick;
                let s = Slots { mem: bad_mem, ..Default::default() };
                if bad_mem.is_none() && aff >= 0 { self.reply(v, "apology", "none", &s, salt, ops); }
                else if last != 0 && now.saturating_sub(last) < day3 { self.reply(v, "apology", "again", &s, salt, ops); }
                else {
                    self.people[v as usize].convo.sorry_tick = now.max(1);
                    let deep = grudge && aff <= -60;
                    self.affect(v, PLAYER, if deep { 5 } else { 10 }, if deep { 0 } else { 2 }, -5);
                    self.reply(v, "apology", if deep { "deep" } else { "accept" }, &s, salt, ops);
                }
            }
            Intent::Thank => {
                intent_name = "thank";
                let fresh = now.saturating_sub(self.people[v as usize].convo.thanks_tick) >= self.hticks * 24 || self.people[v as usize].convo.thanks_tick == 0;
                if fresh { self.affect(v, PLAYER, 4, 0, 0); self.people[v as usize].convo.thanks_tick = now.max(1); }
                self.reply(v, "thanked", "", &Slots::default(), salt, ops);
            }
            Intent::Praise => { intent_name = "praise"; self.praised(v, salt, ops); }
            Intent::Insult => { intent_name = "insult"; self.insulted(v, salt, ops); }
            Intent::Threat => {
                intent_name = "threat";
                self.remember(v, Memory { tick: now, kind: MemKind::Threatened, who: Term::YOU, what: Term::NONE, weight: 60, valence: -40, src: NOBODY, ..Default::default() });
                self.affect(v, PLAYER, -15, -10, 25);
                self.people[v as usize].add_need(SAFETY, -30);
                let bold = traits[BOLD] >= 60 && fear < 45;
                self.reply(v, "threatened", if bold { "bold" } else { "afraid" }, &Slots::default(), salt, ops);
                if !bold { let p = &mut self.people[v as usize]; p.follow_until = 0; p.needs[SAFETY] = p.needs[SAFETY].min(20 * 256); }
                let mut ws: ArrayVec<Vid, 16> = ArrayVec::new(); self.witnesses(self.people[v as usize].pos, 12, &mut ws);
                for &o in ws.iter().filter(|o| **o != v) { self.affect(o, PLAYER, -7, -5, 12); }
            }
            Intent::Command(cmd) => { intent_name = "command"; self.commanded(v, cmd, &parsed, w, salt, ops); }
            Intent::TradeOpen(t) => { intent_name = "trade"; self.trade_talk(v, t, w, salt, ops); }
            Intent::AskAbout(t) => { intent_name = "ask about"; self.answer_about(v, t, &parsed, w, salt, false, ops); }
            Intent::AskBelief(t) => { intent_name = "ask belief"; self.answer_about(v, t, &parsed, w, salt, true, ops); }
            Intent::AskWhere(t) => { intent_name = "ask where"; self.answer_where(v, t, &parsed, w, salt, ops); }
            Intent::AskFeeling => {
                intent_name = "ask feeling";
                let p = &self.people[v as usize];
                let why = p.mood.word();
                let mem = p.mem.iter().filter(|m| m.kind.bad() && m.text == 0).max_by_key(|m| (m.weight, m.tick)).copied();
                let s = Slots { mem, ..Default::default() };
                if !self.reply(v, "feeling", why, &s, salt, ops) { self.reply(v, "feeling", "content", &Slots::default(), salt, ops); }
                if aff >= 0 { self.affect(v, PLAYER, 1, 0, 0); }
            }
            Intent::AskRumor => { intent_name = "ask rumor"; self.answer_rumor(v, salt, ops); }
            Intent::AskJob => {
                intent_name = "ask job";
                let job = self.people[v as usize].job;
                let lean = self.ledger.lean && salt.is_multiple_of(2);
                if !self.reply(v, "job", if lean { "lean" } else { job.as_str() }, &Slots::default(), salt, ops) { self.reply(v, "job", "", &Slots::default(), salt, ops); }
            }
            Intent::AskName => { intent_name = "ask name"; let again = self.people[v as usize].convo.said > 3 && was_met && salt.is_multiple_of(3); self.reply(v, "name", if again { "again" } else { "" }, &Slots::default(), salt, ops); }
            Intent::AskMe => { intent_name = "ask about self"; self.answer_me(v, salt, ops); }
            Intent::AskNeed => { intent_name = "ask need"; self.answer_need(v, w, salt, ops); }
            Intent::AskTime => { intent_name = "ask time"; let t = self.time_word(); self.reply(v, "time", t, &Slots::default(), salt, ops); }
            Intent::AskWeather => { intent_name = "ask weather"; let k = match self.weather { WeatherKind::Rain | WeatherKind::Snow => "rain", WeatherKind::Storm => "storm", _ => "clear" }; self.reply(v, "weather", k, &Slots::default(), salt, ops); }
            Intent::AskWho => {
                intent_name = "ask who";
                let charge = self.people[v as usize].beliefs.iter().filter(|b| b.held()).filter_map(|b| self.claims.get(b.claim as usize).map(|r| (b.conf, r.claim))).filter(|(_, c)| c.pred.is_charge() && !c.neg && c.subj.kind == TermKind::Person && c.subj != me).max_by_key(|(c, _)| *c);
                if let Some((_, c)) = charge { let s = Slots { who: c.subj, ..Default::default() }; self.reply(v, "who", "know", &s, salt, ops); }
                else if self.loss_text(v).is_some() { self.reply(v, "who", "loss", &Slots::default(), salt, ops); }
                else { self.reply(v, "who", "unknown", &Slots::default(), salt, ops); }
            }
            Intent::AskLike => {
                intent_name = "ask who they like";
                let p = &self.people[v as usize];
                let love = p.rel.iter().filter(|r| r.other < PLAYER && r.affinity >= 30).max_by_key(|r| (r.affinity, std::cmp::Reverse(r.other))).copied();
                let hate = p.rel.iter().filter(|r| r.other < PLAYER && r.affinity <= -20).min_by_key(|r| (r.affinity, r.other)).copied();
                if let Some(h) = hate.filter(|_| salt.is_multiple_of(3) || love.is_none()) { let s = Slots { who: self.vid_term(h.other), ..Default::default() }; self.reply(v, "like", "hate", &s, salt, ops); }
                else if let Some(l) = love { let s = Slots { who: self.vid_term(l.other), ..Default::default() }; if !self.reply(v, "like", "love", &s, salt, ops) { self.reply(v, "about", "like", &s, salt, ops); } }
                else { self.reply(v, "like", "none", &Slots::default(), salt, ops); }
            }
            Intent::Promise(kind, what) => {
                intent_name = "promise";
                let broke = self.people[v as usize].mem.iter().any(|m| m.kind == MemKind::Broke);
                let extra = [("what", if what.is_some() { self.np(what, true, v, PLAYER, false).0 } else { "it".to_string() })];
                let s = Slots { thing: what, extra: &extra, ..Default::default() };
                if broke { self.reply(v, "promise", "doubt", &s, salt, ops); }
                else if kind == PromiseKind::Word || what.is_none() { self.reply(v, "promise", "word", &s, salt, ops); }
                else { self.reply(v, "promise", "accept", &s, salt, ops); }
                if kind != PromiseKind::Word && what.is_some() {
                    self.people[v as usize].promise = Some(Promise { kind, what, due: now + self.hticks * 30, made: now });
                    self.remember(v, Memory { tick: now, kind: MemKind::Promise, who: Term::YOU, what, weight: 35, valence: 5, src: NOBODY, ..Default::default() });
                    if !broke { let r = self.rel_mut(v, PLAYER); r.trust = (r.trust + 2).min(100); }
                }
            }
            Intent::Yes | Intent::No => {
                intent_name = "yes or no";
                let yes = parsed.intent == Intent::Yes;
                let pending = self.people[v as usize].convo.pending;
                match (pending, self.people[v as usize].request) {
                    (Pending::Request, Some(r)) => {
                        let what = Term::of_thing(r.thing);
                        let s = Slots { thing: what, n: r.qty as u32, ..Default::default() };
                        if yes { self.people[v as usize].promise = Some(Promise { kind: PromiseKind::Bring, what, due: r.expires, made: now }); }
                        self.reply(v, if yes { "yes" } else { "no" }, "request", &s, salt, ops);
                        self.people[v as usize].convo.pending = Pending::None;
                    }
                    _ => { self.reply(v, if yes { "yes" } else { "no" }, "none", &Slots::default(), salt, ops); }
                }
            }
            Intent::Claim(c) => { intent_name = "claim"; self.told_claim(v, c, w, salt, ops); }
            Intent::Unknown => {
                let (a, b) = parsed.two;
                let extra = [("word", parsed.word.clone().unwrap_or_default())];
                let s = Slots { subj: if a.is_some() { a } else { parsed.mention }, obj: b, extra: &extra, ..Default::default() };
                let why = if a.is_some() && b.is_some() { "two" } else if s.subj.is_some() && s.subj != me { "echo" } else if parsed.word.is_some() { "word" } else { "" };
                if !self.reply(v, "confused", why, &s, salt, ops) { self.reply(v, "confused", "", &Slots::default(), salt, ops); }
            }
        }
        {
            let p = &mut self.people[v as usize];
            if parsed.mention.is_some() && parsed.mention != me { p.convo.last_ref = parsed.mention; }
            p.convo.last_tick = now;
        }
        // Your first words in the valley get carried: the listener repeats a piece of it to whoever is nearest.
        if first_ever {
            self.update_epithet();
            if !matches!(parsed.intent, Intent::Claim(_)) {
                let word = said.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|x| x.chars().count() >= 3).max_by_key(|x| x.chars().count()).unwrap_or("").to_lowercase();
                if !word.is_empty() { self.first_word = Some((v, word, now + 60)); }
            }
        }
        // Optional polish by the AI: same line, nicer words. Never changes what happened.
        if w.settings().ai_enabled && crate::ASK_AI {
            let draft = self.people[v as usize].convo.lines.last().filter(|l| !l.0).map(|l| l.1.clone()).unwrap_or_default();
            if !draft.is_empty() {
                self.ai_id = self.ai_id.wrapping_add(1);
                let (persona, context) = self.ai_card(v, intent_name);
                self.people[v as usize].convo.ai_until = now + 24;
                ops.push(Op::Ai(Box::new(AiRequest::Dialogue { id: self.ai_id, villager: self.people[v as usize].id, persona, context, said, draft })));
            }
        }
    }

    fn praised(&mut self, v: Vid, salt: u64, ops: &mut Vec<Op>) {
        let now = self.now; let p = &self.people[v as usize];
        let fresh = p.convo.praise_tick == 0 || now.saturating_sub(p.convo.praise_tick) >= self.hticks * 24;
        let why = if !fresh { "again" } else if p.traits[GREEDY] >= 70 { "greedy" } else if p.traits[BOLD] <= 30 { "shy" } else { "" };
        if fresh {
            self.affect(v, PLAYER, 4, 0, -2); self.people[v as usize].add_need(PURPOSE, 10); self.people[v as usize].convo.praise_tick = now.max(1);
            self.remember(v, Memory { tick: now, kind: MemKind::Praised, who: Term::YOU, what: Term::NONE, weight: 10, valence: 10, src: NOBODY, ..Default::default() });
        }
        self.reply(v, "praised", why, &Slots::default(), salt, ops);
    }
    fn insulted(&mut self, v: Vid, salt: u64, ops: &mut Vec<Op>) {
        let now = self.now; let p = &self.people[v as usize];
        let again = p.mem.iter().any(|m| m.kind == MemKind::Insulted && m.who == Term::YOU && m.what.is_none() && now.saturating_sub(m.tick) < self.hticks * 24);
        let why = if p.is_child() { "child" } else if again { "again" } else if p.traits[BOLD] >= 60 { "bold" } else if p.traits[KIND] >= 60 { "kind" } else { "" };
        self.remember(v, Memory { tick: now, kind: MemKind::Insulted, who: Term::YOU, what: Term::NONE, weight: 30, valence: -20, src: NOBODY, ..Default::default() });
        self.affect(v, PLAYER, -8, 0, 0);
        self.reply(v, "insulted", why, &Slots::default(), salt, ops);
    }

    fn commanded(&mut self, v: Vid, cmd: Cmd, parsed: &Parsed, w: &dyn WorldRead, salt: u64, ops: &mut Vec<Op>) {
        let now = self.now; let reg = w.registry();
        let rel = self.rel_of(v, PLAYER); let (aff, fear, grudge) = (rel.affinity as i32, rel.fear as i32, rel.flags & R_GRUDGE != 0);
        let p = &self.people[v as usize]; let id = p.id; let traits = p.traits; let child = p.is_child(); let pos = p.pos;
        let asleep = p.activity == Activity::Sleep;
        match cmd {
            Cmd::Follow => {
                let why = if fear >= 50 { Some("follow_fear") } else if grudge || asleep { None } else if child && traits[CURIOUS] >= 60 { Some("follow_child") } else if aff >= 15 || (rel.trust >= 50 && traits[CURIOUS] >= 60) { Some("follow") } else { None };
                match why {
                    Some(why) => { self.people[v as usize].follow_until = now + 2400; if !self.reply(v, "obey", why, &Slots::default(), salt, ops) { self.reply(v, "obey", "follow", &Slots::default(), salt, ops); } ops.push(Op::Goal { who: id, goal: GoalKind::Follow, target: EntityId::PLAYER, at: self.player.pos, ticks: 400, speed_pct: 120 }); }
                    None => { self.reply(v, "refuse", if asleep { "closed" } else { "follow" }, &Slots::default(), salt, ops); }
                }
            }
            Cmd::Stop => { self.people[v as usize].follow_until = 0; self.reply(v, "obey", "stop", &Slots::default(), salt, ops); }
            Cmd::Come => {
                if (aff >= 0 && !grudge && !asleep) || fear >= 50 { self.people[v as usize].follow_until = now + 300; self.reply(v, "obey", "come", &Slots::default(), salt, ops); ops.push(Op::Goal { who: id, goal: GoalKind::Seek, target: EntityId::PLAYER, at: self.player.pos, ticks: 300, speed_pct: 110 }); }
                else { self.reply(v, "refuse", if asleep { "closed" } else { "follow" }, &Slots::default(), salt, ops); }
            }
            Cmd::GoTo(t) => {
                let Some(at) = self.place_of(t) else { let s = Slots { subj: t, ..Default::default() }; self.reply(v, "where", "unknown", &s, salt, ops); return; };
                let extra = [("dir", compass(pos, at).to_string()), ("dist", paces((at.dist2(pos) as f32).sqrt()))];
                let s = Slots { subj: t, extra: &extra, ..Default::default() };
                if aff >= 15 && !grudge && !asleep { self.reply(v, "obey", "go", &s, salt, ops); let p = &mut self.people[v as usize]; p.activity = Activity::Confront; p.act_until = now + 600; p.goal_at = at; ops.push(Op::Goal { who: id, goal: GoalKind::Seek, target: EntityId::NONE, at, ticks: 600, speed_pct: 100 }); }
                else { self.reply(v, "refuse", "go", &s, salt, ops); }
            }
            Cmd::Give(t) => {
                let Some(thing) = t.thing().filter(|x| reg.exists(*x)) else {
                    let extra = [("word", parsed.word.clone().unwrap_or_default())];
                    let s = Slots { subj: t, extra: &extra, ..Default::default() };
                    let why = if t.is_some() { "echo" } else { "word" };
                    self.reply(v, "confused", why, &s, salt, ops); return;
                };
                let job = self.job_of(v);
                let ix = job.sells.iter().position(|x| *x == thing);
                let has = ix.is_some_and(|i| i >= 4 || self.people[v as usize].stock[i] > 0);
                let s0 = Slots { thing: t, ..Default::default() };
                if !has {
                    let seller = self.seller_of(thing, v).map(|o| self.first_name(o).to_string()).unwrap_or_default();
                    let extra = [("seller", seller)];
                    let s = Slots { thing: t, extra: &extra, ..Default::default() };
                    if !self.reply(v, "refuse", "give_none", &s, salt, ops) { self.reply(v, "refuse", "give", &s0, salt, ops); }
                } else if (aff >= 50 || fear >= 70) && !grudge {
                    if let Some(i) = ix && i < 4 { let st = &mut self.people[v as usize].stock[i]; *st = st.saturating_sub(1); }
                    ops.push(Op::GiveItem { to: EntityId::PLAYER, thing, count: 1 });
                    if fear >= 70 && aff < 50 { self.affect(v, PLAYER, -10, -5, 0); }
                    self.reply(v, "give", "yes", &s0, salt, ops);
                } else { self.reply(v, "refuse", "give", &s0, salt, ops); self.people[v as usize].convo.pending = Pending::Trade; }
            }
            Cmd::Misc => { self.reply(v, if aff >= 30 || fear >= 50 { "obey" } else { "refuse" }, "misc", &Slots::default(), salt, ops); }
        }
    }

    fn trade_talk(&mut self, v: Vid, t: Term, w: &dyn WorldRead, salt: u64, ops: &mut Vec<Op>) {
        let p = &self.people[v as usize];
        if p.grudge(PLAYER) { let s = Slots { mem: self.top_bad_mem(v), ..Default::default() }; if !self.reply(v, "refuse", "trade_grudge", &s, salt, ops) { self.reply(v, "refuse", "give", &Slots::default(), salt, ops); } return; }
        if self.player.outcast && p.affinity(PLAYER) < 40 { self.reply(v, "refuse", "trade_outcast", &Slots::default(), salt, ops); return; }
        if p.activity == Activity::Sleep { self.reply(v, "refuse", "closed", &Slots::default(), salt, ops); return; }
        let wares = self.wares(v, w);
        if wares.is_empty() { self.reply(v, "offer", "none", &Slots::default(), salt, ops); return; }
        if let Some(thing) = t.thing() && let Some((_, price)) = wares.iter().find(|x| x.0 == thing) {
            let s = Slots { thing: t, price: *price as u32, ..Default::default() };
            self.reply(v, "offer", "price", &s, salt, ops); return;
        }
        if let Some(thing) = t.thing() && self.hold(v, t, &[Pred::IsSacred, Pred::IsGod], 60).is_some() && self.job_of(v).sells.contains(&thing) { self.reply(v, "refuse", "sacred", &Slots { thing: t, ..Default::default() }, salt, ops); return; }
        let mut list = String::new();
        for (i, (thing, price)) in wares.iter().take(4).enumerate() { if i > 0 { list.push_str(if i + 1 == wares.len().min(4) { " and " } else { ", " }); } list.push_str(&format!("{} at {}", self.term_name(Term::of_thing(*thing), false), price)); }
        let extra = [("wares", list)];
        let s = Slots { extra: &extra, ..Default::default() };
        self.reply(v, "offer", if self.ledger.lean && salt.is_multiple_of(2) { "lean" } else { "wares" }, &s, salt, ops);
        self.people[v as usize].convo.pending = Pending::Trade;
    }

    fn answer_me(&mut self, v: Vid, salt: u64, ops: &mut Vec<Op>) {
        let p = &self.people[v as usize]; let aff = p.affinity(PLAYER);
        let liar = self.people[v as usize].mem.iter().find(|m| m.kind == MemKind::Lied && m.who == Term::YOU).copied();
        let deed = self.known_deed(v); let bad = self.top_bad_mem(v);
        let lie = liar.and_then(|m| self.claims.get(m.claim as usize)).map(|c| self.claim_text(&c.claim, v, PLAYER)).unwrap_or_default();
        let extra = [("lie", lie)];
        let (why, mem) = if liar.is_some() { ("liar", liar) } else if aff <= -20 && bad.is_some() { ("bad", bad) } else if !self.player.epithet.is_empty() && deed.is_some() { ("known", deed) } else if aff >= 40 { ("good", deed) } else { ("new", deed) };
        let s = Slots { mem, extra: &extra, ..Default::default() };
        if !self.reply(v, "me", why, &s, salt, ops) { self.reply(v, "me", "new", &Slots::default(), salt, ops); }
    }

    fn answer_need(&mut self, v: Vid, w: &dyn WorldRead, salt: u64, ops: &mut Vec<Op>) {
        let now = self.now; let reg = w.registry();
        if self.people[v as usize].request.is_none() && !self.people[v as usize].grudge(PLAYER) {
            // Asked directly, most people can think of something.
            let p = &self.people[v as usize]; let job = self.job_of(v);
            let want = if p.need(HUNGER) < 50 || self.ledger.lean { Some(Thing::item(Sym::new("bread"))) } else if job.buys.is_empty() { None } else { job.buys.get((hash2(self.seed ^ self.day as u64, v as u64) % job.buys.len() as u64) as usize).copied() };
            if let Some(thing) = want.filter(|t| reg.exists(*t)) && !hash2(self.seed ^ 0x9 ^ self.day as u64, v as u64).is_multiple_of(4) {
                let qty = 1 + (hash2(self.seed ^ self.day as u64, v as u64 + 99) % 3) as u8;
                self.people[v as usize].request = Some(Request { thing, qty, expires: now + self.hticks * 36, asked: false });
            }
        }
        match self.people[v as usize].request {
            Some(r) => {
                let s = Slots { thing: Term::of_thing(r.thing), n: r.qty as u32, ..Default::default() };
                self.reply(v, "need", if r.asked { "pending" } else { "ask" }, &s, salt, ops);
                let p = &mut self.people[v as usize]; if let Some(r) = &mut p.request { r.asked = true; } p.convo.pending = Pending::Request;
            }
            None => { let lonely = self.people[v as usize].need(COMPANY) < 50; self.reply(v, "need", if lonely { "company" } else { "none" }, &Slots::default(), salt, ops); }
        }
        self.affect(v, PLAYER, 1, 0, 0);
    }

    fn answer_rumor(&mut self, v: Vid, salt: u64, ops: &mut Vec<Op>) {
        let now = self.now;
        let rel = self.rel_of(v, PLAYER); let aff = rel.affinity as i32;
        let me = self.vid_term(v);
        // A friend hears the thing they have told nobody.
        let state = self.people[v as usize].secret_state;
        if let Some((s, _)) = self.secret_of(&self.people[v as usize]) && aff >= 60 && rel.trust >= 45 && state & S_CONFESSED == 0 && !s.confess.is_empty() && self.people[v as usize].confess_day != self.day + 1 {
            let p = &mut self.people[v as usize]; p.secret_state |= S_CONFESSED | S_PLAYER_KNOWS; p.confess_day = self.day + 1;
            self.refresh_facts(v);
            self.utter(v, tidy(&s.confess), true, ops);
            return;
        }
        let n_opts = 5u64;
        for k in 0..n_opts {
            match (salt + k) % n_opts {
                0 => {
                    // What is going round, and who they had it from.
                    let p = &self.people[v as usize];
                    let pick = p.beliefs.iter().filter(|b| b.held()).filter_map(|b| self.claims.get(b.claim as usize).map(|r| (b, r))).filter(|(_, r)| !r.old && r.claim.subj != me).max_by_key(|(b, r)| (b.conf as u32 * data().pred(r.claim.pred).salience as u32, std::cmp::Reverse(b.claim))).map(|(b, _)| *b);
                    if let Some(b) = pick {
                        let holders = self.stats.get(b.claim as usize).map(|s| s.holders as u32).unwrap_or(1);
                        let own = b.src == v || b.src == NOBODY || b.conf >= 70;
                        let s = Slots { claim: b.claim, src: b.src, n: holders, ..Default::default() };
                        if self.reply(v, "rumor", if own { "own" } else { "claim" }, &s, salt, ops) { return; }
                    }
                }
                1 => {
                    if let Some(f) = self.factions.iter().find(|f| f.alive && f.kind == FactionKind::Feud) { let extra = [("feud", format!("the {}", f.name))]; let s = Slots { extra: &extra, ..Default::default() }; if self.reply(v, "rumor", "feud", &s, salt, ops) { return; } }
                }
                2 => {
                    if let Some((fi, f)) = self.factions.iter().enumerate().find(|(_, f)| f.alive && f.kind == FactionKind::Religion) { let n = self.people.iter().filter(|p| p.faith == fi as u8).count() as u32; let extra = [("faith", f.name.clone())]; let s = Slots { n, extra: &extra, ..Default::default() }; if self.reply(v, "rumor", "faith", &s, salt, ops) { return; } }
                }
                3 => {
                    // What they heard you did.
                    let m = self.people[v as usize].mem.iter().filter(|m| m.who == Term::YOU && m.kind != MemKind::Told && m.src < PLAYER && now.saturating_sub(m.tick) < self.hticks * 48).max_by_key(|m| m.weight).copied();
                    if let Some(m) = m { let s = Slots { mem: Some(m), src: m.src, ..Default::default() }; if self.reply(v, "rumor", "deed", &s, salt, ops) { return; } }
                }
                _ => {
                    // A hint at somebody else's secret, for those who like to talk or like you.
                    if aff >= 10 || self.people[v as usize].traits[TALKATIVE] >= 70 {
                        let n = self.people.len() as u64;
                        let start = hash2(self.seed ^ self.day as u64 ^ salt, v as u64) % n.max(1);
                        let pick = (0..n).map(|i| ((start + i) % n) as Vid).find(|o| *o != v && !self.people[*o as usize].dead && self.people[v as usize].affinity(*o) < 50 && self.secret_of(&self.people[*o as usize]).is_some_and(|s| !s.0.hint.is_empty()));
                        if let Some(o) = pick && let Some((s, _)) = self.secret_of(&self.people[o as usize]) {
                            let extra = [("hint", s.hint.replace("{name}", self.first_name(o)))];
                            let sl = Slots { who: self.vid_term(o), extra: &extra, ..Default::default() };
                            if self.reply(v, "rumor", "hint", &sl, salt, ops) { return; }
                        }
                    }
                }
            }
        }
        self.reply(v, "rumor", "none", &Slots::default(), salt, ops);
    }

    fn answer_about(&mut self, v: Vid, t: Term, parsed: &Parsed, w: &dyn WorldRead, salt: u64, opinion: bool, ops: &mut Vec<Op>) {
        let reg = w.registry(); let me = self.vid_term(v);
        if t.is_none() {
            let extra = [("word", parsed.word.clone().unwrap_or_default())];
            let s = Slots { extra: &extra, ..Default::default() };
            if !self.reply(v, "confused", "word", &s, salt, ops) { self.reply(v, "about", "unknown", &Slots::default(), salt, ops); }
            return;
        }
        if t == Term::YOU { self.answer_me(v, salt, ops); return; }
        if t == me { self.reply(v, "about", "self", &Slots::default(), salt, ops); return; }
        // What they believe about it comes first.
        let p = &self.people[v as usize];
        let held = p.beliefs.iter().filter(|b| b.held()).filter_map(|b| self.claims.get(b.claim as usize).map(|r| (*b, r.claim))).filter(|(_, c)| c.subj == t && (opinion || c.subj.kind != TermKind::Person || c.pred.is_charge())).max_by_key(|(b, c)| (b.conf as u32 + if c.pred.is_charge() { 30 } else { 0 }, std::cmp::Reverse(b.claim)));
        if let Some(o) = self.vid_of_key(t.key).filter(|_| t.kind == TermKind::Person) {
            let rel = self.rel_of(v, o);
            let mem = p.mem.iter().filter(|m| m.who == t).max_by_key(|m| m.weight).copied();
            if let Some((b, _)) = held && (salt.is_multiple_of(2) || opinion) { let s = Slots { belief: b.claim, src: b.src, who: t, subj: t, ..Default::default() }; if self.reply(v, "about", if b.src == v || b.src == NOBODY { "belief_own" } else { "belief" }, &s, salt, ops) { return; } }
            let why = if rel.tie.is_some() && rel.flags & (R_KIN | R_SPOUSE) != 0 { "kin" } else if rel.affinity >= 30 { "like" } else if rel.affinity <= -20 { "dislike" } else { "neutral" };
            let s = Slots { who: t, subj: t, mem, ..Default::default() };
            if !self.reply(v, "about", why, &s, salt, ops) { self.reply(v, "about", "neutral", &s, salt, ops); }
            return;
        }
        let props = self.cache.lex.props(t, reg);
        let has_lore = self.cache.lex.info(t).and_then(|i| i.def).is_some_and(|d| !data().terms[d as usize].lore.is_empty());
        let nature = if props.get(Prop::Aggressive) >= 50 || props.get(Prop::Dread) >= 40 { "danger" } else if props.get(Prop::Value) >= 40 { "value" } else if props.get(Prop::Edible) >= 15 { "food" } else if props.get(Prop::Glow) >= 40 { "glow" } else { "plain" };
        // Someone with their own way of putting it uses it.
        let key = self.people[v as usize].key;
        let per = self.people[v as usize].persona; let _ = key;
        let own = |why: &str| data().personas.get(per as usize).is_some_and(|x| x.lines.iter().any(|l| l.a.as_str() == "about" && l.w.as_str() == why));
        let (own_nature, own_lore) = (own(nature), own("lore"));
        let s = Slots { subj: t, ..Default::default() };
        if own_nature && salt % 4 != 3 && self.reply(v, "about", nature, &s, salt, ops) { return; }
        if has_lore && own_lore && salt % 4 != 3 && self.reply(v, "about", "lore", &s, salt, ops) { return; }
        if let Some((b, _)) = held {
            let s = Slots { belief: b.claim, src: b.src, subj: t, ..Default::default() };
            let old = self.claims.get(b.claim as usize).is_some_and(|r| r.old) && (b.src == NOBODY || b.src == v);
            if self.reply(v, "about", if old { "old" } else if b.src == v || b.src == NOBODY { "belief_own" } else { "belief" }, &s, salt, ops) { return; }
        }
        let why = if has_lore && salt % 3 != 2 { "lore" } else if nature != "plain" { nature } else if has_lore { "lore" } else if t.kind == TermKind::Coined { "unknown" } else { "plain" };
        if !self.reply(v, "about", why, &s, salt, ops) { self.reply(v, "about", "plain", &s, salt, ops); }
    }

    fn answer_where(&mut self, v: Vid, t: Term, parsed: &Parsed, w: &dyn WorldRead, salt: u64, ops: &mut Vec<Op>) {
        let me = self.vid_term(v); let pos = self.people[v as usize].pos;
        if t.is_none() { let extra = [("word", parsed.word.clone().unwrap_or_default())]; let s = Slots { extra: &extra, ..Default::default() }; if !self.reply(v, "confused", "word", &s, salt, ops) { self.reply(v, "where", "unknown", &Slots::default(), salt, ops); } return; }
        if t == me || t == Term::YOU { self.reply(v, "where", if t == me { "self" } else { "here" }, &Slots::default(), salt, ops); return; }
        let slots_for = |at: BlockPos| [("dir", compass(pos, at).to_string()), ("dist", paces((at.dist2(pos) as f32).sqrt()))];
        match t.kind {
            TermKind::Creature => {
                let mut near = std::mem::take(&mut self.cache.near); near.clear();
                w.near(pos.center(), 64.0, 32, &mut near);
                let hit = near.iter().find(|e| e.kind == Kinds::CREATURE && e.species == t.key).map(|e| BlockPos::from_vec(e.pos));
                self.cache.near = near;
                match (hit, self.place_of(t)) {
                    (Some(at), _) => { let extra = slots_for(at); let s = Slots { subj: t, extra: &extra, ..Default::default() }; self.reply(v, "where", "saw", &s, salt, ops); }
                    // None in sight, but everyone knows where they come from.
                    (None, Some(at)) => { let extra = slots_for(at); let s = Slots { subj: t, extra: &extra, ..Default::default() }; self.reply(v, "where", "haunt", &s, salt, ops); }
                    (None, None) => { let s = Slots { subj: t, ..Default::default() }; self.reply(v, "where", "unknown", &s, salt, ops); }
                }
            }
            TermKind::Person => {
                let Some(o) = self.vid_of_key(t.key) else { self.reply(v, "where", "unknown", &Slots::default(), salt, ops); return; };
                let op = &self.people[o as usize];
                let at = if op.activity == Activity::Sleep { op.home } else { op.pos };
                let mut extra: Vec<(&str, String)> = slots_for(at).into_iter().collect(); extra.push(("place", self.activity_place(o).to_string()));
                let s = Slots { who: t, subj: t, extra: &extra, ..Default::default() };
                self.reply(v, "where", if op.activity == Activity::Sleep { "asleep" } else { "person" }, &s, salt, ops);
            }
            TermKind::Item | TermKind::Block if t.thing().is_some_and(|th| self.seller_of(th, NOBODY).is_some()) => {
                let o = self.seller_of(t.thing().unwrap(), NOBODY).unwrap();
                let at = self.people[o as usize].work;
                let mut extra: Vec<(&str, String)> = slots_for(at).into_iter().collect(); extra.push(("seller", if o == v { "I".to_string() } else { self.first_name(o).to_string() }));
                let s = Slots { thing: t, subj: t, extra: &extra, ..Default::default() };
                if !self.reply(v, "where", "seller", &s, salt, ops) { self.reply(v, "where", "unknown", &s, salt, ops); }
            }
            _ => match self.place_of(t) {
                Some(at) => { let d2 = at.dist2(pos); let extra = slots_for(at); let s = Slots { subj: t, extra: &extra, ..Default::default() }; self.reply(v, "where", if d2 <= 64 { "here" } else if d2 <= 90 * 90 { "near" } else { "far" }, &s, salt, ops); }
                None => { let s = Slots { subj: t, ..Default::default() }; if self.visible(t) && self.reply(v, "about", "lore", &s, salt, ops) { return; } self.reply(v, "where", "unknown", &s, salt, ops); }
            },
        }
    }

    /// The heart of it: a claim told to one villager.
    fn told_claim(&mut self, v: Vid, c: Claim, w: &dyn WorldRead, salt: u64, ops: &mut Vec<Op>) {
        let now = self.now; let reg = w.registry(); let me = self.vid_term(v);
        let c = Self::canon(c);
        self.player.claims += 1;
        if self.player.first_subject.is_none() && !matches!(c.subj.kind, TermKind::Player | TermKind::Person) { self.player.first_subject = c.subj; }
        let rel = self.rel_of(v, PLAYER); let (aff, fear) = (rel.affinity as i32, rel.fear as i32);
        // Said about the listener: a compliment, an insult, or an accusation.
        if c.subj == me {
            if c.pred.is_charge() || matches!(c.pred, Pred::Owns | Pred::Loves | Pred::Causes) {
                let p = &self.people[v as usize];
                let secret = self.secret_of(p);
                let matches_secret = secret.is_some_and(|(s, vk)| s.facts.iter().any(|f| { let t = f.replace("{self}", p.key.as_str()).replace("{victim}", vk.as_str()); self.claim_from_topic(&t).is_some_and(|fc| fc.pred == c.pred && !c.neg && (c.obj.is_none() || fc.obj.is_none() || fc.obj == c.obj || fc.what == c.obj || fc.obj == c.what)) }));
                let knows = p.secret_state & S_PLAYER_KNOWS != 0;
                if matches_secret && !c.neg && (aff >= 40 || fear >= 60 || knows) && let Some((s, _)) = secret {
                    let pm = &mut self.people[v as usize]; pm.secret_state |= S_CONFESSED | S_PLAYER_KNOWS; pm.confess_day = self.day + 1;
                    self.refresh_facts(v);
                    if s.confess.is_empty() { self.reply(v, "confess", "", &Slots::default(), salt, ops); } else { self.utter(v, tidy(&s.confess), true, ops); }
                    let r = self.rel_mut(v, PLAYER); r.trust = (r.trust + 5).min(100);
                    self.people[v as usize].convo.readout = format!("{} confessed.", self.first_name(v));
                } else if c.neg { self.praised(v, salt, ops); }
                else {
                    let bold = self.people[v as usize].traits[BOLD] >= 60;
                    let why = if matches_secret { "secret" } else if bold { "angry" } else if self.people[v as usize].traits[KIND] >= 60 { "laugh" } else { "" };
                    if !matches_secret { self.affect(v, PLAYER, -6, -2, 0); } else { self.people[v as usize].add_need(SAFETY, -15); }
                    self.reply(v, "deny", why, &Slots::default(), salt, ops);
                    self.people[v as usize].convo.readout = format!("{} denies it.", self.first_name(v));
                }
                return;
            }
            let nice = matches!(c.pred, Pred::IsWise | Pred::IsFriend | Pred::IsGod | Pred::IsLucky | Pred::IsSacred | Pred::Helped | Pred::IsSafe | Pred::IsValuable) != c.neg;
            if nice { self.praised(v, salt, ops); } else { self.insulted(v, salt, ops); }
            return;
        }
        let cid = self.claim_id(c, PLAYER, now, NO_CLAIM, false);
        if cid == NO_CLAIM { self.reply(v, "confused", "", &Slots::default(), salt, ops); return; }
        let before = self.people[v as usize].conf(cid);
        let visible = self.visible(c.subj);
        let h = self.hear(v, PLAYER, cid, HearCtx { sermon: false, far: false, visible }, reg);
        self.recount(cid);
        let st = self.stats[cid as usize]; let pop = self.population();
        let text = self.claim_text(&c, NOBODY, NOBODY);
        ops.push(Op::Emit(Box::new(Event { tick: w.tick(), pos: self.people[v as usize].pos, actor: EntityId::PLAYER, kind: EventKind::ClaimMade { topic: Self::wire_topic(&c), text: cap(&text), believed: h.conf } })));
        // A victim who half believes it sits up to catch the thief. The one who really does it.
        if c.pred == Pred::Stole && c.obj == me && h.conf >= 30 {
            let key = self.people[v as usize].key;
            if let Some(t) = (0..self.people.len() as Vid).find(|t| self.secret_of(&self.people[*t as usize]).is_some_and(|s| s.1 == key && s.0.facts.iter().any(|f| f.starts_with("stole")))) { self.people[v as usize].watch = t; }
        }
        // You owning up to something is its own kind of news.
        let confession = c.subj == Term::YOU && c.pred.is_charge() && !c.neg;
        if confession { self.affect(v, PLAYER, if c.obj == me { -30 } else { -10 }, 5, 5); }
        let who = if c.subj.kind == TermKind::Person { c.subj } else if c.obj.kind == TermKind::Person && c.obj != me { c.obj } else { Term::NONE };
        let other_holder = (0..self.people.len() as Vid).find(|o| *o != v && self.people[*o as usize].conf(cid) >= 30).unwrap_or(NOBODY);
        let doubter = (0..self.people.len() as Vid).filter(|o| *o != v && self.people[*o as usize].conf(cid) < 30).min_by_key(|o| (self.people[*o as usize].conf(cid), *o)).map(|o| self.first_name(o).to_string()).unwrap_or_default();
        let lie = self.people[v as usize].mem.iter().find(|m| m.kind == MemKind::Lied && m.who == Term::YOU).and_then(|m| self.claims.get(m.claim as usize)).map(|r| self.claim_text(&r.claim, v, PLAYER)).unwrap_or_default();
        let extra = [("doubter", doubter), ("lie", lie)];
        let opp_src = self.people[v as usize].belief(h.opp).map(|b| b.src).unwrap_or(NOBODY);
        let mut s = Slots { claim: cid, subj: c.subj, obj: c.obj, who, mem: h.mem, belief: h.opp, src: if h.opp != NO_CLAIM { opp_src } else { other_holder }, thing: c.what, extra: &extra, ..Default::default() };
        let child = self.people[v as usize].is_child();
        let (act, why): (&str, &str) = if before >= 70 { ("agree", if (st.strong as u32) * 2 < pop { "preach" } else { "" }) }
            else if confession { ("believe", "confession") }
            else if h.delta >= 25 {
                ("believe", match h.why { Why::Victim => "victim", Why::True => "true", Why::Sky => "sky", Why::Devout => "devout", Why::Heard => "heard", Why::Sacred => "sacred", _ if child => "child", _ if c.pred.is_charge() && who.is_some() => "accuse", _ => "" })
            } else {
                // Short of belief: say what stood in the way. Half-persuaded people with no particular objection will think about it.
                let mild = h.delta >= 10;
                match h.why {
                    Why::Grudge => { s.mem = self.top_bad_mem(v); ("reject", "grudge") }
                    Why::Liar => ("reject", "liar"),
                    Why::SelfClaim => (if h.delta < -5 { "reject" } else { "doubt" }, "self"),
                    Why::Memory => ("doubt", "memory"), Why::Opp => ("doubt", "opp"), Why::NothingLost => ("doubt", "nothing_lost"),
                    Why::Friend => ("doubt", "friend"), Why::FriendLoss => ("doubt", "friend_loss"), Why::Coined => ("doubt", "coined"),
                    Why::Repeat if !mild => ("doubt", "repeat"), Why::Skeptic if !c.pred.is_charge() => ("doubt", "skeptic"),
                    _ if mild => ("consider", if c.pred.is_charge() && who.is_some() { "accuse" } else if c.pred.is_faith() { "faith" } else { "" }),
                    _ => if h.delta < -20 { ("reject", "") } else { ("doubt", "trust") },
                }
            };
        if !self.reply(v, act, why, &s, salt, ops) && !self.reply(v, act, "", &s, salt, ops) { self.reply(v, "doubt", "trust", &s, salt, ops); }
        if matches!(why, "friend" | "friend_loss") { self.affect(v, PLAYER, -3, 0, 0); }
        // They cannot keep it to themselves.
        if h.delta >= 10 || before >= 70 { self.people[v as usize].eager = cid; self.people[v as usize].talk_cd = self.people[v as usize].talk_cd.min(now + 40); }
        let name = self.first_name(v).to_string();
        let against = self.people[v as usize].conf(h.opp) > h.conf;
        let verdict = if before >= 70 { "already holds this" } else if h.conf >= 70 { "is convinced" } else if against && h.delta <= 0 { "holds the opposite" } else if h.conf >= 30 { "believes this" } else if h.delta > 0 { "is not sure" } else { "does not believe it" };
        self.people[v as usize].convo.readout = format!("{name} {verdict} ({}). {} of {} in {}.", h.conf, st.holders, pop, self.village);
        let p = &mut self.people[v as usize]; p.convo.last_claim = cid; p.convo.last_delta = h.delta.clamp(-127, 127) as i8;
    }

    /// The card sent to the AI for a nicer wording of a line already said. Holds nothing secret and nothing about the player's machine.
    fn ai_card(&self, v: Vid, intent: &str) -> (String, String) {
        let p = &self.people[v as usize]; let d = data();
        let tic = d.personas.get(p.persona as usize).map(|x| x.tic.text.clone()).unwrap_or_default();
        let persona = format!("{}, {}, {} of {}. Voice: {}. Verbal tic: {}. {} Traits (0-100): bold {}, kind {}, curious {}, devout {}, greedy {}, talkative {}. Mood: {}.",
            p.name, p.age, self.job_of(v).name.to_lowercase(), self.village, p.voice, if tic.is_empty() { "none" } else { &tic }, p.bio, p.traits[0], p.traits[1], p.traits[2], p.traits[3], p.traits[4], p.traits[5], p.mood.word());
        let mut mems: Vec<&Memory> = p.mem.iter().collect(); mems.sort_by(|a, b| b.weight.cmp(&a.weight).then(b.tick.cmp(&a.tick)));
        let mems: Vec<String> = mems.iter().filter_map(|m| self.mem_text(v, m, PLAYER)).take(3).collect();
        let mut bel: Vec<&Belief> = p.beliefs.iter().filter(|b| b.held()).collect(); bel.sort_by(|a, b| b.conf.cmp(&a.conf).then(a.claim.cmp(&b.claim)));
        let bel: Vec<String> = bel.iter().filter_map(|b| self.claims.get(b.claim as usize).map(|c| format!("{} ({})", self.claim_text(&c.claim, v, PLAYER), b.conf))).take(3).collect();
        let r = self.rel_of(v, PLAYER);
        let context = format!("Player intent: {intent}. Remembers: {}. Believes: {}. Toward the player: affinity {}, trust {}, fear {}{}. Calls the player: {}.",
            if mems.is_empty() { "nothing much".into() } else { mems.join("; ") }, if bel.is_empty() { "nothing unusual".into() } else { bel.join("; ") }, r.affinity, r.trust, r.fear, if r.flags & R_GRUDGE != 0 { ", holds a grudge" } else { "" }, self.address(v, 1));
        (ws_types::text::clean(&persona, 600), ws_types::text::clean(&context, 700))
    }
}
