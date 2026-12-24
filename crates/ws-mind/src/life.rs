//! A villager's day: needs, mood, the schedule, the thing they hide, the village larder, and who they stop to talk to.
use crate::{belief::*, data::*, model::*, voice::*, MindState};
use ws_types::rng::hash2;
use ws_types::*;

const NEED_W: [i32; 6] = [30, 20, 30, 15, 15, 10];
const URGENT: [u8; 6] = [30, 20, 25, 25, 20, 0];

pub(crate) fn in_window(h: f32, from: f32, to: f32) -> bool { (h >= from && h < to) || (h + 24.0 >= from && h + 24.0 < to) }
fn dist2(a: BlockPos, b: BlockPos) -> i64 { let (x, z) = ((a.x - b.x) as i64, (a.z - b.z) as i64); x * x + z * z }

impl MindState {
    pub(crate) fn secret_of(&self, p: &Villager) -> Option<(&'static SecretDef, Sym)> {
        let d = data();
        d.personas.get(p.persona as usize).and_then(|x| x.secret.as_ref()).map(|s| (s, p.victim))
    }
    pub(crate) fn job_of(&self, v: Vid) -> &'static JobDef { let d = data(); &d.jobs[d.job(self.people[v as usize].job) as usize] }
    /// Where a named thing is, if anyone could point at it.
    pub(crate) fn place_of(&self, t: Term) -> Option<BlockPos> {
        match t.kind {
            TermKind::Village => Some(self.square),
            TermKind::Person => self.vid_of_key(t.key).map(|v| self.people[v as usize].pos),
            TermKind::Player => Some(self.player.pos),
            _ => {
                let def = self.cache.lex.info(t)?.def?; let td = &data().terms[def as usize];
                if let Some((x, y, z)) = td.at { return Some(BlockPos::new(x, y, z)); }
                if td.work_of.is_some() { return self.people.iter().find(|p| p.job == td.work_of).map(|p| p.work); }
                None
            }
        }
    }
    fn secret_spot(&self, v: Vid) -> BlockPos {
        let p = &self.people[v as usize];
        let Some((s, _)) = self.secret_of(p) else { return p.home; };
        if let Some((x, y, z)) = s.at { return BlockPos::new(x, y, z); }
        if s.at_work_of.is_some() && let Some(o) = self.people.iter().find(|o| o.job == s.at_work_of) { return o.work; }
        p.home
    }

    /// Say a line as a bubble (or as the reply in the talk box). False when no line fits.
    pub(crate) fn speak(&mut self, v: Vid, act: &str, why: &str, s: &Slots, tick: u64, salt: u64, reply: bool, ops: &mut Vec<Op>) -> bool {
        let Some(said) = self.say(v, act, why, s, tick, salt, reply) else { return false; };
        self.remember_line(v, &said);
        self.utter(v, said.text, reply, ops);
        true
    }
    pub(crate) fn utter(&mut self, v: Vid, text: String, reply: bool, ops: &mut Vec<Op>) {
        let p = &mut self.people[v as usize];
        if reply { p.convo.lines.push((false, text.clone())); if p.convo.lines.len() > 6 { p.convo.lines.remove(0); } }
        ops.push(Op::Speech { who: p.id, text, mood: p.mood.face(), reply });
    }
    /// An unprompted one-liner over their head. At most one in the village every four seconds, and only where it can be seen.
    pub(crate) fn bark(&mut self, v: Vid, why: &str, s: &Slots, tick: u64, ops: &mut Vec<Op>) -> bool {
        let p = &self.people[v as usize];
        if !p.loaded || self.now < self.bark_tick.saturating_add(80) || self.now < p.bark_cd || p.activity == Activity::Sleep { return false; }
        let mut s2 = s.clone(); if s2.to == PLAYER && !p.near_player { s2.to = NOBODY; }
        // A bark they have used lately is not worth the breath.
        // Nothing fresh to say: leave it a while before trying again (a failed attempt still costs a string or two).
        let Some(said) = self.say(v, "bark", why, &s2, tick, 0xba, false).filter(|x| !x.repeat) else { self.people[v as usize].bark_cd = self.now + 240; return false; };
        self.remember_line(v, &said); self.utter(v, said.text, false, ops);
        self.bark_tick = self.now; self.people[v as usize].bark_cd = self.now + 400;
        true
    }
    /// A bark that must be seen (a scolding, a discovery): skips the village-wide spacing but not the speaker's own.
    pub(crate) fn exclaim(&mut self, v: Vid, act: &str, why: &str, s: &Slots, tick: u64, ops: &mut Vec<Op>) -> bool {
        let p = &self.people[v as usize];
        if !p.loaded || self.now < p.bark_cd.saturating_sub(320) { return false; }
        if !self.speak(v, act, why, s, tick, 0xec, false, ops) { return false; }
        self.bark_tick = self.now; self.people[v as usize].bark_cd = self.now + 400;
        true
    }

    // ---------- schedule ----------
    fn work_hours(job: &JobDef, h: f32) -> bool { if job.hours.is_empty() { (6.0..12.0).contains(&h) || (13.0..17.0).contains(&h) } else { job.hours.iter().any(|(a, b)| h >= *a && h < *b) } }
    fn rite_now(&self, v: Vid, h: f32) -> bool {
        let p = &self.people[v as usize];
        let Some(f) = self.factions.get(p.faith as usize).filter(|f| f.alive) else { return false; };
        match f.rite { Rite::Vigil => in_window(h, 21.0, 23.0), Rite::Tending => in_window(h, 16.0, 17.0), Rite::Feeding => in_window(h, 19.0, 19.5), Rite::Procession => in_window(h, 19.0, 19.5), Rite::Tribute | Rite::None => false }
    }
    pub(crate) fn scheduled(&self, v: Vid, h: f32) -> Activity {
        let p = &self.people[v as usize]; let job = self.job_of(v);
        if let Some((s, _)) = self.secret_of(p) && in_window(h, s.from, s.to) && p.secret_state & (S_VICTIM_KNOWS | S_CONFESSED) == 0 { return Activity::Secret; }
        if p.watch < PLAYER && let Some((s, _)) = self.secret_of(&self.people[p.watch as usize]) && in_window(h, s.from - 0.3, s.to) { return Activity::Watch; }
        if self.rite_now(v, h) { return Activity::Worship; }
        let wake = if job.wake > 0.0 { job.wake } else { 5.0 };
        if !(wake..21.0).contains(&h) { return Activity::Sleep; }
        if h < wake + 1.0 { return Activity::Eat; }
        // Nobody rings the hours in when the keeper is gone, and nobody stands beside someone the village has put out.
        if ((12.0..13.0).contains(&h) || (18.0..19.0).contains(&h)) && !p.outcast && self.bell_kept() { return Activity::Gather; }
        if Self::work_hours(job, h) {
            if p.low_days >= 3 { return Activity::Wander; }
            // Nobody works beside a thing they hold cursed.
            if let Some(t) = self.shunned_near(p.work, 8) && self.hold(v, t, &[Pred::IsCursed], 50).is_some() { return Activity::Wander; }
            return match job.style { WorkStyle::Work | WorkStyle::Tend => Activity::Work, WorkStyle::Walk => Activity::Socialize, WorkStyle::Play => Activity::Wander, WorkStyle::Stall => Activity::Trade };
        }
        if (17.0..18.0).contains(&h) { return Activity::Haul; }
        if (19.0..21.0).contains(&h) { return Activity::Socialize; }
        Activity::Wander
    }
    /// Where the schedule puts someone who has no body in the loaded world.
    fn schedule_pos(&self, v: Vid, a: Activity) -> BlockPos {
        let p = &self.people[v as usize];
        match a { Activity::Errand => p.errand.0, Activity::Work | Activity::Trade => p.work, Activity::Gather | Activity::Socialize | Activity::Haul | Activity::Confront => self.square, Activity::Secret => self.secret_spot(v), Activity::Watch => p.work, Activity::Worship => self.factions.get(p.faith as usize).map(|f| f.shrine).unwrap_or(p.home), Activity::Follow => self.player.pos, _ => p.home }
    }
    fn gather_spot(&self, v: Vid) -> BlockPos {
        let p = &self.people[v as usize];
        let a = v as f32 * 2.4; let r = 2.5 + (v % 3) as f32; let square = self.meeting_place();
        let mut side = 0;
        // Families at feud stand apart.
        if p.clan != 255 && let Some(f) = self.factions.iter().find(|f| f.alive && f.kind == FactionKind::Feud && f.heat <= -40 && (f.sides.0 == p.clan || f.sides.1 == p.clan)) { side = if f.sides.0 == p.clan { -7 } else { 7 }; }
        square.offset((a.cos() * r) as i32 + side, 0, (a.sin() * r) as i32)
    }

