//! What villagers make of what happens in front of them: deeds become memories, memories move relations,
//! and things seen confirm or break what was only said.
use crate::{model::*, voice::*, MindState};
use ws_types::*;

impl MindState {
    fn witness_mem(&mut self, list: &[Vid], m: Memory) { for &v in list { self.remember(v, m); } }
    /// A villager-owned thing near this spot: (owner, what it is).
    fn owner_at(&self, at: BlockPos, block: Sym, reg: &Registry) -> Option<Vid> {
        let def = reg.block_by_key(block)?;
        let built = def.tags.iter().any(|t| matches!(t.as_str(), "built" | "crop" | "station" | "light" | "cloth"));
        if !built { return None; }
        let near = |p: BlockPos| { let (x, z, y) = ((p.x - at.x).abs(), (p.z - at.z).abs(), (p.y - at.y).abs()); x <= 6 && z <= 6 && y <= 8 };
        self.people.iter().position(|p| near(p.home) || near(p.work)).map(|i| i as Vid)
    }
    /// A named place within reach of this spot ("the Founder's Oak"), for taboos about places.
    fn place_at(&self, at: BlockPos) -> Term {
        for t in &crate::data::data().terms {
            if t.kind != TermKind::Place { continue; }
            let term = Term::new(TermKind::Place, t.key);
            if let Some(p) = self.place_of(term) && (p.x - at.x).abs() <= 6 && (p.z - at.z).abs() <= 6 { return term; }
        }
        Term::NONE
    }
    /// Harm done to something the witnesses hold dear or have forbidden.
    fn offence(&mut self, subjects: &[Term], act: &str, at: BlockPos, tick: u64, ops: &mut Vec<Op>) -> bool {
        let mut ws = ArrayVec::new(); self.witnesses(at, 24, &mut ws);
        let mut scolded = false; let now = self.now;
        for v in ws {
            let mut worst: Option<(i32, &'static str, Term, Term)> = None;
            for &s in subjects {
                if s.is_none() { continue; }
                for b in self.people[v as usize].beliefs.iter().filter(|b| b.conf >= 50) {
                    let Some(r) = self.claims.get(b.claim as usize) else { continue; };
                    if r.claim.subj != s || r.claim.neg { continue; }
                    let hit = match r.claim.pred {
                        Pred::IsGod => Some((-30, "sacred", Term::NONE)), Pred::IsSacred => Some((-10, "sacred", Term::NONE)),
                        Pred::IsFriend if act == "kill" => Some((-20, "kill", Term::NONE)),
                        Pred::IsForbidden if r.claim.what.is_none() || r.claim.what.key.as_str() == act || (act == "kill" && r.claim.what.key.as_str() == "cut") || (act == "cut" && r.claim.what.key.as_str() == "break") || (act == "break" && matches!(r.claim.what.key.as_str(), "cut" | "dig" | "touch" | "take")) => Some((-10, "forbidden", r.claim.what)),
                        _ => None,
                    };
                    if let Some((d, why, what)) = hit && worst.is_none_or(|w| d < w.0) { worst = Some((d, why, s, what)); }
                }
            }
            let Some((d, why, subj, what)) = worst else { continue; };
            self.affect(v, PLAYER, d, -5, 0);
            self.remember(v, Memory { tick: now, kind: MemKind::Insulted, who: Term::YOU, what: subj, weight: 40, valence: -30, src: NOBODY, ..Default::default() });
            if !scolded { let s = Slots { subj, thing: what, ..Default::default() }; scolded = self.exclaim(v, "scold", why, &s, tick, ops); }
        }
        scolded
    }

    /// "I will never hurt the wolves", and then you did: everyone you gave your word to counts it broken.
    fn broke_word(&mut self, subjects: &[Term], tick: u64, ops: &mut Vec<Op>) {
        let now = self.now;
        for v in 0..self.people.len() as Vid {
            let Some(pr) = self.people[v as usize].promise.filter(|p| p.kind == PromiseKind::Spare && p.what.is_some() && subjects.contains(&p.what)) else { continue; };
            self.people[v as usize].promise = None;
            self.remember(v, Memory { tick: now, kind: MemKind::Broke, who: Term::YOU, what: pr.what, weight: 70, valence: -40, src: NOBODY, ..Default::default() });
            { let r = self.rel_mut(v, PLAYER); r.trust = r.trust.saturating_sub(25); }
            self.affect(v, PLAYER, -15, 0, 0);
            let extra = [("what", self.term_name(pr.what, pr.what.kind == TermKind::Creature))];
            self.exclaim(v, "promise", "broken", &Slots { thing: pr.what, extra: &extra, ..Default::default() }, tick, ops);
        }
    }

    pub(crate) fn on_event(&mut self, e: &Event, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let now = self.now; let tick = w.tick(); let reg = w.registry();
        let by_player = e.actor == EntityId::PLAYER;
        let mut ws: ArrayVec<Vid, 16> = ArrayVec::new();
        match &e.kind {
            EventKind::Said { to, words } if by_player => {
                // Said to nobody in particular: whoever is nearest and awake takes it as meant for them.
                let v = self.vid(*to).or_else(|| if to.is_none() { self.witnesses(e.pos, 8, &mut ws); ws.first().copied() } else { None });
                if let Some(v) = v { self.player_says(v, words, w, ops); }
            }
            EventKind::Gave { to, thing, count } if by_player => { if let Some(v) = self.vid(*to).filter(|v| !self.people[*v as usize].dead) { if self.famous_given(v, *thing) { self.lent(v, *thing, tick, ops); } else { self.gift(v, *thing, *count, w, ops); } } }
            EventKind::Traded { with, thing } if by_player => {
                if let Some(v) = self.vid(*with) {
                    self.affect(v, PLAYER, 2, 1, 0); self.player.trades = self.player.trades.saturating_add(1);
                    self.remember(v, Memory { tick: now, kind: MemKind::Traded, who: Term::YOU, what: Term::of_thing(*thing), weight: 10, valence: 5, src: NOBODY, ..Default::default() });
                    let job = self.job_of(v);
                    if let Some(i) = job.sells.iter().position(|t| t == thing) && i < 4 { let s = &mut self.people[v as usize].stock[i]; *s = s.saturating_sub(1); }
                    self.people[v as usize].add_need(COMPANY, 8);
                }
            }
            EventKind::Stole { from, thing } if by_player => {
                let what = Term::of_thing(*thing);
                let value = reg.props(*thing).get(Prop::Value).max(2) as u16;
                self.witnesses(e.pos, 16, &mut ws);
                let victim = self.vid(*from).or_else(|| self.people.iter().position(|p| p.home.dist2(e.pos) <= 64 || p.work.dist2(e.pos) <= 64).map(|i| i as Vid));
                if let Some(v) = victim {
                    self.remember(v, Memory { tick: now, kind: MemKind::Robbed, who: Term::YOU, what: Term::NONE, weight: 85, valence: -50, src: NOBODY, ..Default::default() });
                    { let r = self.rel_mut(v, PLAYER); r.loss = r.loss.saturating_add(value); }
                    self.affect(v, PLAYER, -35, -30, 0);
                    let c = Claim::new(Term::YOU, Pred::Stole).about(self.vid_term(v)).with(what);
                    if self.facts.len() < 96 { self.facts.push(Fact { claim: Self::canon(c), tick: now, by: PLAYER, ongoing: false }); }
                    if ws.contains(&v) { let id = self.claim_id(c, v, now, NO_CLAIM, false); if id != NO_CLAIM { self.set_conf(v, id, 90, v); } self.exclaim(v, "scold", "steal", &Slots::default(), tick, ops); }
                    for &o in ws.iter().filter(|o| **o != v) { self.affect(o, PLAYER, -17, -15, 0); self.remember(o, Memory { tick: now, kind: MemKind::Robbed, who: Term::YOU, what: self.vid_term(v), weight: 50, valence: -20, src: NOBODY, ..Default::default() }); }
                }
            }
            EventKind::Hurt { who, species, amount, .. } => {
                if let Some(v) = self.vid(*who) {
                    self.witnesses(e.pos, 16, &mut ws);
                    if by_player {
                        // Hit: -30 affinity, -20 trust, +30 fear, a memory that does not fade. Unkind people take it harder.
                        let scale = (150 - self.people[v as usize].traits[KIND] as i32).max(60);
                        self.remember(v, Memory { tick: now, kind: MemKind::Harmed, who: Term::YOU, what: Term::NONE, weight: 80, valence: -60, src: NOBODY, ..Default::default() });
                        { let r = self.rel_mut(v, PLAYER); r.loss = r.loss.saturating_add(10 + *amount / 2); }
                        self.affect(v, PLAYER, -30 * scale / 100, -20, 30);
                        self.people[v as usize].add_need(SAFETY, -40); self.alarm();
                        self.player.hits = self.player.hits.saturating_add(1); self.hit_name = self.people[v as usize].first.clone();
                        let hurt = self.vid_term(v); self.broke_word(&[hurt], tick, ops);
                        self.people[v as usize].bark_cd = 0; self.exclaim(v, "scold", "hit_me", &Slots::default(), tick, ops);
                        let me = self.vid_term(v); let first = self.player.hits == 1;
                        let kin: ArrayVec<Vid, 8> = self.people[v as usize].rel.iter().filter(|r| r.flags & (R_KIN | R_SPOUSE) != 0 && r.other < PLAYER).map(|r| r.other).collect();
                        for &o in ws.iter().filter(|o| **o != v) {
                            if kin.contains(&o) { continue; }
                            self.affect(o, PLAYER, -15, -10, 15); self.people[o as usize].add_need(SAFETY, -30);
                            self.remember(o, Memory { tick: now, kind: MemKind::Harmed, who: Term::YOU, what: me, weight: 50, valence: -30, src: NOBODY, ..Default::default() });
                        }
                        if let Some(&o) = ws.iter().find(|o| **o != v) { let s = Slots { who: me, ..Default::default() }; self.people[o as usize].bark_cd = 0; self.exclaim(o, if first { "bark" } else { "scold" }, if first { "doors" } else { "hit" }, &s, tick, ops); }
                    } else if let Some(a) = w.entity(e.actor).filter(|a| a.kind == Kinds::CREATURE) {
                        // A beast did it: fear, and proof about its kind for everyone who saw.
                        let kind = Term::new(TermKind::Creature, a.species); self.alarm();
                        let mut all: ArrayVec<Vid, 16> = ws.clone(); if !all.contains(&v) && !all.is_full() { all.push(v); }
                        let mut out = Vec::new();
                        for &o in &all {
                            self.remember(o, Memory { tick: now, kind: if o == v { MemKind::Harmed } else { MemKind::SawKill }, who: kind, what: if o == v { Term::NONE } else { self.vid_term(v) }, weight: if o == v { 80 } else { 50 }, valence: -50, src: NOBODY, ..Default::default() });
                            self.people[o as usize].add_need(SAFETY, -40);
                            let test = move |c: &Claim| -> i8 { if c.subj != kind || c.neg { 0 } else if matches!(c.pred, Pred::IsFriend | Pred::IsSafe) { -1 } else if matches!(c.pred, Pred::IsDangerous | Pred::IsEnemy) { 1 } else { 0 } };
                            self.evidence(o, &test, Some(Claim::new(kind, Pred::IsDangerous)), &mut out);
                        }
                        self.flush_evidence(out, tick, ops);
                    }
                } else if by_player && species.is_some() {
                    let kind = Term::new(TermKind::Creature, *species);
                    self.offence(&[kind], "kill", e.pos, tick, ops);
                    self.broke_word(&[kind], tick, ops);
                }
            }
            EventKind::Killed { who, species } => {
                let dead = self.vid(*who).filter(|d| !self.people[*d as usize].dead);
                self.witnesses(e.pos, 24, &mut ws);
                if let Some(d) = dead {
                    // One of their own. Everyone who cared carries it. Who did it is only known if somebody saw.
                    let dt = self.vid_term(d);
                    let seen = ws.iter().any(|o| *o != d);
                    let by = if by_player { PLAYER } else { self.vid(e.actor).unwrap_or(NOBODY) };
                    let mut told: ArrayVec<Vid, 64> = ArrayVec::new();
                    for o in 0..self.people.len() as Vid {
                        if o == d { continue; }
                        let aff = self.rel_of(o, d).affinity as i32; let kin = self.rel_of(o, d).flags & (R_KIN | R_SPOUSE | R_FRIEND) != 0;
                        self.remember(o, Memory { tick: now, kind: MemKind::Death, who: dt, what: Term::NONE, weight: if kin || aff >= 40 { 90 } else { 50 }, valence: -60, src: NOBODY, ..Default::default() });
                        if by_player && seen && (kin || aff >= 40 || ws.contains(&o)) {
                            let _ = told.try_push(o);
                            self.remember(o, Memory { tick: now, kind: MemKind::Harmed, who: Term::YOU, what: dt, weight: 100, valence: -80, src: NOBODY, ..Default::default() });
                            { let r = self.rel_mut(o, PLAYER); r.loss = r.loss.saturating_add(200); }
                            if kin || aff >= 40 { self.affect(o, PLAYER, -80, -60, 40); } else { self.affect(o, PLAYER, -40, -30, 40); }
                        }
                        if ws.contains(&o) { self.people[o as usize].add_need(SAFETY, -40); }
                    }
                    if by_player { let c = Claim::new(Term::YOU, Pred::Killed).about(dt); if self.facts.len() < 96 { self.facts.push(Fact { claim: c, tick: now, by: PLAYER, ongoing: false }); } let id = self.claim_id(c, PLAYER, now, NO_CLAIM, false); if id != NO_CLAIM { for &o in &told { let saw = ws.contains(&o); self.set_conf(o, id, if saw { 100 } else { 85 }, if saw { o } else { ws.iter().copied().find(|x| *x != d).unwrap_or(o) }); if let Some(b) = self.people[o as usize].beliefs.iter_mut().find(|b| b.claim == id) { b.flags |= B_ACTED | if saw { B_SEEN } else { 0 }; } } self.recount(id); } }
                    else if by < PLAYER && seen { let c = Claim::new(self.vid_term(by), Pred::Killed).about(dt); let id = self.claim_id(c, NOBODY, now, NO_CLAIM, false); if id != NO_CLAIM { for &o in ws.iter().filter(|o| **o != d && **o != by) { self.set_conf(o, id, 100, o); self.charge_lands(o, id); } self.recount(id); } }
                    { let p = &mut self.people[d as usize]; p.loaded = false; p.activity = Activity::Idle; p.dead = true; }
                    self.on_death(d, by, &ws, w, ops);
                    self.people[d as usize].beliefs.clear();
                } else if species.is_some() {
                    let kind = Term::new(TermKind::Creature, *species);
                    if by_player {
                        match self.player.kills.iter_mut().find(|k| k.0 == *species) { Some(k) => k.1 = k.1.saturating_add(1), None => { let _ = self.player.kills.try_push((*species, 1)); } }
                        let first = self.player.kills.iter().map(|k| k.1 as u32).sum::<u32>() == 1;
                        let scolded = self.offence(&[kind], "kill", e.pos, tick, ops);
                        self.broke_word(&[kind], tick, ops);
                        let n = self.player.kills.iter().find(|k| k.0 == *species).map(|k| k.1).unwrap_or(1);
                        for &o in &ws {
                            self.remember(o, Memory { tick: now, kind: MemKind::SawKill, who: Term::YOU, what: kind, weight: (30 + n * 4).min(70) as u8, valence: -5, src: NOBODY, n, ..Default::default() });
                            // Killing what they fear is a favour.
                            if self.hold(o, kind, &[Pred::IsDangerous, Pred::IsEnemy], 60).is_some() && self.hold(o, kind, &[Pred::IsFriend, Pred::IsSacred, Pred::IsGod], 50).is_none() { self.affect(o, PLAYER, 6, 3, 5); }
                        }
                        if !scolded && let Some(&o) = ws.first() && (first || n % 4 == 0) { self.exclaim(o, "bark", if first { "gasp" } else { "kill" }, &Slots { subj: kind, ..Default::default() }, tick, ops); }
                        if self.facts.len() < 96 && n == 1 { self.facts.push(Fact { claim: Claim::new(Term::YOU, Pred::Killed).about(kind), tick: now, by: PLAYER, ongoing: false }); }
                    } else if let Some(a) = w.entity(e.actor).filter(|a| a.kind == Kinds::CREATURE && a.species != *species) {
                        // A beast took a beast (the wolf and the woolback): those who saw it remember what kind did it.
                        let killer = Term::new(TermKind::Creature, a.species);
                        let mut out = Vec::new();
                        for &o in &ws {
                            self.remember(o, Memory { tick: now, kind: MemKind::SawKill, who: killer, what: kind, weight: 50, valence: -30, src: NOBODY, ..Default::default() });
                            let test = move |c: &Claim| -> i8 { if c.subj != killer || c.neg { 0 } else if matches!(c.pred, Pred::IsFriend | Pred::IsSafe) { -1 } else if matches!(c.pred, Pred::IsDangerous | Pred::IsEnemy) { 1 } else { 0 } };
                            self.evidence(o, &test, None, &mut out);
                        }
                        self.flush_evidence(out, tick, ops);
                    }
                }
            }
            EventKind::BlockBroken { block } if by_player => {
                self.player.dug = self.player.dug.saturating_add(1);
                let what = Term::new(TermKind::Block, *block);
                let place = self.place_at(e.pos);
                let is_log = reg.block_by_key(*block).is_some_and(|d| d.tags.iter().any(|t| matches!(t.as_str(), "trunk" | "wood")));
                if let Some(owner) = self.owner_at(e.pos, *block, reg).filter(|o| self.people[*o as usize].loaded) {
                    // "That's my fence, stranger."
                    let first = !self.people[owner as usize].mem.iter().any(|m| m.kind == MemKind::SawDestroy && m.mine);
                    self.remember(owner, Memory { tick: now, kind: MemKind::SawDestroy, who: Term::YOU, what, weight: 80, valence: -40, src: NOBODY, mine: true, ..Default::default() });
                    { let r = self.rel_mut(owner, PLAYER); r.loss = r.loss.saturating_add(4); }
                    self.affect(owner, PLAYER, if first { -25 } else { -6 }, if first { -10 } else { -2 }, 5);
                    let s = Slots { thing: what, ..Default::default() };
                    if first { self.people[owner as usize].bark_cd = 0; }
                    self.exclaim(owner, "scold", "mine", &s, tick, ops);
                    self.witnesses(e.pos, 16, &mut ws);
                    for &o in ws.iter().filter(|o| **o != owner) { self.remember(o, Memory { tick: now, kind: MemKind::SawDestroy, who: Term::YOU, what, weight: 35, valence: -15, src: NOBODY, ..Default::default() }); if first { self.affect(o, PLAYER, -8, -3, 0); } }
                } else if place.is_some() || is_log {
                    self.offence(&[place, what, Term::new(TermKind::Concept, Sym::new("tree"))], if is_log { "cut" } else { "break" }, e.pos, tick, ops);
                } else if self.player.dug.is_multiple_of(16) {
                    self.witnesses(e.pos, 24, &mut ws);
                    let n = self.player.dug.min(60_000) as u16;
                    self.witness_mem(&ws, Memory { tick: now, kind: MemKind::SawDestroy, who: Term::YOU, what, weight: 25, valence: 0, src: NOBODY, n, ..Default::default() });
                }
            }
            EventKind::TreeFelled { tree, .. } if by_player => {
                self.player.felled = self.player.felled.saturating_add(1);
                let tree_t = Term::new(TermKind::Concept, Sym::new("tree"));
                let place = self.place_at(e.pos);
                let kind = reg.tree(*tree).map(|t| Term::new(TermKind::Block, t.trunk)).unwrap_or(Term::NONE);
                let scolded = self.offence(&[place, kind, tree_t], "cut", e.pos, tick, ops);
                self.broke_word(&[place, kind, tree_t], tick, ops);
                self.witnesses(e.pos, 32, &mut ws);
                let n = self.player.felled.min(60_000) as u16;
                self.witness_mem(&ws, Memory { tick: now, kind: MemKind::SawDestroy, who: Term::YOU, what: tree_t, weight: (25 + n).min(60) as u8, valence: -5, src: NOBODY, n, ..Default::default() });
                if !scolded && n >= 8 && n.is_multiple_of(8) && let Some(&o) = ws.iter().find(|o| self.people[**o as usize].job.as_str() == "woodcutter").or(ws.first()) { self.exclaim(o, "scold", "tree", &Slots::default(), tick, ops); self.affect(o, PLAYER, -4, 0, 0); }
            }
            EventKind::BlockPlaced { block } if by_player => {
                self.player.placed = self.player.placed.saturating_add(1);
                if self.player.top_placed.is_none() || self.player.placed % 8 == 1 { self.player.top_placed = *block; }
                self.witnesses(e.pos, 60, &mut ws);
                if self.player.placed % 12 == 1 { let n = self.player.placed.min(60_000) as u16; self.witness_mem(&ws[..ws.len().min(6)], Memory { tick: now, kind: MemKind::SawBuild, who: Term::YOU, what: Term::new(TermKind::Block, *block), weight: 25, valence: 5, src: NOBODY, n, ..Default::default() }); }
                // The first thing you build: somebody comes to look, and sets one of their own beside it.
                if !self.player.copied_block && let Some(&o) = ws.iter().find(|o| !self.people[**o as usize].grudge(PLAYER) && !matches!(self.people[**o as usize].activity, Activity::Flee | Activity::Hide)) {
                    self.player.copied_block = true;
                    self.copy_job = Some((o, e.pos, *block, now + 300));
                    let p = &mut self.people[o as usize]; p.goal = GoalKind::Seek; p.goal_at = e.pos; p.goal_tick = now + 100;
                    ops.push(Op::Goal { who: p.id, goal: GoalKind::Seek, target: EntityId::NONE, at: e.pos, ticks: 300, speed_pct: 110 });
                }
            }
            EventKind::Planted { crop } if by_player => {
                self.player.planted = self.player.planted.saturating_add(1);
                if self.player.planted % 4 == 1 {
                    self.witnesses(e.pos, 32, &mut ws);
                    let n = self.player.planted.min(60_000) as u16;
                    self.witness_mem(&ws[..ws.len().min(6)], Memory { tick: now, kind: MemKind::SawPlant, who: Term::YOU, what: Term::new(TermKind::Block, *crop), weight: (25 + n / 2).min(50) as u8, valence: 10, src: NOBODY, n, ..Default::default() });
                    for &o in ws.iter().take(3) { if self.people[o as usize].job.as_str() == "farmer" { self.affect(o, PLAYER, 2, 0, 0); } }
                }
            }
            EventKind::BellRung => {
                self.player.bells = self.player.bells.saturating_add(1);
                self.witnesses(e.pos, 48, &mut ws);
                let fresh = now >= self.bell_cd;
                if fresh {
                    // The player's megaphone: everyone within earshot comes, and what is preached gets one hearing.
                    self.bell_until = now + 1200; self.bell_at = e.pos; self.bell_round = now + 200; self.bell_cd = now + self.hticks * 4;
                    self.witness_mem(&ws[..ws.len().min(4)], Memory { tick: now, kind: MemKind::Feast, who: Term::YOU, what: Term::NONE, weight: 20, valence: 0, src: NOBODY, ..Default::default() });
                    if let Some(&o) = ws.first() { self.exclaim(o, "bark", "bell", &Slots::default(), tick, ops); }
                } else if let Some(&o) = ws.first() { self.exclaim(o, "bark", "bell_again", &Slots::default(), tick, ops); for &x in &ws { self.affect(x, PLAYER, -2, 0, 0); } }
            }
            EventKind::Created { thing, .. } if by_player => {
                self.player.made = self.player.made.saturating_add(1); self.player.last_made = reg.name(*thing).to_lowercase();
                self.witnesses(e.pos, 24, &mut ws);
                for &o in &ws { self.people[o as usize].add_need(WONDER, 10); }
                self.witness_mem(&ws, Memory { tick: now, kind: MemKind::SawMiracle, who: Term::YOU, what: Term::of_thing(*thing), weight: 45, valence: 10, src: NOBODY, n: 2, ..Default::default() });
                if let Some(&o) = ws.first() { self.exclaim(o, "bark", "creation", &Slots::default(), tick, ops); }
                if thing.kind == ThingKind::Item && !ws.is_empty() { let name = reg.name(*thing).to_string(); self.fame(*thing, &name, (30 + ws.len() * 4).min(70) as u8); }
            }
            EventKind::Cast { .. } | EventKind::Miscast { .. } if by_player => {
                self.player.casts = self.player.casts.saturating_add(1);
                self.witnesses(e.pos, 24, &mut ws);
                for &o in &ws { self.people[o as usize].add_need(WONDER, 25); }
                self.witness_mem(&ws, Memory { tick: now, kind: MemKind::SawMiracle, who: Term::YOU, what: Term::NONE, weight: 50, valence: 10, src: NOBODY, ..Default::default() });
                if let Some(&o) = ws.first() { self.exclaim(o, "bark", "miracle", &Slots::default(), tick, ops); }
            }
            EventKind::LawBorn { .. } => {
                for p in &mut self.people { p.add_need(WONDER, 15); }
                if let Some(v) = (0..self.people.len() as Vid).find(|v| self.people[*v as usize].near_player) { self.bark(v, "law", &Slots::default(), tick, ops); }
            }
            EventKind::PlayerDied { .. } => { self.player.deaths = self.player.deaths.saturating_add(1); self.died_tick = now; }
            EventKind::Respawned => {
                // People who see you walk about after hearing you died have seen a miracle.
                if self.player.deaths > 0 {
                    self.witnesses(e.pos, 48, &mut ws);
                    for &o in &ws { self.people[o as usize].add_need(WONDER, 25); }
                    self.witness_mem(&ws, Memory { tick: now, kind: MemKind::SawMiracle, who: Term::YOU, what: Term::NONE, weight: 70, valence: 0, src: NOBODY, n: 1, ..Default::default() });
                    if let Some(&o) = ws.first() { self.exclaim(o, "bark", "returned", &Slots::default(), tick, ops); }
                }
            }
            EventKind::Tamed { species, .. } | EventKind::Fed { species, .. } if by_player => {
                // Living proof that the kind can be gentle.
                let kind = Term::new(TermKind::Creature, *species);
                self.witnesses(e.pos, 24, &mut ws);
                let tamed = matches!(e.kind, EventKind::Tamed { .. });
                let mut out = Vec::new();
                for &o in &ws {
                    if !tamed && self.people[o as usize].mem.iter().any(|m| m.kind == MemKind::SawMiracle && m.what == kind && now.saturating_sub(m.tick) < self.hticks * 6) { continue; }
                    self.remember(o, Memory { tick: now, kind: MemKind::SawMiracle, who: Term::YOU, what: kind, weight: 40, valence: 10, src: NOBODY, n: 3, ..Default::default() });
                    let test = move |c: &Claim| -> i8 { if c.subj == kind && !c.neg && matches!(c.pred, Pred::IsFriend | Pred::IsSafe) { 1 } else { 0 } };
                    self.evidence(o, &test, if tamed { Some(Claim::new(kind, Pred::IsFriend)) } else { None }, &mut out);
                }
                self.flush_evidence(out, tick, ops);
                if tamed && let Some(&o) = ws.first() { self.exclaim(o, "bark", "tame", &Slots::default(), tick, ops); }
            }
            EventKind::WeatherStarted(k) => {
                self.weather = *k;
                if matches!(k, WeatherKind::Rain | WeatherKind::Storm) {
                    // It rained after somebody said what brings rain. That is all the proof a village needs.
                    let rain = self.cache.lex.by_key(Sym::new("rain")); let window = self.hticks * 8; let mut said = false;
                    for v in 0..self.people.len() as Vid {
                        let hit = self.people[v as usize].beliefs.iter().position(|b| now.saturating_sub(b.heard_tick) < window && b.flags & B_SEEN == 0 && self.claims.get(b.claim as usize).is_some_and(|r| r.claim.pred == Pred::Causes && !r.claim.neg && r.claim.obj == rain));
                        let Some(i) = hit else { continue; };
                        let (cid, src) = { let b = &mut self.people[v as usize].beliefs[i]; b.conf = (b.conf as u32 + 25).min(100) as u8; b.flags |= B_SEEN; (b.claim, b.src) };
                        if src != NOBODY && src != v { self.affect(v, src, 5, 10, 0); }
                        if !said { let s = Slots { claim: cid, to: NOBODY, ..Default::default() }; said = self.exclaim(v, "bark", "rain_sign", &s, tick, ops); }
                    }
                    if !said && let Some(v) = (0..self.people.len() as Vid).find(|v| self.people[*v as usize].near_player) { self.bark(v, "rain", &Slots::default(), tick, ops); }
                }
            }
            // Hooks raised by laws (content/laws): the village copies you, posts a watch, starts a project of its own.
            EventKind::SignalFired { signal } => {
                let (want, goal, ticks, n): (&str, GoalKind, u32, usize) = match signal.as_str() { "build_like_player" => ("builder", GoalKind::Work, 600, 1), "post_watch" => ("hunter", GoalKind::Guard, self.hticks * 6, 1), "village_project" => ("builder", GoalKind::Work, self.hticks * 3, 3), _ => return };
                let square = self.square;
                let at = if signal.as_str() == "post_watch" { self.bell_at } else { square.offset(6 + (self.day % 5) as i32, 0, 4 - (self.day % 7) as i32) };
                // The right trade first, then the boldest who are up.
                let mut picks: ArrayVec<(u32, Vid), 64> = (0..self.people.len() as Vid).filter(|v| { let p = &self.people[*v as usize]; p.loaded && !p.dead && !p.is_child() && !matches!(p.activity, Activity::Sleep | Activity::Flee | Activity::Hide) })
                    .map(|v| { let p = &self.people[v as usize]; (if p.job.as_str() == want { 1000 } else { 0 } + p.traits[BOLD] as u32, v) }).collect();
                picks.sort_unstable_by(|a, b| b.cmp(a));
                for (i, &(_, v)) in picks.iter().take(n).enumerate() {
                    let p = &mut self.people[v as usize]; p.activity = Activity::Errand; p.act_until = now + ticks; p.errand = (at.offset(i as i32 * 2, 0, 0), goal);
                    ops.push(Op::Goal { who: p.id, goal, target: EntityId::NONE, at: p.errand.0, ticks: ticks.min(60_000) as u16, speed_pct: 100 });
                }
                if let Some(&(_, v)) = picks.first() {
                    if signal.as_str() == "build_like_player" && self.player.top_placed.is_some() && reg.block_ix.contains_key(&self.player.top_placed) {
                        let block = self.player.top_placed;
                        ops.push(Op::SetBlock { at: at.offset(0, 1, 1), to: block, soft: true });
                        let extra = [("thing", reg.name(Thing::block(block)).to_lowercase())];
                        self.exclaim(v, "bark", "copy", &Slots { extra: &extra, ..Default::default() }, tick, ops);
                    } else { self.bark(v, if signal.as_str() == "post_watch" { "night" } else { "work" }, &Slots::default(), tick, ops); }
                }
            }
            EventKind::IdleFor { ticks } if *ticks >= 400 && !self.player.idle_poked => {
                // The world comes to you: the most curious villager in sight walks over and asks.
                let pos = self.player.pos;
                let pick = (0..self.people.len() as Vid).filter(|v| { let p = &self.people[*v as usize]; p.loaded && p.traits[CURIOUS] >= 60 && p.activity != Activity::Sleep && p.pos.dist2(pos) <= 80 * 80 }).max_by_key(|v| (self.people[*v as usize].traits[CURIOUS], std::cmp::Reverse(*v)));
                if let Some(v) = pick {
                    self.player.idle_poked = true; self.poke = Some(v);
                    let p = &mut self.people[v as usize]; p.follow_until = now + 700;
                    ops.push(Op::Goal { who: p.id, goal: GoalKind::Follow, target: EntityId::PLAYER, at: pos, ticks: 700, speed_pct: 110 });
                }
            }
            _ => {}
        }
    }

    /// The player hands something over.
    fn gift(&mut self, v: Vid, thing: Thing, count: u16, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let now = self.now; let tick = w.tick(); let reg = w.registry();
        let props = reg.props(thing); let what = Term::of_thing(thing);
        let value = (props.get(Prop::Value).max(1) as u32 * count.max(1) as u32).min(60_000);
        let food = props.get(Prop::Edible) > 0;
        self.player.gifts = self.player.gifts.saturating_add(1); self.gift_name = self.term_name(what, false);
        let s = Slots { thing: what, ..Default::default() };
        // A thing they think cursed or poisonous is no gift.
        if self.hold(v, what, &[Pred::IsCursed, Pred::IsPoison, Pred::IsForbidden], 50).is_some() { self.affect(v, PLAYER, -4, 0, 0); self.speak(v, "thank", "cursed", &s, tick, 1, true, ops); return; }
        if food { self.people[v as usize].add_need(HUNGER, 40); }
        let mut why = if value >= 40 { "big" } else if food && self.people[v as usize].need(HUNGER) < 80 { "food" } else { "gift" };
        let mut aff = (value as i32 / 2).clamp(1, 20); let mut trust = 3;
        if self.hold(v, what, &[Pred::IsValuable, Pred::IsLucky, Pred::IsSacred], 50).is_some() { aff = (aff * 2).min(25); }
        // What they asked for, or what was promised.
        let asked = self.people[v as usize].request.is_some_and(|r| r.thing == thing);
        if asked {
            let r = self.people[v as usize].request.as_mut().unwrap();
            if count as u32 >= r.qty as u32 { self.people[v as usize].request = None; aff = 25; trust = 15; why = "request"; self.people[v as usize].convo.pending = Pending::None; } else { r.qty -= count as u8; }
        }
        let promised = self.people[v as usize].promise.is_some_and(|p| p.kind == PromiseKind::Bring && (p.what == what || p.what.is_none()));
        if promised { self.people[v as usize].promise = None; trust += 10; self.remember(v, Memory { tick: now, kind: MemKind::Promise, who: Term::YOU, what, weight: 40, valence: 20, src: NOBODY, ..Default::default() }); }
        self.remember(v, Memory { tick: now, kind: if asked { MemKind::Helped } else { MemKind::Gifted }, who: Term::YOU, what, weight: if asked { 70 } else { 30 }, valence: 25, src: NOBODY, ..Default::default() });
        // Enough to mend a grudge: twice what was lost.
        let rel = self.rel_of(v, PLAYER);
        let blood = self.blood(v);
        if let Some(dead) = blood {
            // A death is not bought off. Owned up to, it can be paid down; not owned, the gift is an insult.
            let s = Slots { thing: what, who: self.vid_term(dead), ..Default::default() };
            if rel.owned {
                let left = { let r = self.rel_mut(v, PLAYER); r.loss = r.loss.saturating_sub((value as u16).min(60)); r.loss };
                self.affect(v, PLAYER, aff / 2, 1, -2);
                if left == 0 && self.people[v as usize].grief.0 != GriefForm::Revenge { self.forgive(v, PLAYER, tick, ops); } else { self.speak(v, "thank", "blood_owned", &s, tick, 2, true, ops); }
            } else { self.affect(v, PLAYER, -3, 0, 0); self.speak(v, "thank", "blood", &s, tick, 2, true, ops); }
            return;
        }
        let forgave = rel.flags & R_GRUDGE != 0 && value >= rel.loss as u32 * 2;
        self.affect(v, PLAYER, aff, trust, if asked { -10 } else { -2 });
        if forgave {
            let r = self.rel_mut(v, PLAYER); r.affinity = r.affinity.max(-19); r.flags &= !R_GRUDGE; r.loss = 0;
            let mem = self.people[v as usize].mem.iter().filter(|m| m.who == Term::YOU && m.kind.bad()).max_by_key(|m| m.weight).copied();
            self.speak(v, "thank", "forgive", &Slots { thing: what, mem, ..Default::default() }, tick, 2, true, ops);
        } else if promised && !asked { self.speak(v, "promise", "kept", &s, tick, 3, true, ops); }
        else { self.speak(v, "thank", why, &s, tick, 4, true, ops); }
        // Others nearby think a little better of you too.
        let mut ws: ArrayVec<Vid, 16> = ArrayVec::new(); self.witnesses(self.people[v as usize].pos, 12, &mut ws);
        for &o in ws.iter().filter(|o| **o != v) { self.affect(o, PLAYER, aff / 2, 1, 0); self.remember(o, Memory { tick: now, kind: MemKind::Gifted, who: Term::YOU, what, weight: 20, valence: 10, src: NOBODY, n: v as u16 + 1, ..Default::default() }); }
    }
}