    // ---------- one think ----------
    pub(crate) fn think(&mut self, v: Vid, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let now = self.now; let tick = w.tick(); let h = self.hour; let ht = self.hticks.max(1) as i32;
        let (id, last) = { let p = &self.people[v as usize]; (p.id, p.last_think) };
        let dt = now.saturating_sub(last).min(self.hticks * 2) as i32;
        // Body.
        let info = w.entity(id);
        {
            let ppos = self.player.pos; let seen = self.player.seen;
            let p = &mut self.people[v as usize];
            p.last_think = now; p.loaded = info.is_some();
            if let Some(i) = info { p.pos = BlockPos::from_vec(i.pos); }
            p.near_player = p.loaded && seen && dist2(p.pos, ppos) <= 48 * 48;
        }
        let prev_act = self.people[v as usize].activity;
        // Needs.
        let lean = self.ledger.lean; let hunger_dial = w.dial(Dial::HungerRate).clamp(25, 400) as i32;
        let night_out = !(5.5..19.5).contains(&h) && !matches!(prev_act, Activity::Sleep | Activity::Hide | Activity::Eat);
        {
            let p = &mut self.people[v as usize];
            let step = |per_h: i32| per_h * 256 * dt / ht;
            let asleep = prev_act == Activity::Sleep;
            p.needs[HUNGER] = (p.needs[HUNGER] as i32 - step(if lean { 6 } else { 4 }) * hunger_dial / 100 / if asleep { 2 } else { 1 }).max(0) as u16;
            p.needs[REST] = (p.needs[REST] as i32 + if asleep { step(12) } else { -step(3) - if p.faith != 255 && in_window(h, 21.0, 23.0) { step(1) } else { 0 } }).clamp(0, 25_600) as u16;
            // Fear wears off slowly in the open, quickly behind your own door, and with the morning.
            let calm = if matches!(prev_act, Activity::Hide | Activity::Sleep) { 30 } else if (6.0..18.0).contains(&h) { 12 } else { 5 };
            p.needs[SAFETY] = (p.needs[SAFETY] as i32 + step(calm) - if night_out { step(7) } else { 0 }).clamp(0, 25_600) as u16;
            let company = match prev_act { Activity::Gather => step(15), Activity::Socialize | Activity::Trade | Activity::Follow | Activity::Worship => step(4), Activity::Sleep => 0, _ => -step(3) };
            p.needs[COMPANY] = (p.needs[COMPANY] as i32 + company).clamp(0, 25_600) as u16;
            let purpose = match prev_act { Activity::Work | Activity::Trade | Activity::Secret => step(6), Activity::Sleep => 0, _ => -step(2) };
            p.needs[PURPOSE] = (p.needs[PURPOSE] as i32 + purpose).clamp(0, 25_600) as u16;
            p.needs[WONDER] = (p.needs[WONDER] as i32 - step(1)).max(0) as u16;
        }
        // Something with teeth nearby?
        let mut threat = EntityId::NONE; let mut threat_kind = Term::NONE; let mut calm_kind = Term::NONE;
        // Asleep, or behind their own door, they do not see what prowls outside.
        let sheltered = { let p = &self.people[v as usize]; prev_act == Activity::Sleep || (matches!(prev_act, Activity::Hide | Activity::Eat) && dist2(p.pos, p.home) <= 16) };
        if self.people[v as usize].near_player && !sheltered && let Some(i) = info {
            let mut near = std::mem::take(&mut self.cache.near); near.clear();
            w.near(i.pos, 16.0, 8, &mut near);
            for e in &near {
                if e.kind != Kinds::CREATURE || e.props.get(Prop::Aggressive) < 50 { continue; }
                let t = Term::new(TermKind::Creature, e.species);
                let friend = self.people[v as usize].beliefs.iter().any(|b| b.conviction() && self.claims.get(b.claim as usize).is_some_and(|r| r.claim.subj == t && !r.claim.neg && matches!(r.claim.pred, Pred::IsFriend | Pred::IsSafe | Pred::IsGod | Pred::IsSacred)));
                if friend { calm_kind = t; } else { threat = e.id; threat_kind = t; break; }
            }
            self.cache.near = near;
        }
        if threat_kind.is_some() {
            let p = &mut self.people[v as usize];
            if now >= p.threat_until { p.add_need(SAFETY, -30); p.threat_until = now + 200; }
        }
        // What now?
        let sched = self.scheduled(v, h);
        let mut act = sched;
        {
            let p = &self.people[v as usize];
            let mut worst = 0i32;
            for i in 0..5 {
                let n = p.need(i); if n >= URGENT[i] { continue; }
                let score = (URGENT[i] as i32 - n as i32) * NEED_W[i];
                let cand = match i {
                    HUNGER => Activity::Eat, REST => Activity::Sleep, SAFETY => if dist2(p.pos, p.home) > 36 { Activity::Flee } else { Activity::Hide },
                    COMPANY if sched != Activity::Sleep => Activity::Socialize, PURPOSE if sched != Activity::Sleep && p.low_days < 3 => Activity::Work, _ => continue,
                };
                if score > worst { worst = score; act = cand; }
            }
            if p.follow_until > now && worst == 0 { act = Activity::Follow; }
            if self.bell_until > now && dist2(p.pos, self.bell_at) <= 48 * 48 && !matches!(act, Activity::Flee | Activity::Hide) { act = Activity::Gather; }
            if p.act_until > now && matches!(p.activity, Activity::Confront | Activity::Mourn | Activity::Errand) && worst == 0 { act = p.activity; }
        }
        // Eating takes from the larder.
        if (act == Activity::Eat || (act == Activity::Gather && self.people[v as usize].need(HUNGER) < 60)) && self.people[v as usize].need(HUNGER) < 70 {
            if self.ledger.take_food() { self.people[v as usize].add_need(HUNGER, 40); }
            else if self.people[v as usize].near_player { self.bark(v, "hungry", &Slots::default(), tick, ops); }
        }
        // Anyone who has to go out takes the bar off their own door first.
        if !self.works.bars.is_empty() && !matches!(act, Activity::Sleep | Activity::Hide | Activity::Eat) { self.unbar(v); }
        // Mood.
        let old_mood = self.people[v as usize].mood;
        self.update_mood(v, w);
        let mood = self.people[v as usize].mood;
        if mood != old_mood { let p = &self.people[v as usize]; if p.loaded { ops.push(Op::SetMood { who: p.id, mood: mood.face(), strength: p.mood_val.unsigned_abs().min(100) }); } }
        // The thing they do when nobody is looking.
        if act == Activity::Secret {
            // The deed is done once they are there (or, if the way is blocked, by the middle of their hour).
            let spot = self.secret_spot(v);
            let (there, half) = { let p = &self.people[v as usize]; (!p.loaded || dist2(p.pos, spot) <= 36, self.secret_of(p).is_some_and(|s| !in_window(h, s.0.from, (s.0.from + s.0.to) / 2.0))) };
            if (there || half) && self.people[v as usize].secret_day != self.day + 1 { self.do_secret(v, tick, ops); }
            if there { self.secret_seen(v, ops); }
        }
        self.people[v as usize].activity = act;
        if info.is_none() { let pos = self.schedule_pos(v, act); self.people[v as usize].pos = pos; }
        // Tell the body where to go.
        if let Some(i) = info {
            // Headway: moved two blocks, or is where it meant to be.
            let p = &mut self.people[v as usize];
            if dist2(p.pos, p.headway.0) > 4 || dist2(p.pos, p.goal_at) <= 9 || matches!(p.goal, GoalKind::Wander | GoalKind::Idle | GoalKind::Talk | GoalKind::Follow) { p.headway = (p.pos, now); }
            else if now.saturating_sub(p.headway.1) > 600 && p.detour_until <= now { p.detour_until = now + 500; p.headway = (p.pos, now); }
            self.send_goal(v, act, threat, i.goal, w, ops);
        }
        // Things worth saying aloud.
        let p = &self.people[v as usize];
        if p.near_player {
            let urgent_new = act != prev_act;
            let roll = Rng::new(self.seed, tick, id.0 as u64, 0x7b).below(100);
            if threat_kind.is_some() && now >= p.bark_cd { let s = Slots { subj: threat_kind, ..Default::default() }; self.bark(v, "beast", &s, tick, ops); }
            else if calm_kind.is_some() && roll < 3 { let s = Slots { subj: calm_kind, ..Default::default() }; self.bark(v, "beast_friend", &s, tick, ops); }
            else if urgent_new && act == Activity::Eat && p.need(HUNGER) < 30 { self.bark(v, "hungry", &Slots::default(), tick, ops); }
            else if urgent_new && act == Activity::Sleep && p.need(REST) < 20 { self.bark(v, "tired", &Slots::default(), tick, ops); }
            else if urgent_new && matches!(act, Activity::Flee | Activity::Hide) { self.bark(v, "afraid", &Slots::default(), tick, ops); }
            else if urgent_new && act == Activity::Socialize && p.need(COMPANY) < 25 { self.bark(v, "lonely", &Slots::default(), tick, ops); }
            else if mood != old_mood && matches!(mood, MoodKind::Joyful) { self.bark(v, "happy", &Slots::default(), tick, ops); }
            else if mood != old_mood && matches!(mood, MoodKind::Low | MoodKind::Miserable) { self.bark(v, if p.low_days >= 3 { "low_work" } else { "sad" }, &Slots::default(), tick, ops); }
            else if self.poke == Some(v) && dist2(p.pos, self.player.pos) <= 49 { self.poke = None; self.exclaim(v, "bark", "statue", &Slots::default(), tick, ops); }
            else if dist2(p.pos, self.player.pos) <= 36 && roll < 6 && p.convo.last_tick + 600 < now {
                // You walk past someone who knows what you did.
                if let Some(i) = p.mem.iter().position(|m| m.who == Term::YOU && !m.shared && m.weight >= 30 && m.kind != MemKind::Told && now.saturating_sub(m.tick) < self.hticks * 24) {
                    let m = p.mem[i]; let s = Slots { mem: Some(m), ..Default::default() };
                    if self.bark(v, "deed", &s, tick, ops) { self.people[v as usize].mem[i].shared = true; }
                } else if p.request.is_some_and(|r| !r.asked) { if self.bark(v, "request", &Slots::default(), tick, ops) && let Some(r) = &mut self.people[v as usize].request { r.asked = true; } }
                else if self.player.outcast && roll < 2 { self.bark(v, "outcast", &Slots::default(), tick, ops); }
            }
            else if roll >= 90 && p.is_child() && act == Activity::Wander && self.now.is_multiple_of(4) { self.bark(v, "play", &Slots::default(), tick, ops); }
            else if roll == 94 && let Some(t) = self.shunned_near(p.pos, 14) { if self.bark(v, "shun", &Slots { subj: t, to: NOBODY, ..Default::default() }, tick, ops) { self.people[v as usize].add_need(SAFETY, -10); } }
            else if roll == 99 && matches!(act, Activity::Work | Activity::Trade) && dist2(p.pos, self.player.pos) <= 20 * 20 && self.now.is_multiple_of(3) { self.bark(v, "work", &Slots::default(), tick, ops); }
            else if roll == 98 && act == Activity::Worship { let why = if self.factions.get(p.faith as usize).is_some_and(|f| f.rite == Rite::Vigil) { "vigil" } else { "worship" }; self.bark(v, why, &Slots::default(), tick, ops); }
            else if roll == 97 && night_out && p.need(SAFETY) < 50 { self.bark(v, "night", &Slots::default(), tick, ops); }
            else if roll == 96 && lean { self.bark(v, "lean", &Slots::default(), tick, ops); }
            else if roll == 95 && act == Activity::Follow { self.bark(v, "follow", &Slots::default(), tick, ops); }
        }
        // Stop and talk.
        if act.can_talk() && now >= self.people[v as usize].talk_cd && info.is_some() { self.pair_talk(v, w, ops); }
    }

    fn update_mood(&mut self, v: Vid, w: &dyn WorldRead) {
        let now = self.now; let ht = self.hticks.max(1);
        let p = &self.people[v as usize];
        let mut sum = 0i32;
        for i in 0..6 { sum += NEED_W[i] * (p.need(i) as i32 - 50) / 50; }
        let mut mem = 0i32; let mut top: Option<&Memory> = None; let mut death = false; let mut miracle = false;
        for m in &p.mem {
            let age_h = now.saturating_sub(m.tick) / ht;
            mem += (m.valence as i32) >> (age_h / 24).min(8);
            if m.text == 0 && top.is_none_or(|t| m.weight > t.weight) { top = Some(m); }
            if m.kind == MemKind::Death && age_h < 48 && m.weight >= 60 { death = true; }
            if m.kind == MemKind::SawMiracle && age_h < 6 { miracle = true; }
        }
        let joy = w.dial(Dial::VillagerJoy).clamp(0, 400) as i32 - 100;
        let val = ((sum + mem.clamp(-40, 40) + joy).clamp(-100, 100) * w.settings().emotion_pct.min(300) as i32 / 100).clamp(-100, 100);
        let angry = top.is_some_and(|t| matches!(t.kind, MemKind::Harmed | MemKind::Robbed | MemKind::Insulted | MemKind::Threatened) && t.weight >= 60 && now.saturating_sub(t.tick) / ht < 72);
        let mood = if p.need(SAFETY) < 25 { MoodKind::Afraid } else if death { MoodKind::Grieving } else if angry { MoodKind::Angry } else if miracle { MoodKind::Awed }
            else if val >= 50 { MoodKind::Joyful } else if val >= 15 { MoodKind::Content } else if val >= -15 { MoodKind::Uneasy } else if val >= -50 { MoodKind::Low } else { MoodKind::Miserable };
        let p = &mut self.people[v as usize]; p.mood = mood; p.mood_val = val as i8;
    }

    fn send_goal(&mut self, v: Vid, act: Activity, threat: EntityId, body_goal: GoalKind, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let now = self.now;
        let p = &self.people[v as usize];
        let mut target = EntityId::NONE; let mut speed = 100u8;
        let (goal, at) = match act {
            Activity::Sleep => (GoalKind::Sleep, p.home), Activity::Eat | Activity::Hide | Activity::Mourn => (GoalKind::Return, p.home), Activity::Idle => (GoalKind::Idle, p.pos),
            Activity::Work | Activity::Trade => (GoalKind::Work, p.work), Activity::Haul => (GoalKind::Seek, self.meeting_place()), Activity::Gather => (GoalKind::Gather, self.gather_spot(v)),
            Activity::Socialize => {
                // Nearest friend who is up and about, else the square.
                let friend = p.rel.iter().filter(|r| r.other < PLAYER && r.affinity >= 20 && self.people[r.other as usize].loaded && self.people[r.other as usize].activity.can_talk() && dist2(self.people[r.other as usize].pos, p.pos) <= 40 * 40 && dist2(self.people[r.other as usize].pos, self.square) <= 50 * 50
                    // Nobody follows a friend down a cellar or up onto a roof.
                    && (self.people[r.other as usize].pos.y - self.square.y).abs() <= 2).max_by_key(|r| (r.affinity, std::cmp::Reverse(r.other))).map(|r| r.other);
                match friend { Some(f) => { target = self.people[f as usize].id; (GoalKind::Talk, self.people[f as usize].pos) } None => (GoalKind::Wander, self.gather_spot(v)) }
            }
            Activity::Worship => (GoalKind::Worship, self.factions.get(p.faith as usize).filter(|f| f.alive).map(|f| self.worship_spot(v, f.shrine)).unwrap_or(p.home)),
            Activity::Wander if p.is_child() => {
                // Children play: tag with another child, chasing whatever runs, trailing after you, or just tearing about.
                let phase = (now / 500 + v as u32) % 4;
                let other = self.people.iter().enumerate().find(|(i, o)| *i != v as usize && o.is_child() && o.loaded && !o.dead && o.activity == Activity::Wander).map(|(_, o)| (o.id, o.pos));
                let (near_me, here) = (p.near_player, p.pos);
                let prey = if phase == 1 && near_me { let mut near = std::mem::take(&mut self.cache.near); near.clear(); w.near(here.center(), 20.0, 12, &mut near); let hit = near.iter().find(|e| e.kind == Kinds::CREATURE && e.props.get(Prop::Fearful) >= 50 && e.props.get(Prop::Aggressive) < 30).map(|e| (e.id, BlockPos::from_vec(e.pos))); self.cache.near = near; hit } else { None };
                let p = &self.people[v as usize];
                if let (0 | 3, Some((id, at))) = (phase, other) { target = id; speed = 150; (GoalKind::Follow, at) }
                else if let Some((id, at)) = prey { target = id; speed = 140; (GoalKind::Follow, at) }
                else if phase == 2 && self.player.seen && dist2(p.pos, self.player.pos) <= 30 * 30 && p.affinity(PLAYER) >= 0 && !self.player.outcast { target = EntityId::PLAYER; speed = 110; (GoalKind::Follow, self.player.pos) }
                else { speed = 130; (GoalKind::Wander, p.work) }
            }
            Activity::Wander => (GoalKind::Wander, self.meeting_place()),
            Activity::Flee => { target = threat; speed = 160; (if threat.is_none() { GoalKind::Return } else { GoalKind::Flee }, p.home) }
            Activity::Confront => (GoalKind::Seek, p.goal_at), Activity::Errand => (p.errand.1, p.errand.0), Activity::Follow => { target = EntityId::PLAYER; speed = 120; (GoalKind::Follow, self.player.pos) }
            Activity::Secret => (GoalKind::Seek, self.secret_spot(v)), Activity::Watch => (GoalKind::Guard, p.work),
        };
        // A long walk is done in legs the body's pathfinder can manage, along the paths and over the bridge.
        let (mut goal, mut at) = (goal, at);
        let chase = !target.is_none() && matches!(goal, GoalKind::Talk | GoalKind::Follow | GoalKind::Flee);
        if !chase && goal != GoalKind::Wander {
            let here = p.pos;
            // Stuck against something for half a minute: go round by the square and try again from there.
            if p.detour_until > now && dist2(here, self.square) > 6 * 6 && act != Activity::Flee { at = self.square; goal = GoalKind::Seek; }
            // Going home: to the doorstep first, then in.
            else if at == p.home && matches!(goal, GoalKind::Sleep | GoalKind::Return) && dist2(here, at) > 4 * 4 && dist2(here, at) <= 44 * 44
                && let Some((x, y, z)) = data().personas.get(p.persona as usize).and_then(|x| x.door) && dist2(here, BlockPos::new(x, y, z)) > 3 && !(p.goal == goal && p.goal_at == at) {
                self.people[v as usize].journey = (at, goal);
                goal = GoalKind::Seek; at = BlockPos::new(x, y, z);
            }
            let p = &self.people[v as usize];
            if dist2(here, at) > 44 * 44 || (dist2(here, at) > 10 * 10 && self.crosses_river(here, at)) {
                let leg = if p.journey.0 == at && dist2(here, p.goal_at) > 5 * 5 && p.goal == GoalKind::Seek && dist2(p.goal_at, at) > 4 { p.goal_at } else { self.next_leg(here, at) };
                self.people[v as usize].journey = (at, goal);
                goal = GoalKind::Seek; at = BlockPos::new(leg.x, if leg == at { at.y } else { leg.y }, leg.z);
            }
        }
        let p = &self.people[v as usize];
        // Places written with y 0 mean "on the ground there".
        if at.y == 0 { at.y = w.surface_y(at.x, at.z).unwrap_or(self.square.y); }
        // A body starts its route afresh whenever a goal arrives, so only send one when something changed:
        // another goal, another person to go to, another place. A goal the body lost (a law's rule took it over for a
        // while, it was knocked about) is sent again once the body is idle, or after ten seconds.
        let chasing = chase;
        let changed = goal != p.goal || target != p.goal_target || (!chasing && dist2(at, p.goal_at) > 2) || (at.y != p.goal_at.y && !chasing && p.goal_at.y != 0);
        let lost = body_goal != goal && (body_goal == GoalKind::Idle || now >= p.goal_tick + 200) && now >= p.goal_tick + 20;
        if !changed && !lost { return; }
        let id = p.id;
        let p = &mut self.people[v as usize]; p.goal = goal; p.goal_at = at; p.goal_tick = now; p.goal_target = target;
        ops.push(Op::Goal { who: id, goal, target, at, ticks: 0, speed_pct: speed });
    }


    /// The next stop on a long walk from `from` to `to`: the near end of a bridge, then its far end, when the straight line
    /// crosses the river; otherwise a point some thirty-six blocks on. y 0 = on the ground there.
    pub(crate) fn crosses_river(&self, from: BlockPos, to: BlockPos) -> bool {
        let o = |p: (i32, i32), q: (i32, i32), r: (i32, i32)| ((q.0 - p.0) as i64 * (r.1 - p.1) as i64 - (q.1 - p.1) as i64 * (r.0 - p.0) as i64).signum();
        let (a, b) = ((from.x, from.z), (to.x, to.z));
        self.river.windows(2).any(|s| o(a, b, s[0]) != o(a, b, s[1]) && o(s[0], s[1], a) != o(s[0], s[1], b))
    }
    pub(crate) fn next_leg(&self, from: BlockPos, to: BlockPos) -> BlockPos {
        if let Some(leg) = self.road_leg(from, to) { return leg; }
        let cross = |a: (i32, i32), b: (i32, i32)| -> bool {
            let o = |p: (i32, i32), q: (i32, i32), r: (i32, i32)| ((q.0 - p.0) as i64 * (r.1 - p.1) as i64 - (q.1 - p.1) as i64 * (r.0 - p.0) as i64).signum();
            self.river.windows(2).any(|s| o(a, b, s[0]) != o(a, b, s[1]) && o(s[0], s[1], a) != o(s[0], s[1], b))
        };
        let (a, b) = ((from.x, from.z), (to.x, to.z));
        if cross(a, b) {
            // The bridge whose ends add least to the walk; step onto its near end, then across.
            let d = |p: (i32, i32), q: (i32, i32)| (((p.0 - q.0) as f32).powi(2) + ((p.1 - q.1) as f32).powi(2)).sqrt();
            let best = self.bridges.iter().map(|&(e0, e1)| { let (n, f) = if cross(a, e0) { (e1, e0) } else { (e0, e1) }; (d(a, n) + d(n, f) + d(f, b), n, f) }).min_by(|x, y| x.0.total_cmp(&y.0));
            if let Some((_, near, far)) = best {
                let stop = if d(a, near) > 3.0 && !cross(a, near) { near } else { far };
                if d(a, stop) > 3.0 { return self.stride(from, BlockPos::new(stop.0, 0, stop.1)); }
            }
        }
        self.stride(from, to)
    }
    /// Turn path lines ("x,z;x,z") into a graph with a point every twenty blocks, joined along each line and wherever
    /// two lines come within six blocks of each other.
    pub(crate) fn build_roads(&mut self, lines: &[String]) {
        self.roads.clear(); self.links.clear();
        for line in lines {
            let pts: Vec<(i32, i32)> = line.split(';').filter_map(|p| { let mut it = p.split(',').filter_map(|x| x.trim().parse::<i32>().ok()); Some((it.next()?, it.next()?)) }).collect();
            let mut prev: Option<u8> = None;
            for (i, s) in pts.windows(2).enumerate() {
                let (a, b) = (s[0], s[1]); let len = (((b.0 - a.0).pow(2) + (b.1 - a.1).pow(2)) as f32).sqrt(); let n = (len / 20.0).ceil().max(1.0) as i32;
                for k in (if i == 0 { 0 } else { 1 })..=n {
                    if self.roads.len() >= 250 { return; }
                    let p = (a.0 + (b.0 - a.0) * k / n, a.1 + (b.1 - a.1) * k / n);
                    let id = match self.roads.iter().position(|q| *q == p) { Some(j) => j as u8, None => { self.roads.push(p); (self.roads.len() - 1) as u8 } };
                    if let Some(pv) = prev && pv != id && !self.links.contains(&(pv.min(id), pv.max(id))) { self.links.push((pv.min(id), pv.max(id))); }
                    prev = Some(id);
                }
            }
        }
        for i in 0..self.roads.len() { for j in i + 1..self.roads.len() {
            let (a, b) = (self.roads[i], self.roads[j]);
            if (a.0 - b.0).pow(2) + (a.1 - b.1).pow(2) <= 36 && !self.links.contains(&(i as u8, j as u8)) { self.links.push((i as u8, j as u8)); }
        } }
    }
    /// The next point to walk to along the paths, or None when the paths are no help for this walk.
    fn road_leg(&self, from: BlockPos, to: BlockPos) -> Option<BlockPos> {
        let n = self.roads.len(); if n < 2 { return None; }
        let d = |p: (i32, i32), q: (i32, i32)| (((p.0 - q.0).pow(2) + (p.1 - q.1).pow(2)) as f32).sqrt();
        let (f, t) = ((from.x, from.z), (to.x, to.z));
        let near = |p: (i32, i32)| (0..n).min_by(|a, b| d(self.roads[*a], p).total_cmp(&d(self.roads[*b], p)).then(a.cmp(b)));
        let (a, b) = (near(f)?, near(t)?);
        if a == b || d(self.roads[a], f) > 45.0 || d(self.roads[b], t) > 100.0 { return None; }
        // Shortest way along the paths (Dijkstra over at most 250 points, no heap).
        let mut dist = [f32::MAX; 250]; let mut prev = [255u8; 250]; let mut done = [false; 250];
        dist[b] = 0.0;
        for _ in 0..n {
            let Some(u) = (0..n).filter(|i| !done[*i] && dist[*i] < f32::MAX).min_by(|x, y| dist[*x].total_cmp(&dist[*y]).then(x.cmp(y))) else { break; };
            done[u] = true; if u == a { break; }
            for &(x, y) in &self.links {
                let v = if x as usize == u { y as usize } else if y as usize == u { x as usize } else { continue; };
                let nd = dist[u] + d(self.roads[u], self.roads[v]);
                if nd < dist[v] { dist[v] = nd; prev[v] = u as u8; }
            }
        }
        if dist[a] == f32::MAX { return None; }
        // Walk from a toward b; skip points already behind us.
        let mut cur = a;
        for _ in 0..n {
            let nxt = prev[cur]; if nxt == 255 { break; }
            let here = d(self.roads[cur], f);
            // Already at this point, or already on the stretch beyond it (and not across water from the next one).
            let nx = self.roads[nxt as usize];
            let on_stretch = d(nx, f) < d(self.roads[cur], nx) && d(self.roads[cur], f) < 8.0 && !self.crosses_river(from, BlockPos::new(nx.0, 0, nx.1));
            if here < 5.0 || on_stretch { cur = nxt as usize; } else { break; }
        }
        if cur == b && d(self.roads[b], f) < 5.0 { return None; }
        Some(BlockPos::new(self.roads[cur].0, 0, self.roads[cur].1))
    }
    fn stride(&self, from: BlockPos, to: BlockPos) -> BlockPos {
        let (dx, dz) = ((to.x - from.x) as f32, (to.z - from.z) as f32); let l = (dx * dx + dz * dz).sqrt();
        if l <= 44.0 { return to; }
        BlockPos::new(from.x + (dx / l * 36.0) as i32, 0, from.z + (dz / l * 36.0) as i32)
    }

    /// Two people within arm's reach, both free to talk: one tells the other the thing most on their mind.
    fn pair_talk(&mut self, v: Vid, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let now = self.now; let p = &self.people[v as usize];
        let eager = p.eager != NO_CLAIM;
        // At a gathering everyone is in earshot of everyone.
        let reach = if eager { 12 * 12 } else if p.activity == Activity::Gather { 9 * 9 } else { 4 * 4 };
        let mut best: Option<(i64, Vid)> = None;
        for (i, o) in self.people.iter().enumerate() {
            let o_id = i as Vid;
            if o_id == v || !o.loaded || o.outcast || !o.activity.can_talk() || o.talk_cd > now { continue; }
            let d = dist2(p.pos, o.pos); if d > reach { continue; }
            if p.grudge(o_id) || o.grudge(v) || self.feud_between(v, o_id).is_some_and(|f| f.heat <= -60) { continue; }
            let d = d + if p.last_partner == o_id { 1000 } else { 0 };
            if best.is_none_or(|b| d < b.0) { best = Some((d, o_id)); }
        }
        let Some((_, o)) = best else { return; };
        let cd = (600 * 100 / w.dial(Dial::GossipSpeed).clamp(25, 400)).max(100);
        let jit = (hash2(self.seed ^ now as u64, v as u64) % 120) as u32;
        self.people[v as usize].talk_cd = now + cd + jit; self.people[o as usize].talk_cd = now + cd / 2 + jit;
        self.people[v as usize].last_partner = o; self.people[o as usize].last_partner = v;
        self.people[v as usize].add_need(COMPANY, 8); self.people[o as usize].add_need(COMPANY, 8);
        // Half the time the talk is about you: what one of them saw you do and the other has not heard.
        let window = self.hticks * 48;
        let deed = {
            let (pv, po) = (&self.people[v as usize], &self.people[o as usize]);
            pv.mem.iter().filter(|m| m.who == Term::YOU && m.kind != MemKind::Told && m.weight >= 25 && now.saturating_sub(m.tick) < window && !po.mem.iter().any(|x| x.who == Term::YOU && x.kind == m.kind && (x.what == m.what || m.what.is_none()))).max_by_key(|m| (m.weight, m.tick)).copied()
        };
        if let Some(m) = deed && hash2(self.seed ^ now as u64, (v as u64) << 8 | o as u64).is_multiple_of(2) {
            let what = if m.what.is_none() && matches!(m.kind, MemKind::Harmed | MemKind::Robbed | MemKind::Insulted | MemKind::Threatened) { self.vid_term(v) } else { m.what };
            let n = if m.kind == MemKind::Gifted && m.n == 0 { v as u16 + 1 } else { m.n };
            if self.vid_term(o) != what { self.remember(o, Memory { weight: m.weight / 2, src: v, shared: true, valence: m.valence / 2, what, n, mine: false, ..m }); }
            if self.people[v as usize].near_player {
                let why = match m.kind { MemKind::SawBuild => "built", MemKind::SawKill => "killed", MemKind::SawPlant => "planted", MemKind::SawMiracle if m.n == 2 => "made", MemKind::SawWear => "wore", MemKind::SawDestroy if m.what.kind == TermKind::Concept => "felled", MemKind::Gifted => "gave", MemKind::Harmed => "hit", _ => "deed" };
                let s = Slots { mem: Some(m), to: o, ..Default::default() }; let tick = w.tick();
                let said = self.people[v as usize].loaded && self.now >= self.bark_tick.saturating_add(60) && (self.speak(v, "talk", why, &s, tick, 0x7a, false, ops) || self.speak(v, "talk", "deed", &s, tick, 0x7a, false, ops));
                if said { self.bark_tick = self.now; self.speak(o, "talk", "reply", &Slots { mem: Some(m), to: v, ..Default::default() }, tick, 0x7b, false, ops); }
            }
            return;
        }
        let cid = self.pick_gossip(v, o);
        // Nothing new to pass on (or only the old certainties): they pass the time of day instead, out loud if you are near.
        if (cid == NO_CLAIM || self.claims[cid as usize].old) && self.people[v as usize].near_player && self.people[v as usize].loaded && self.now >= self.people[v as usize].bark_cd && self.now >= self.bark_tick.saturating_add(70) && hash2(self.seed ^ now as u64, 0x63 ^ v as u64).is_multiple_of(2) {
            let h = self.hour;
            let why = if matches!(self.weather, WeatherKind::Rain | WeatherKind::Storm) { "rain" } else if self.ledger.lean { "lean" } else if !(5.0..20.0).contains(&h) { "night" } else if h < 10.0 { "morning" } else if h >= 17.0 { "evening" } else { "day" };
            let extra = [("them", self.first_name(o).to_string())];
            let s = Slots { who: self.vid_term(o), to: o, extra: &extra, ..Default::default() }; let tick = w.tick();
            if let Some(said) = self.say(v, "chat", why, &s, tick, 0x63, false).filter(|x| !x.repeat) {
                self.remember_line(v, &said); self.utter(v, said.text, false, ops); self.bark_tick = self.now;
                let extra = [("them", self.first_name(v).to_string())];
                let s = Slots { who: self.vid_term(v), to: v, extra: &extra, ..Default::default() };
                if let Some(back) = self.say(o, "chat", "reply", &s, tick, 0x64, false).filter(|x| !x.repeat) { self.remember_line(o, &back); self.utter(o, back.text, false, ops); }
            } else { self.people[v as usize].bark_cd = self.now + 240; }
        }
        if cid == NO_CLAIM { return; }
        let rec = self.claims[cid as usize];
        let visible = self.visible(rec.claim.subj);
        let (told, h) = self.tell(v, o, cid, HearCtx { sermon: false, far: false, visible }, w.registry());
        self.recount(told);
        // Let the player overhear their own words travelling.
        let first_telling = self.people[v as usize].belief(told).is_some_and(|b| b.told <= 1);
        let quiet = self.stats.get(told as usize).is_some_and(|s| self.now >= s.barked.saturating_add(500) || s.barked == 0);
        if !rec.old && first_telling && quiet && self.people[v as usize].near_player && (rec.origin == PLAYER || self.claims.get(rec.parent as usize).is_some_and(|r| r.origin == PLAYER)) {
            let src = self.people[v as usize].belief(told).map(|b| b.src).unwrap_or(NOBODY);
            let s = Slots { claim: told, to: o, src, ..Default::default() };
            let tick = w.tick();
            let why = if told != cid { "hop_wrong" } else if src == PLAYER { "hop" } else { "hop2" };
            if self.bark(v, why, &s, tick, ops) {
                self.stats[told as usize].barked = self.now.max(1);
                if h.delta < 10 { self.people[o as usize].bark_cd = 0; let s = Slots { claim: told, to: v, ..Default::default() }; self.speak(o, "react", if rec.claim.pred.is_faith() { "doubt" } else { "doubt_plain" }, &s, tick, 3, false, ops); }
            }
        }
    }

    /// The daily deed of a secret: it becomes a fact, the victim may notice, a watcher may catch them, and so may you.
    fn do_secret(&mut self, v: Vid, tick: u64, ops: &mut Vec<Op>) {
        let now = self.now;
        let Some((s, victim_key)) = self.secret_of(&self.people[v as usize]) else { return; };
        { let p = &mut self.people[v as usize]; p.secret_day = self.day + 1; p.secret_days = p.secret_days.saturating_add(1); }
        self.refresh_facts(v);
        let me = self.vid_term(v);
        let victim = self.vid_of_key(victim_key);
        let days = self.people[v as usize].secret_days;
        if let Some(vic) = victim && s.notice != 255 && days > s.notice as u16 {
            let first = self.people[v as usize].secret_state & S_NOTICED == 0;
            self.people[v as usize].secret_state |= S_NOTICED;
            if s.knows {
                // The loss points straight at them: resentment builds every day it goes on.
                self.remember(vic, Memory { tick: now, kind: MemKind::Robbed, who: me, weight: 85, valence: -50, src: NOBODY, ..Default::default() });
                self.affect(vic, v, -35, -30, 0);
            } else {
                self.remember(vic, Memory { tick: now, kind: MemKind::Robbed, who: Term::NONE, weight: 60, valence: -30, src: NOBODY, ..Default::default() });
                if first || days.is_multiple_of(3) { self.bark(vic, "noticed", &Slots::default(), tick, ops); }
                // After a few mornings of it they sit up and wait.
                if days > s.notice as u16 + 4 && self.people[vic as usize].watch == NOBODY && self.people[vic as usize].traits[BOLD] >= 50 { self.people[vic as usize].watch = v; }
            }
        }
        // Caught by whoever is lying in wait.
        let watchers: ArrayVec<Vid, 8> = (0..self.people.len() as Vid).filter(|o| self.people[*o as usize].watch == v && self.people[*o as usize].activity == Activity::Watch).collect();
        for o in watchers { self.catch(v, o, tick, ops); }
    }
    /// You walk in on someone at the thing they hide.
    fn secret_seen(&mut self, v: Vid, ops: &mut Vec<Op>) {
        let p = &self.people[v as usize];
        if !(p.loaded && self.player.seen && dist2(p.pos, self.player.pos) <= 100 && (p.pos.y - self.player.pos.y).abs() <= 6 && p.secret_state & S_PLAYER_KNOWS == 0) { return; }
        let Some((s, _)) = self.secret_of(p) else { return; };
        self.people[v as usize].secret_state |= S_PLAYER_KNOWS;
        if !s.caught.is_empty() { self.people[v as usize].bark_cd = 0; self.utter(v, tidy(&s.caught), false, ops); self.bark_tick = self.now; }
        self.people[v as usize].add_need(SAFETY, -20);
    }
    /// The standing facts of a secret ("jun stole from dov") exist while it goes on.
    pub(crate) fn refresh_facts(&mut self, v: Vid) {
        let Some((s, victim_key)) = self.secret_of(&self.people[v as usize]) else { return; };
        let me = self.people[v as usize].key; let now = self.now;
        for f in &s.facts {
            let topic = f.replace("{self}", me.as_str()).replace("{victim}", victim_key.as_str());
            let Some(c) = self.claim_from_topic(&topic) else { continue; };
            if let Some(old) = self.facts.iter_mut().find(|x| x.claim == c) { old.tick = now; old.ongoing = true; }
            else if self.facts.len() < 96 { self.facts.push(Fact { claim: c, tick: now, by: v, ongoing: true }); }
        }
    }
    /// `watcher` sees `thief` at it. Whatever anyone told them about it is now settled, one way or the other.
    pub(crate) fn catch(&mut self, thief: Vid, watcher: Vid, tick: u64, ops: &mut Vec<Op>) {
        let now = self.now; let t = self.vid_term(thief); let wt = self.vid_term(watcher);
        let victim = self.secret_of(&self.people[thief as usize]).and_then(|s| self.vid_of_key(s.1));
        let vt = victim.map(|x| self.vid_term(x)).unwrap_or(wt);
        let test = move |c: &Claim| -> i8 { if c.pred != Pred::Stole || c.neg { 0 } else if c.subj == t { 1 } else if c.obj == vt || (c.obj.is_none() && vt == wt) { -1 } else { 0 } };
        let mut out = Vec::new();
        self.evidence(watcher, &test, Some(Claim::new(t, Pred::Stole).about(vt)), &mut out);
        self.remember(watcher, Memory { tick: now, kind: if victim == Some(watcher) { MemKind::Robbed } else { MemKind::SawTheft }, who: t, what: vt, weight: 85, valence: -50, src: NOBODY, ..Default::default() });
        // Seen with their own eyes: no doubt left, and they will say so to anyone.
        let seen = self.claim_id(Claim::new(t, Pred::Stole).about(vt), watcher, now, NO_CLAIM, false);
        if seen != NO_CLAIM { self.set_conf(watcher, seen, 100, watcher); if let Some(b) = self.people[watcher as usize].beliefs.iter_mut().find(|b| b.claim == seen) { b.flags |= B_SEEN; } self.people[watcher as usize].eager = seen; }
        self.affect(watcher, thief, -35, -30, 0);
        if victim == Some(watcher) { self.people[thief as usize].secret_state |= S_VICTIM_KNOWS | S_NOTICED; self.people[watcher as usize].watch = NOBODY; }
        self.people[watcher as usize].bark_cd = 0; self.people[thief as usize].bark_cd = 0;
        let s = Slots { who: t, to: NOBODY, ..Default::default() };
        self.exclaim(watcher, "bark", "caught", &s, tick, ops);
        self.exclaim(thief, "bark", "caught_out", &Slots { to: watcher, ..Default::default() }, tick, ops);
        self.flush_evidence(out, tick, ops);
    }
    pub(crate) fn flush_evidence(&mut self, out: Vec<(Vid, &'static str, u16, Vid)>, tick: u64, ops: &mut Vec<Op>) {
        for (v, why, cid, src) in out {
            let lie = self.claims.get(cid as usize).map(|c| self.claim_text(&c.claim, v, NOBODY)).unwrap_or_default();
            let extra = [("lie", lie)];
            let s = Slots { claim: cid, who: self.vid_term(src), to: NOBODY, extra: &extra, ..Default::default() };
            self.people[v as usize].bark_cd = 0;
            self.exclaim(v, "bark", why, &s, tick, ops);
        }
    }
    /// A secret comes out to these people: what it proves is proved to them, what it undoes is undone.
    pub fn reveal(&mut self, holder: Vid, witnesses: &[Vid], w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let Some((s, _)) = self.secret_of(&self.people[holder as usize]) else { return; };
        self.refresh_facts(holder);
        let supports = if s.supports.is_some() { self.claim_from_topic(s.supports.as_str()) } else { None };
        let collapses = if s.collapses.is_some() { self.claim_from_topic(s.collapses.as_str()) } else { None };
        let facts: Vec<Claim> = self.facts.iter().filter(|f| f.by == holder && f.ongoing).map(|f| f.claim).collect();
        let tick = w.tick(); let mut out = Vec::new();
        for &o in witnesses {
            if o == holder || o >= PLAYER { continue; }
            let test = |c: &Claim| -> i8 {
                if let Some(s) = &supports && c.subj == s.subj && c.pred == s.pred && c.neg == s.neg { return 1; }
                if let Some(x) = &collapses && c.subj == x.subj && c.pred == x.pred && c.neg == x.neg { return -1; }
                if facts.iter().any(|f| f.same_core(c)) { return 1; }
                0
            };
            self.evidence(o, &test, supports, &mut out);
            for f in &facts { let id = self.claim_id(*f, holder, self.now, NO_CLAIM, false); if id != NO_CLAIM { self.set_conf(o, id, 80, o); } }
            if collapses.is_some() || facts.iter().any(|f| f.pred.is_charge()) { self.affect(o, holder, -15, -25, 0); }
        }
        self.people[holder as usize].secret_state |= S_PUBLIC;
        self.flush_evidence(out, tick, ops);
        for c in supports.iter().chain(collapses.iter()) { let id = self.find_claim(c); if id != NO_CLAIM { self.recount(id); } }
    }

    // ---------- the hour and the day ----------
    pub(crate) fn hourly(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>, new_day: bool) {
        let h = self.hour; let reg = w.registry();
        // Larder: what the hour's work made.
        let truce = self.claims.iter().zip(&self.stats).any(|(c, s)| s.stage >= Stage::Custom && !c.claim.neg && matches!(c.claim.pred, Pred::IsFriend | Pred::IsSacred | Pred::IsGod) && c.claim.subj.kind == TermKind::Creature);
        for v in 0..self.people.len() as Vid {
            let p = &self.people[v as usize];
            if !matches!(p.activity, Activity::Work | Activity::Trade) || p.sick_until > self.now { continue; }
            let job = self.job_of(v);
            for (good, rate) in &job.makes {
                let mut made = *rate as u32 * (100 - p.green.min(90) as u32) / 100;
                if *good == Good::Meat && truce { made /= 2; }
                for (need, per) in &job.uses { let have = self.ledger.stock[*need as usize]; made = made.min(have * 10 / (*per).max(1) as u32); }
                for (need, per) in &job.uses { let s = &mut self.ledger.stock[*need as usize]; *s = s.saturating_sub(made * *per as u32 / 10); }
                let s = &mut self.ledger.stock[*good as usize]; *s = (*s + made).min(60_000);
            }
        }
        let pop = self.population();
        let lean = self.ledger.food() < pop * 2;
        if lean && !self.ledger.lean && let Some(v) = (0..self.people.len() as Vid).find(|v| self.people[*v as usize].near_player) { self.bark(v, "lean", &Slots::default(), w.tick(), ops); }
        self.ledger.lean = lean;
        // People with no body in the loaded world still talk.
        for v in 0..self.people.len() as Vid {
            // Work is mostly done alone; talk happens where people meet. Tuned to match the loaded tiers (tier_equivalence test).
            let (skip, n) = { let p = &self.people[v as usize]; (p.loaded || p.dead || !matches!(p.activity, Activity::Gather | Activity::Socialize | Activity::Haul), 1 + p.traits[TALKATIVE] as u32 / 50) };
            if skip { continue; }
            for k in 0..n {
                let pick = (hash2(hash2(self.seed, self.now as u64), (v as u64) << 8 | k as u64) % self.people.len() as u64) as Vid;
                let o = &self.people[pick as usize];
                if pick == v || o.loaded || o.dead || !o.activity.can_talk() || self.people[v as usize].grudge(pick) || o.grudge(v) { continue; }
                let cid = self.pick_gossip(v, pick); if cid == NO_CLAIM { continue; }
                // Only what people would cross a field to say.
                if self.people[pick as usize].conf(cid) >= 30 && k > 0 { continue; }
                let (told, _) = self.tell(v, pick, cid, HearCtx { far: true, ..Default::default() }, reg);
                self.recount(told);
            }
        }
        if new_day { self.daily(w, ops); self.echo_daily(w, ops); }
        self.echo_hourly(w, ops);
        self.stage_check(w, ops, new_day);
        self.faction_check(w, ops, new_day);
        // Outcast: half the village holds that you stole, killed or lied.
        self.player.outcast = self.claims.iter().zip(&self.stats).any(|(c, s)| c.claim.subj == Term::YOU && c.claim.pred.is_charge() && !c.claim.neg && s.stage >= Stage::Custom);
        // Somebody needs something.
        if (h as u32) == 9 {
            for v in 0..self.people.len() as Vid {
                let p = &self.people[v as usize];
                if p.request.is_some() || p.request_day == self.day + 1 || p.grudge(PLAYER) { continue; }
                let job = self.job_of(v);
                let want = if p.need(HUNGER) < 45 || self.ledger.lean { Some(Thing::item(Sym::new("bread"))) } else { let i = (hash2(self.seed ^ self.day as u64, v as u64) % 7) as usize; job.buys.get(i).copied() };
                let Some(thing) = want.filter(|t| reg.exists(*t)) else { continue; };
                if !hash2(self.seed ^ 0x72 ^ self.day as u64, v as u64).is_multiple_of(3) { continue; }
                let qty = 1 + (hash2(self.seed ^ self.day as u64, v as u64 + 99) % 3) as u8;
                let p = &mut self.people[v as usize]; p.request = Some(Request { thing, qty, expires: self.now + self.hticks * 36, asked: false }); p.request_day = self.day + 1;
            }
        }
    }

    fn daily(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let now = self.now; let day_t = self.hticks * 24; let tick = w.tick(); let reg = w.registry();
        self.ledger.day = self.day;
        for v in 0..self.people.len() as Vid {
            if self.people[v as usize].dead { continue; }
            // Held beliefs fade a point a day unless heard again; convictions stay.
            { let p = &mut self.people[v as usize]; for b in p.beliefs.iter_mut() { if b.conf < 70 && now.saturating_sub(b.heard_tick) >= day_t && b.flags & B_SEEN == 0 { b.conf = b.conf.saturating_sub(if b.conf < 30 { 3 } else { 1 }); } } p.beliefs.retain(|b| b.conf >= 10); }
            { let p = &mut self.people[v as usize]; p.low_days = if matches!(p.mood, MoodKind::Low | MoodKind::Miserable) { p.low_days.saturating_add(1) } else { 0 }; }
            if self.people[v as usize].low_days == 3 { let c = Claim::new(Term::VILLAGE, Pred::IsCursed); let id = self.claim_id(c, v, now, NO_CLAIM, false); if id != NO_CLAIM { self.set_conf(v, id, 30, v); } }
            // Promises come due.
            if let Some(pr) = self.people[v as usize].promise && pr.due <= now {
                self.people[v as usize].promise = None;
                if pr.kind == PromiseKind::Bring {
                    self.remember(v, Memory { tick: now, kind: MemKind::Broke, who: Term::YOU, what: pr.what, weight: 60, valence: -30, src: NOBODY, ..Default::default() });
                    let r = self.rel_mut(v, PLAYER); r.trust = r.trust.saturating_sub(15); self.affect(v, PLAYER, -8, 0, 0);
                    let extra = [("what", self.term_name(pr.what, false))];
                    let s = Slots { thing: pr.what, extra: &extra, ..Default::default() };
                    self.exclaim(v, "promise", "broken", &s, tick, ops);
                }
            }
            if self.people[v as usize].request.is_some_and(|r| r.expires <= now) { self.people[v as usize].request = None; }
            // The curious try what they have been told is food.
            let p = &self.people[v as usize];
            if p.traits[CURIOUS] >= 60 && p.tried_day != self.day + 1 {
                let food = p.beliefs.iter().filter(|b| b.conviction() && b.flags & B_ACTED == 0).filter_map(|b| self.claims.get(b.claim as usize).map(|r| (b.claim, r.claim))).find(|(_, c)| c.pred == Pred::IsFood && !c.neg && c.subj.thing().is_some());
                if let Some((cid, c)) = food {
                    let props = self.cache.lex.props(c.subj, reg);
                    self.people[v as usize].tried_day = self.day + 1;
                    if let Some(b) = self.people[v as usize].beliefs.iter_mut().find(|b| b.claim == cid) { b.flags |= B_ACTED; }
                    let s = Slots { subj: c.subj, to: NOBODY, ..Default::default() };
                    if props.get(Prop::Toxic) > 50 {
                        self.people[v as usize].sick_until = now + self.hticks * 12; self.people[v as usize].add_need(REST, -30);
                        let subj = c.subj; let test = move |x: &Claim| -> i8 { if x.subj != subj || x.neg { 0 } else if x.pred == Pred::IsFood { -1 } else if x.pred == Pred::IsPoison { 1 } else { 0 } };
                        let mut out = Vec::new(); self.evidence(v, &test, Some(Claim::new(subj, Pred::IsPoison)), &mut out);
                        self.people[v as usize].bark_cd = 0; self.exclaim(v, "bark", "sick", &s, tick, ops);
                        self.flush_evidence(out, tick, ops);
                    } else { self.bark(v, "tried", &s, tick, ops); }
                }
            }
            // Grudges are aired once a day by those bold enough.
            let p = &self.people[v as usize];
            if p.traits[BOLD] >= 60 && let Some(r) = p.rel.iter().find(|r| r.flags & R_GRUDGE != 0 && r.other < PLAYER && r.confront_day != self.day + 1).copied() {
                let o = r.other; let day = self.day + 1;
                self.rel_mut(v, o).confront_day = day;
                self.affect(v, o, -5, 0, 0); self.affect(o, v, -5, 0, 0); self.clan_strain(v, o, -5);
                let (goal_at, mem) = (self.people[o as usize].pos, self.people[v as usize].mem.iter().filter(|m| m.who == self.vid_term(o) && m.kind.bad()).max_by_key(|m| m.weight).copied());
                { let p = &mut self.people[v as usize]; p.activity = Activity::Confront; p.act_until = now + 300; p.goal_at = goal_at; }
                let s = Slots { who: self.vid_term(o), mem, to: o, ..Default::default() };
                self.people[v as usize].bark_cd = 0;
                if self.exclaim(v, "accuse", "", &s, tick, ops) { self.people[o as usize].bark_cd = 0; self.exclaim(o, "accuse", "answer", &Slots { to: v, ..Default::default() }, tick, ops); }
                // Two hot heads: it comes to a shove.
                if self.people[o as usize].traits[BOLD] >= 80 && self.people[v as usize].traits[BOLD] >= 80 && self.people[v as usize].loaded {
                    ops.push(Op::Hurt { who: self.people[o as usize].id, amount: 1, kind: DamageKind::Blunt, by: self.people[v as usize].id });
                    let at = self.people[v as usize].pos;
                    for x in 0..self.people.len() { if dist2(self.people[x].pos, at) <= 16 * 16 { self.people[x].add_need(SAFETY, -20); } }
                }
            }
            // The faithful leave something at the shrine; believers in you bring it to you.
            let p = &self.people[v as usize];
            if let Some(f) = self.factions.get(p.faith as usize).filter(|f| f.alive && f.kind == FactionKind::Religion) {
                if f.rite == Rite::Tribute && p.near_player && hash2(self.seed ^ self.day as u64, v as u64).is_multiple_of(2) {
                    let gift = self.job_of(v).sells.first().copied().filter(|t| reg.exists(*t)).unwrap_or(Thing::item(Sym::new("bread")));
                    if reg.exists(gift) { ops.push(Op::GiveItem { to: EntityId::PLAYER, thing: gift, count: 1 }); self.bark(v, "tribute", &Slots::default(), tick, ops); }
                } else if self.ledger.food() > self.population() * 3 { let _ = self.ledger.take_food(); }
            }
        }
        self.update_epithet();
    }

    /// What Wrenfold calls you, from what you are most known for.
    pub(crate) fn update_epithet(&mut self) {
        let pl = &self.player; let d = data();
        let kills: u32 = pl.kills.iter().map(|k| k.1 as u32).sum();
        let scores: [(u32, &str); 15] = [(pl.lies as u32 * 60, "liar"), (pl.hits as u32 * 40, "hit"), (kills * 9, "kill"), (pl.felled * 3, "fell"), (pl.dug / 4, "dig"), (pl.placed / 3, "build"), (pl.gifts as u32 * 10, "gift"), (pl.claims * 7, "claim"), (pl.words * 2, "talk"),
            (pl.deaths as u32 * 25, "dead"), (pl.made as u32 * 20, "make"), (pl.bells as u32 * 15, "bell"), (pl.trades as u32 * 5, "trade"), (pl.casts as u32 * 12, "cast"), (3, "quiet")];
        let (best_i, best) = scores.iter().enumerate().max_by_key(|(i, s)| (s.0, std::cmp::Reverse(*i))).map(|(i, s)| (i, *s)).unwrap_or((14, (3, "quiet")));
        let cur = scores.get(self.player.epithet_rank as usize).map(|s| s.0).unwrap_or(0);
        if !self.player.epithet.is_empty() && (best_i as u8 == self.player.epithet_rank || best.0 * 2 < cur * 3) { return; }
        if best.1 == "claim" && self.player.first_subject.is_none() { return; }
        let list = d.list(&format!("epithet_{}", best.1)); if list.is_empty() { return; }
        let t = &list[(hash2(self.seed, best_i as u64) % list.len() as u64) as usize];
        let subj = if best.1 == "kill" { self.player.kills.iter().max_by_key(|k| k.1).map(|k| Term::new(TermKind::Creature, k.0)).unwrap_or(Term::NONE) } else { self.player.first_subject };
        let s = self.term_name(subj, false); let s = s.trim_start_matches("the ");
        let name = t.replace("{S}", &ws_types::text::title_case(s)).replace("{s}", &self.term_name(subj, subj.kind == TermKind::Creature)).replace("{W}", &self.hit_name).replace("{T}", &ws_types::text::title_case(&self.gift_name));
        if name.contains('{') || name.contains("Nothing") { return; }
        self.player.epithet = name; self.player.epithet_rank = best_i as u8;
    }

    /// Villagers near a spot, nearest first.
    pub(crate) fn witnesses(&self, at: BlockPos, r: i32, out: &mut ArrayVec<Vid, 16>) {
        out.clear();
        let mut all: ArrayVec<(i64, Vid), 64> = ArrayVec::new();
        for (i, p) in self.people.iter().enumerate() { if !p.loaded || p.activity == Activity::Sleep { continue; } let d = dist2(p.pos, at); if d <= (r as i64) * (r as i64) { let _ = all.try_push((d, i as Vid)); } }
        all.sort_unstable();
        for (_, v) in all.into_iter().take(16) { out.push(v); }
    }
    pub(crate) fn hold(&self, v: Vid, subj: Term, preds: &[Pred], min: u8) -> Option<u16> {
        self.people[v as usize].beliefs.iter().filter(|b| b.conf >= min).find(|b| self.claims.get(b.claim as usize).is_some_and(|r| r.claim.subj == subj && !r.claim.neg && preds.contains(&r.claim.pred))).map(|b| b.claim)
    }
}
