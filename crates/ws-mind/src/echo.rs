//! The human side of echoes (docs/ECHOES.md): a person is a hole when they are gone. Roles stop being done and are taken
//! up by someone worse or unwilling; the living grieve each in their way; property, debts, grudges and secrets pass on;
//! children grow up shaped by what they saw; the unseen killing gets blamed on somebody and tried; a famous thing is
//! asked after, borrowed, stolen and misused; and forgiveness can be earned. Read-only queries for the echo engine are
//! at the end. Nothing here decides *when* an echo blooms: that is the Director's.
use crate::{model::*, voice::*, MindState};
use serde::{Deserialize, Serialize};
use ws_types::rng::hash2;
use ws_types::*;

/// Someone who is gone, and what their going left behind.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Hole {
    pub who: Vid, pub job: Sym, pub day: u32,
    /// Who did it: PLAYER, a villager, or NOBODY (beast, hunger, accident).
    pub by: Vid,
    /// Somebody saw who did it.
    pub seen: bool,
    /// Who took up the work, if anyone has; and whether they wanted to.
    pub filled_by: Vid, pub unwilling: bool,
    pub grave: BlockPos, pub last_words: String,
    /// Who came into their things, debts and quarrels.
    pub heir: Vid,
    /// Who the village blames, when nobody saw.
    pub blamed: Vid,
    /// Bitmask of people who have stood at the grave.
    pub visitors: u64,
    pub flowers: u8,
}

/// Something the dead meant to say, now in someone else's keeping.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Letter { pub from: Vid, pub holder: Vid, pub text: String, pub delivered: bool }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum TrialState { #[default] Called, Guilty, Cleared, Confessed }
/// The village trying someone for a thing nobody saw.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Trial { pub accused: Vid, pub victim: Vid, pub charge: u16, pub day: u32, pub state: TrialState, /** who really did it */ pub culprit: Vid }

/// A thing of yours the village cannot stop talking about.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Famous {
    pub thing: Thing, pub name: String, pub fame: u8,
    /// Who has it: PLAYER or a villager.
    pub holder: Vid,
    /// Who wants it most.
    pub wanter: Vid,
    pub asked: u8, pub refused: u8, pub lent_day: u32, pub stolen: bool, pub misused: bool, pub ask_day: u32,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Echo { pub holes: Vec<Hole>, pub letters: Vec<Letter>, pub trials: Vec<Trial>, pub famous: Option<Famous>, pub graveyard: BlockPos }

impl Echo {
    /// Drops whatever a damaged or foreign save points at that does not exist. `n` = number of people.
    pub(crate) fn validate(&mut self, n: Vid) {
        let ok = |v: Vid| v < n || v == PLAYER || v == NOBODY;
        self.holes.truncate(64); self.letters.truncate(64); self.trials.truncate(16);
        self.holes.retain(|h| h.who < n && ok(h.by) && ok(h.filled_by) && ok(h.heir) && ok(h.blamed));
        for h in &mut self.holes { h.last_words = ws_types::text::clean(&h.last_words, limits::SAY_LEN); }
        self.letters.retain(|l| l.from < n && ok(l.holder)); for l in &mut self.letters { l.text = ws_types::text::clean(&l.text, limits::SAY_LEN); }
        self.trials.retain(|t| ok(t.accused) && t.victim < n && ok(t.culprit));
        if self.famous.as_ref().is_some_and(|f| !ok(f.holder) || !ok(f.wanter)) { self.famous = None; }
        if let Some(f) = &mut self.famous { f.name = ws_types::text::clean(&f.name, limits::NAME_LEN); f.fame = f.fame.min(100); }
    }
}

// ---------- what the echo engine may ask ----------
#[derive(Clone, Debug, PartialEq)] pub struct Bond { pub from: EntityId, pub to: EntityId, pub affinity: i8, pub tie: Sym, pub grudge: bool }
#[derive(Clone, Debug, PartialEq)] pub struct Sighting { pub who: EntityId, pub tick: u32, pub kind: MemKind, pub about: Term, pub first_hand: bool, pub weight: u8 }
#[derive(Clone, Debug, PartialEq)] pub struct SecretView { pub holder: EntityId, pub text: String, pub known_by: Vec<EntityId>, pub player_knows: bool, pub public: bool }
#[derive(Clone, Debug, PartialEq)] pub struct RoleView { pub job: Sym, pub last: EntityId, pub last_name: String, pub since_day: u32, pub filled_by: Option<EntityId>, pub unwilling: bool }
#[derive(Clone, Debug, PartialEq)] pub struct GraveView { pub who: EntityId, pub name: String, pub at: BlockPos, pub visitors: Vec<EntityId>, pub flowers: u8, pub killed_by_player: bool, pub seen: bool, pub blamed: Option<EntityId>, pub heir: Option<EntityId>, pub last_words: String }

fn bit(v: Vid) -> u64 { 1u64 << (v as u64 & 63) }

impl MindState {
    pub(crate) fn living(&self) -> impl Iterator<Item = Vid> + '_ { (0..self.people.len() as Vid).filter(|v| !self.people[*v as usize].dead) }
    fn graveyard(&self) -> BlockPos { if self.echo.graveyard != BlockPos::default() { self.echo.graveyard } else if !self.roads.is_empty() { BlockPos::new(8, 0, -124) } else { self.square.offset(0, -self.square.y, -26) } }
    pub(crate) fn hole_of(&self, v: Vid) -> Option<&Hole> { self.echo.holes.iter().find(|h| h.who == v) }
    /// Is there anybody doing this job?
    pub(crate) fn role_kept(&self, job: &str) -> bool { self.people.iter().any(|p| !p.dead && p.job.as_str() == job) }
    /// The gatherings need somebody to ring them in: the keeper, or failing that the elder.
    pub(crate) fn bell_kept(&self) -> bool { !self.people.iter().any(|p| matches!(p.job.as_str(), "keeper" | "elder")) || self.role_kept("keeper") || self.role_kept("elder") }

    /// Someone has died. `by`: PLAYER, a villager, or NOBODY. `ws`: who saw it happen.
    pub(crate) fn on_death(&mut self, d: Vid, by: Vid, ws: &[Vid], w: &dyn WorldRead, ops: &mut Vec<Op>) {
        if self.echo.holes.iter().any(|h| h.who == d) || self.echo.holes.len() >= 64 { return; }
        let now = self.now; let tick = w.tick(); let reg = w.registry();
        let seen = ws.iter().any(|o| *o != d);
        let (name, first, job, home) = { let p = &self.people[d as usize]; (p.name.clone(), p.first.clone(), p.job, p.home) };
        let dt = self.vid_term(d);
        // Heir: spouse, then closest kin, then the dearest friend.
        let heir = self.people[d as usize].rel.iter().filter(|r| r.other < PLAYER && !self.people[r.other as usize].dead && r.affinity >= 30)
            .max_by_key(|r| ((r.flags & R_SPOUSE != 0) as i32 * 300 + (r.flags & R_KIN != 0) as i32 * 200 + r.affinity as i32, std::cmp::Reverse(r.other))).map(|r| r.other).unwrap_or(NOBODY);
        // Last words, if anyone was there to hear them: what weighed on them most.
        let last_words = if seen {
            let p = &self.people[d as usize];
            let loved = p.rel.iter().filter(|r| r.other < PLAYER && r.affinity >= 50).max_by_key(|r| r.affinity).map(|r| self.first_name(r.other).to_string());
            let secret = self.secret_of(p).filter(|_| p.secret_state & (S_CONFESSED | S_PUBLIC) == 0).map(|s| s.0.confess.split(['.', '?', '!']).next().unwrap_or("").trim().to_string()).filter(|s| s.len() > 8);
            match (secret, loved) { (Some(s), _) if hash2(self.seed, d as u64 ^ 0x1a57).is_multiple_of(2) => format!("{s}…"), (_, Some(l)) => format!("Tell {l}… tell {l} I…"), (Some(s), None) => format!("{s}…"), _ => "Not like this.".to_string() }
        } else { String::new() };
        let n = self.echo.holes.len() as i32;
        // somebody of another settlement is buried at home, not in Wrenfold
        let yard = self.graveyard(); let yard = if yard.dist2(BlockPos::new(home.x, yard.y, home.z)) > 160 * 160 { BlockPos::new(home.x + 9, 0, home.z + 7) } else { yard }; let grave = BlockPos::new(yard.x + (n % 6) * 3, 0, yard.z - (n / 6) * 3);
        self.echo.holes.push(Hole { who: d, job, day: self.day, by, seen, filled_by: NOBODY, unwilling: false, grave, last_words: last_words.clone(), heir, blamed: NOBODY, visitors: 0, flowers: 0 });
        // A grave, and a mark on it.
        let stone = ["standing_stone", "cairn", "stone"].iter().map(|k| Sym::new(k)).find(|k| reg.block_ix.contains_key(k));
        if let Some(k) = stone && self.works.queue.len() < crate::works::QUEUE_CAP { self.works.queue.push((now + self.hticks * 3, grave, k, true)); }
        // Those who saw remember the words; those who loved them start to grieve, each their own way.
        for o in self.living().collect::<Vec<_>>() {
            let rel = self.rel_of(o, d); let close = rel.flags & (R_KIN | R_SPOUSE | R_FRIEND) != 0 || rel.affinity >= 40;
            if !close { continue; }
            let p = &self.people[o as usize]; let t = p.traits;
            let knows_killer = by != NOBODY && (ws.contains(&o) || self.hold(o, self.vid_term(by), &[Pred::Killed], 60).is_some());
            let form = if p.is_child() { GriefForm::Silence } else if t[DEVOUT] >= 60 { GriefForm::Prayer } else if t[BOLD] >= 70 && t[KIND] < 50 && knows_killer { GriefForm::Revenge } else if t[KIND] >= 75 { GriefForm::Forgiveness }
                else if t[GREEDY] >= 55 || p.need(PURPOSE) < 40 { GriefForm::Drink } else if t[TALKATIVE] <= 40 { GriefForm::Silence } else { GriefForm::Work };
            let p = &mut self.people[o as usize]; p.grief = (form, d, self.day);
        }
        // What they had goes to the heir: debts both ways, quarrels at half, the secret, the stock on their shelf.
        if heir < PLAYER {
            let rels: ArrayVec<Relation, 16> = self.people[d as usize].rel.clone();
            for r in rels.iter() {
                if r.other >= PLAYER || r.other == heir || self.people[r.other as usize].dead { continue; }
                if r.debt != 0 { let h = self.rel_mut(heir, r.other); h.debt = h.debt.saturating_add(r.debt); let back = self.rel_mut(r.other, heir); back.debt = back.debt.saturating_sub(r.debt); }
                if r.flags & R_GRUDGE != 0 { let cur = self.rel_of(heir, r.other).affinity as i32; let half = r.affinity as i32 / 2; if cur > half { let h = self.rel_mut(heir, r.other); h.affinity = half as i8; h.flags |= R_RIVAL; } self.clan_strain(heir, r.other, -10); }
            }
            let stock = self.people[d as usize].stock; let hp = &mut self.people[heir as usize]; hp.legacy = (job, stock);
            // The heir finds what the dead kept hidden, and what they meant to say to you.
            if self.secret_of(&self.people[d as usize]).is_some() { self.people[d as usize].secret_known |= bit(heir); }
            let pr = self.rel_of(d, PLAYER);
            let secret = self.secret_of(&self.people[d as usize]).filter(|_| self.people[d as usize].secret_state & S_CONFESSED == 0).map(|s| s.0.confess.clone());
            let text = if by == PLAYER && pr.affinity >= 30 { Some(format!("I never told you, but I counted you a friend. Whatever comes of the valley, I was glad you fell out of the sky onto our knoll. {first}")) }
                else if pr.affinity >= 40 { secret.clone().map(|s| format!("If you are reading this I never found the nerve to say it aloud. {s} Do what you think right with it. {first}")).or_else(|| Some(format!("You were good to me. There is a little put by under my bed; {} is to see you get it. {first}", self.first_name(heir)))) }
                else if self.people[d as usize].promise.is_some() || self.people[d as usize].request.is_some() { Some(format!("You said you would come back with it. I waited at the door most evenings. No matter now. {first}")) }
                else { None };
            if let Some(text) = text && self.echo.letters.len() < 32 { self.echo.letters.push(Letter { from: d, holder: heir, text, delivered: false }); }
        }
        let cause = if by == PLAYER && seen { format!("You killed {name}. It was seen.") } else if by == PLAYER { format!("{name} was found dead. Nobody saw who did it.") } else { format!("{name} is dead.") };
        ops.push(Op::Record(Box::new(HistoryEntry { tick, kind: EntryKind::Death, title: format!("{name} is gone"), text: format!("{} has no {} now.{}", self.village, crate::data::data().jobs[crate::data::data().job(job) as usize].name.to_lowercase(), if heir < PLAYER { format!(" {} has the keys.", self.first_name(heir)) } else { String::new() }),
            cause: Cause { kind: if by == PLAYER { CauseKind::Deed } else { CauseKind::Neglect }, actor: if by == PLAYER && seen { "you".into() } else { "nobody knows".into() }, actor_id: if by == PLAYER && seen { EntityId::PLAYER } else { EntityId::NONE }, line: cause, at: home, ..Default::default() }, weight: 70, ..Default::default() })));
        let _ = dt;
        self.alarm();
    }

    /// A charge someone has come to believe: if it is about the death of someone they loved, it lands on the accused.
    pub(crate) fn charge_lands(&mut self, v: Vid, cid: u16) {
        let Some(rec) = self.claims.get(cid as usize).copied() else { return; };
        if rec.claim.pred != Pred::Killed || rec.claim.neg || self.people[v as usize].conf(cid) < 60 { return; }
        let victim = self.term_vid(rec.claim.obj); let accused = self.term_vid(rec.claim.subj);
        if victim >= PLAYER || accused == NOBODY || accused == v { return; }
        if let Some(b) = self.people[v as usize].beliefs.iter_mut().find(|b| b.claim == cid) { if b.flags & B_ACTED != 0 { return; } b.flags |= B_ACTED; }
        let rel = self.rel_of(v, victim); let close = rel.flags & (R_KIN | R_SPOUSE | R_FRIEND) != 0 || rel.affinity >= 40;
        let now = self.now;
        self.remember(v, Memory { tick: now, kind: MemKind::Harmed, who: rec.claim.subj, what: rec.claim.obj, weight: if close { 100 } else { 60 }, valence: -80, src: NOBODY, ..Default::default() });
        { let r = self.rel_mut(v, accused); r.loss = r.loss.saturating_add(if close { 200 } else { 60 }); }
        if close { self.affect(v, accused, -80, -60, 30); } else { self.affect(v, accused, -30, -25, 20); }
        if close && self.people[v as usize].grief.0 != GriefForm::None && self.people[v as usize].traits[BOLD] >= 70 && self.people[v as usize].traits[KIND] < 50 { self.people[v as usize].grief.0 = GriefForm::Revenge; }
    }

    /// Hourly part: letters find you, mourners go to the grave, the famous thing does its work on people.
    pub(crate) fn echo_hourly(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let now = self.now; let tick = w.tick(); let h = self.hour as u32; let reg = w.registry();
        // A letter is brought to you by whoever was left holding it.
        for i in 0..self.echo.letters.len() {
            let l = self.echo.letters[i].clone();
            if l.delivered || l.holder >= PLAYER { continue; }
            let hp = &self.people[l.holder as usize];
            if hp.dead || !hp.near_player || hp.activity == Activity::Sleep || self.day <= self.hole_of(l.from).map(|x| x.day).unwrap_or(0) { continue; }
            // Not from the hand of someone who holds you to blame.
            if hp.grudge(PLAYER) { continue; }
            self.echo.letters[i].delivered = true;
            let extra = [("letter", l.text.clone())];
            let s = Slots { who: self.vid_term(l.from), extra: &extra, ..Default::default() };
            let id = hp.id; let ppos = self.player.pos;
            { let p = &mut self.people[l.holder as usize]; p.activity = Activity::Errand; p.act_until = now + 400; p.errand = (ppos, GoalKind::Seek); p.bark_cd = 0; }
            ops.push(Op::Goal { who: id, goal: GoalKind::Seek, target: EntityId::PLAYER, at: ppos, ticks: 0, speed_pct: 100 });
            self.exclaim(l.holder, "letter", "", &s, tick, ops);
            break;
        }
        // Late afternoon: the ones who grieve go to the grave. Some bring flowers.
        if h == 16 {
            for hi in 0..self.echo.holes.len() {
                let (dead, grave, day) = { let x = &self.echo.holes[hi]; (x.who, x.grave, x.day) };
                if self.day > day + 12 && !(self.day - day).is_multiple_of(6) { continue; }
                let mut n = 0;
                for o in self.living().collect::<Vec<_>>() {
                    let p = &self.people[o as usize];
                    if p.grief.1 != dead || p.grief.0 == GriefForm::None || !p.loaded || matches!(p.activity, Activity::Errand | Activity::Flee | Activity::Hide) || n >= 3 { continue; }
                    if matches!(p.grief.0, GriefForm::Drink | GriefForm::Work) && !hash2(self.seed ^ self.day as u64, o as u64).is_multiple_of(3) { continue; }
                    n += 1;
                    let p = &mut self.people[o as usize]; p.activity = Activity::Errand; p.act_until = now + 700; p.errand = (grave.offset(1 - n, 0, 2), GoalKind::Worship);
                    self.echo.holes[hi].visitors |= bit(o);
                    let flower = ["daisy", "poppy", "bluebell"].iter().map(|k| Sym::new(k)).find(|k| reg.block_ix.contains_key(k));
                    if let Some(k) = flower && self.echo.holes[hi].flowers < 12 && self.works.queue.len() < crate::works::QUEUE_CAP {
                        let f = self.echo.holes[hi].flowers as i32; self.echo.holes[hi].flowers += 1;
                        self.works.queue.push((now + 500, grave.offset([1, -1, 0, 0, 1, -1][(f % 6) as usize], 0, [0, 0, 1, -1, 1, 1][(f % 6) as usize]), k, true));
                    }
                    if n == 1 { let s = Slots { who: self.vid_term(dead), to: NOBODY, ..Default::default() }; self.bark(o, "grave", &s, tick, ops); }
                }
            }
        }
        self.famous_hourly(w, ops);
    }

    /// Daily part: work is taken up, the unseen is blamed, children grow, grief moves on, wrongs are slowly paid down.
    pub(crate) fn echo_daily(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let tick = w.tick(); let d = crate::data::data();
        // Two days on, somebody has to do the work. Kin or apprentice first; whoever can best be spared otherwise.
        for hi in 0..self.echo.holes.len() {
            let hole = self.echo.holes[hi].clone();
            if hole.filled_by != NOBODY || self.day < hole.day + 2 || self.role_kept(hole.job.as_str()) || matches!(hole.job.as_str(), "child" | "villager") { continue; }
            let cand = self.living().filter(|v| { let p = &self.people[*v as usize]; !p.is_child() && p.job != hole.job && (matches!(p.job.as_str(), "villager" | "builder" | "woodcutter" | "herder" | "trader") || self.people.iter().filter(|o| !o.dead && o.job == p.job).count() >= 2 || *v == hole.heir) })
                .max_by_key(|v| { let p = &self.people[*v as usize]; let r = self.rel_of(*v, hole.who); ((*v == hole.heir) as i32 * 60 + (r.flags & R_MENTOR != 0) as i32 * 80 + (r.flags & R_KIN != 0) as i32 * 30 + (100 - p.need(PURPOSE) as i32) / 2, std::cmp::Reverse(*v)) });
            let Some(v) = cand else { continue; };
            // Unwilling when it is not what they would have chosen: no tie to the dead, and happy where they were.
            let r = self.rel_of(v, hole.who);
            let unwilling = r.flags & (R_MENTOR | R_KIN | R_SPOUSE) == 0 && self.people[v as usize].need(PURPOSE) >= 50;
            let old = self.people[v as usize].job;
            let place = self.people[hole.who as usize].work;
            { let p = &mut self.people[v as usize]; p.old_job = old; p.job = hole.job; p.skill = if r.flags & R_MENTOR != 0 { 70 } else { 45 }; p.work = place; p.unwilling = unwilling; p.stock = [1; 4]; }
            self.echo.holes[hi].filled_by = v; self.echo.holes[hi].unwilling = unwilling;
            let job_name = d.jobs[d.job(hole.job) as usize].name.to_lowercase();
            let extra = [("job", job_name.clone())];
            let s = Slots { who: self.vid_term(hole.who), to: NOBODY, extra: &extra, ..Default::default() };
            self.people[v as usize].bark_cd = 0;
            self.exclaim(v, "bark", if unwilling { "role_unwilling" } else { "role_taken" }, &s, tick, ops);
            let (vn, dn) = (self.people[v as usize].name.clone(), self.people[hole.who as usize].first.clone());
            ops.push(Op::Record(Box::new(HistoryEntry { tick, kind: EntryKind::Deed, title: format!("{vn} is the {job_name} now"), text: if unwilling { format!("Nobody else would. {} never asked for {dn}'s work and does it badly.", self.people[v as usize].first) } else { format!("{} had watched {dn} at it long enough to try.", self.people[v as usize].first) },
                cause: Cause { kind: CauseKind::Neglect, actor: dn.clone(), line: format!("{dn} died and the work still wanted doing."), at: self.people[v as usize].work, ..Default::default() }, weight: 40, ..Default::default() })));
        }
        // The day after a death nobody saw, the village settles on somebody: whoever the dead had most cause to fear.
        for hi in 0..self.echo.holes.len() {
            let hole = self.echo.holes[hi].clone();
            if hole.seen || hole.by == NOBODY || hole.blamed != NOBODY || self.day < hole.day + 1 || self.echo.trials.iter().any(|t| t.victim == hole.who) { continue; }
            let suspect = self.living().filter(|v| *v != hole.by && !self.people[*v as usize].is_child())
                .max_by_key(|v| { let a = self.rel_of(hole.who, *v); let b = self.rel_of(*v, hole.who); (-(a.affinity as i32) - b.affinity as i32 + (a.flags & (R_RIVAL | R_GRUDGE) != 0) as i32 * 60 + a.debt.unsigned_abs().min(60) as i32 + self.people[*v as usize].traits[GREEDY] as i32 / 4, std::cmp::Reverse(*v)) });
            let Some(sus) = suspect else { continue; };
            let c = Claim::new(self.vid_term(sus), Pred::Killed).about(self.vid_term(hole.who));
            let cid = self.claim_id(c, NOBODY, self.now, NO_CLAIM, false); if cid == NO_CLAIM { continue; }
            self.echo.holes[hi].blamed = sus;
            // It starts with the ones who loved the dead.
            for o in self.living().collect::<Vec<_>>() { if o != sus && self.people[o as usize].grief.1 == hole.who && self.people[o as usize].grief.0 != GriefForm::None { self.set_conf(o, cid, 65, o); self.people[o as usize].eager = cid; } }
            self.recount(cid);
            if self.echo.trials.len() < 8 { self.echo.trials.push(Trial { accused: sus, victim: hole.who, charge: cid, day: self.day + 1, state: TrialState::Called, culprit: hole.by }); }
            let (sn, dn) = (self.people[sus as usize].name.clone(), self.people[hole.who as usize].name.clone());
            ops.push(Op::Record(Box::new(HistoryEntry { tick, kind: EntryKind::Rumor, title: format!("They are saying {sn} did it"), text: format!("Nobody saw who killed {dn}. {} and {} had quarrelled. That was enough.", self.people[sus as usize].first, self.people[hole.who as usize].first),
                cause: Cause { kind: CauseKind::Belief, actor: self.village.clone(), line: format!("Nobody saw {dn} die, and a village wants a name."), at: self.square, ..Default::default() }, believed: Some(format!("{sn} killed {dn}.")), weight: 50, ..Default::default() })));
        }
        for v in self.living().collect::<Vec<_>>() {
            // Children grow a year a day, and take after who raised them and what they watched you do.
            if self.people[v as usize].is_child() || self.people[v as usize].growing {
                let (mut kills, mut gifts, mut builds, mut harms) = (0u8, 0u8, 0u8, 0u8);
                for m in self.people[v as usize].mem.iter().filter(|m| m.who == Term::YOU) { match m.kind { MemKind::SawKill => kills += 1, MemKind::Gifted | MemKind::Helped | MemKind::Praised => gifts += 1, MemKind::SawBuild | MemKind::SawPlant | MemKind::SawMiracle => builds += 1, MemKind::Harmed | MemKind::Robbed | MemKind::Threatened | MemKind::Lied => harms += 1, _ => {} } }
                let p = &mut self.people[v as usize];
                p.shaped = [p.shaped[0].max(kills), p.shaped[1].max(gifts), p.shaped[2].max(builds), p.shaped[3].max(harms)];
                p.age = p.age.saturating_add(1); p.growing = p.age < 16;
                if p.age == 14 { self.come_of_age(v, tick, ops); }
            }
            // Grief moves: revenge cools or hardens, the forgiving forgive, the rest come back to themselves in a fortnight.
            let (form, whom, since) = self.people[v as usize].grief;
            if form != GriefForm::None {
                let days = self.day.saturating_sub(since);
                let killer = self.hole_of(whom).map(|x| x.by).unwrap_or(NOBODY);
                match form {
                    GriefForm::Drink => { self.people[v as usize].add_need(PURPOSE, -6); self.people[v as usize].add_need(REST, -10); if days >= 4 { self.people[v as usize].skill = self.people[v as usize].skill.saturating_sub(3).max(40); } }
                    GriefForm::Work => { self.people[v as usize].add_need(PURPOSE, 10); self.people[v as usize].add_need(COMPANY, -8); }
                    GriefForm::Prayer => { self.people[v as usize].add_need(WONDER, 5); }
                    GriefForm::Forgiveness if days >= 3 && killer != NOBODY && self.hold(v, self.vid_term(killer), &[Pred::Killed], 60).is_some() && self.rel_of(v, killer).owned => { self.forgive(v, killer, tick, ops); }
                    _ => {}
                }
                if days >= 14 && form != GriefForm::Revenge { self.people[v as usize].grief.0 = GriefForm::None; }
            }
            // Someone made to do a dead friend's work resents it a little more each day, and gets a little better at it.
            if self.people[v as usize].skill < 100 && !self.people[v as usize].is_child() { let p = &mut self.people[v as usize]; p.skill = (p.skill + if p.unwilling { 1 } else { 3 }).min(if p.unwilling { 70 } else { 95 }); if p.unwilling { p.add_need(PURPOSE, -8); } }
            // A wrong that has been owned up to is paid down by time as well as by gifts.
            if let Some(r) = self.people[v as usize].rel.iter_mut().find(|r| r.other == PLAYER && r.owned && r.loss > 0) { r.loss = r.loss.saturating_sub(4); }
        }
        // No healer: the sick stay sick. No smith: tools wear out and are not replaced.
        if !self.role_kept("healer") { let now = self.now; let ht = self.hticks; for p in self.people.iter_mut().filter(|p| !p.dead && p.sick_until > now) { p.sick_until += ht * 12; } }
        if !self.role_kept("smith") { let t = &mut self.ledger.stock[Good::Tool as usize]; *t = t.saturating_sub(10); }
    }

    /// Fourteen: a child becomes one of the village. What they turn to depends on who raised them and what they saw.
    fn come_of_age(&mut self, v: Vid, tick: u64, ops: &mut Vec<Op>) {
        let d = crate::data::data();
        let guardian = self.people[v as usize].rel.iter().filter(|r| r.other < PLAYER && r.flags & R_KIN != 0).max_by_key(|r| r.affinity).map(|r| r.other);
        let [kills, gifts, builds, harms] = self.people[v as usize].shaped;
        // A job the village lacks comes first; then what they watched you do; then the family trade.
        let empty = ["baker", "healer", "smith", "hunter", "keeper", "farmer"].iter().find(|j| !self.role_kept(j) && d.jobs.iter().any(|x| x.key.as_str() == **j)).map(|j| Sym::new(j));
        let from_you = if kills >= 2 && kills >= gifts { Some("hunter") } else if builds >= 2 { Some("builder") } else if gifts >= 3 { Some("healer") } else { None };
        let job = empty.or_else(|| from_you.map(Sym::new)).or_else(|| guardian.map(|g| self.people[g as usize].job).filter(|j| !matches!(j.as_str(), "elder" | "child"))).unwrap_or_else(|| Sym::new("farmer"));
        let gt = guardian.map(|g| self.people[g as usize].traits);
        let work = self.people.iter().find(|p| p.job == job && p.key != self.people[v as usize].key).map(|p| p.work).unwrap_or(self.people[v as usize].work);
        let p = &mut self.people[v as usize];
        if let Some(gt) = gt { for i in 0..6 { p.traits[i] = ((p.traits[i] as u16 * 2 + gt[i] as u16) / 3) as u8; } }
        p.traits[BOLD] = (p.traits[BOLD] as i32 + kills as i32 * 6 + harms as i32 * 4).clamp(0, 100) as u8;
        p.traits[KIND] = (p.traits[KIND] as i32 + gifts as i32 * 5 - kills as i32 * 4 - harms as i32 * 6).clamp(0, 100) as u8;
        p.traits[CURIOUS] = (p.traits[CURIOUS] as i32 + builds as i32 * 4 - 15).clamp(0, 100) as u8;
        p.old_job = p.job; p.job = job; p.skill = 55; p.work = work;
        let name = p.name.clone(); let first = p.first.clone();
        let jn = d.jobs[d.job(job) as usize].name.to_lowercase();
        let why = if empty.is_some() { format!("There was nobody else to be the {jn}.") } else if let Some(y) = from_you { format!("{first} grew up watching you, and chose to be a {y}.") } else { "It is the family's work.".to_string() };
        self.people[v as usize].bark_cd = 0;
        let extra = [("job", jn.clone())];
        self.exclaim(v, "bark", "grown", &Slots { to: NOBODY, extra: &extra, ..Default::default() }, tick, ops);
        ops.push(Op::Record(Box::new(HistoryEntry { tick, kind: EntryKind::Deed, title: format!("{name} is grown"), text: format!("{first} is the {jn} now. {why}"), cause: Cause { kind: if from_you.is_some() && empty.is_none() { CauseKind::Deed } else { CauseKind::Neglect }, actor: if from_you.is_some() { "you".into() } else { first.clone() }, line: why, at: work,
            counts: vec![("kills seen".into(), kills as u32), ("kindnesses seen".into(), gifts as u32), ("makings seen".into(), builds as u32), ("harms seen".into(), harms as u32)], ..Default::default() }, weight: 45, ..Default::default() })));
    }

    /// `v` lets go of what `whom` did. The memory stays; the grudge does not.
    pub(crate) fn forgive(&mut self, v: Vid, whom: Vid, tick: u64, ops: &mut Vec<Op>) {
        let r = self.rel_mut(v, whom); if r.flags & R_GRUDGE == 0 && r.affinity > -20 { return; }
        r.affinity = r.affinity.max(-15); r.flags &= !R_GRUDGE; r.loss = 0; r.fear = r.fear.min(20);
        let dead = self.people[v as usize].grief.1;
        if self.people[v as usize].grief.0 == GriefForm::Revenge { self.people[v as usize].grief.0 = GriefForm::Silence; }
        let s = Slots { who: self.vid_term(dead), to: whom, ..Default::default() };
        self.people[v as usize].bark_cd = 0;
        self.exclaim(v, "forgive", "", &s, tick, ops);
        if whom == PLAYER { let (vn, dn) = (self.people[v as usize].name.clone(), self.people.get(dead as usize).map(|p| p.first.clone()).unwrap_or_default());
            ops.push(Op::Record(Box::new(HistoryEntry { tick, kind: EntryKind::Deed, title: format!("{vn} forgave you"), text: format!("Not forgotten. Forgiven.{}", if dn.is_empty() { String::new() } else { format!(" {dn}'s name still stops the talk at the bell.") }), cause: Cause { kind: CauseKind::Deed, actor: "you".into(), actor_id: EntityId::PLAYER, line: "You owned up to it and kept coming back.".into(), at: self.people[v as usize].pos, ..Default::default() }, weight: 55, ..Default::default() }))); }
    }
    /// The player said to `v` that they did it (killed `victim`). Owning up is where forgiveness starts and where a wrongful trial ends.
    pub(crate) fn owned_up(&mut self, v: Vid, victim: Vid, tick: u64, ops: &mut Vec<Op>) {
        { let r = self.rel_mut(v, PLAYER); r.owned = true; }
        // Whoever stood accused of it is cleared in this listener's eyes, and at the trial if it has not been held.
        for i in 0..self.echo.trials.len() {
            let t = self.echo.trials[i]; if t.victim != victim || t.culprit != PLAYER { continue; }
            if let Some(b) = self.people[v as usize].beliefs.iter_mut().find(|b| b.claim == t.charge) { b.conf = 0; }
            self.people[v as usize].beliefs.retain(|b| b.conf >= 10);
            self.recount(t.charge);
            if matches!(t.state, TrialState::Called | TrialState::Guilty) {
                let was_guilty = t.state == TrialState::Guilty;
                self.echo.trials[i].state = TrialState::Confessed;
                if was_guilty { self.people[t.accused as usize].outcast = false; }
                let (an, dn) = (self.people[t.accused as usize].name.clone(), self.people[victim as usize].name.clone());
                ops.push(Op::Record(Box::new(HistoryEntry { tick, kind: EntryKind::Deed, title: format!("{an} did not do it"), text: format!("You told {} that you killed {dn}.{}", self.people[v as usize].first, if was_guilty { format!(" {} had already been put out of the village for it.", self.people[t.accused as usize].first) } else { String::new() }),
                    cause: Cause { kind: CauseKind::Words, actor: "you".into(), actor_id: EntityId::PLAYER, line: format!("You owned up to killing {dn}."), at: self.people[v as usize].pos, ..Default::default() }, weight: 60, ..Default::default() })));
            }
        }
    }

    /// The evening gathering hears any charge that is due. The verdict is whatever the people standing there believe.
    pub(crate) fn hold_trials(&mut self, present: &[Vid], tick: u64, ops: &mut Vec<Op>) {
        for i in 0..self.echo.trials.len() {
            let t = self.echo.trials[i];
            if t.state != TrialState::Called || self.day < t.day || present.len() < 3 { continue; }
            let denial = self.claims.get(t.charge as usize).map(|r| self.find_claim(&r.claim.denial())).unwrap_or(NO_CLAIM);
            let (mut yes, mut no) = (0, 0);
            for &v in present { if v == t.accused { continue; } let p = &self.people[v as usize]; if p.conf(t.charge) >= 50 && p.conf(denial) < p.conf(t.charge) { yes += 1; } else if p.conf(denial) >= 30 || p.affinity(t.accused) >= 40 { no += 1; } }
            let guilty = yes > no && yes * 3 >= present.len().saturating_sub(1);
            self.echo.trials[i].state = if guilty { TrialState::Guilty } else { TrialState::Cleared };
            let judge = present.iter().copied().filter(|v| *v != t.accused).max_by_key(|v| (self.job_of(*v).respected, self.people[*v as usize].age, std::cmp::Reverse(*v))).unwrap_or(present[0]);
            let extra = [("yes", count_word(yes as u32)), ("no", count_word(no as u32))];
            let s = Slots { who: self.vid_term(t.accused), obj: self.vid_term(t.victim), to: NOBODY, extra: &extra, ..Default::default() };
            self.people[judge as usize].bark_cd = 0;
            self.exclaim(judge, "trial", if guilty { "guilty" } else { "cleared" }, &s, tick, ops);
            if present.contains(&t.accused) { self.people[t.accused as usize].bark_cd = 0; self.exclaim(t.accused, "trial", if guilty { "accused_guilty" } else { "accused_cleared" }, &Slots { obj: self.vid_term(t.victim), to: NOBODY, ..Default::default() }, tick, ops); }
            if guilty { self.people[t.accused as usize].outcast = true; for &v in present { if v != t.accused { self.affect(v, t.accused, -25, -30, 10); } } }
            else if let Some(r) = self.claims.get(t.charge as usize).copied() { let _ = r; for &v in present { if let Some(b) = self.people[v as usize].beliefs.iter_mut().find(|b| b.claim == t.charge) { b.conf /= 2; } } self.recount(t.charge); }
            let (an, dn) = (self.people[t.accused as usize].name.clone(), self.people[t.victim as usize].name.clone());
            ops.push(Op::Record(Box::new(HistoryEntry { tick, kind: EntryKind::Feud, title: if guilty { format!("{an} is put out of {}", self.village) } else { format!("{an} is let go") }, text: format!("{yes} held that {} killed {dn}; {no} would not have it.{}", self.people[t.accused as usize].first, if guilty { " No trade, no bed indoors." } else { "" }),
                cause: Cause { kind: CauseKind::Belief, actor: self.village.clone(), line: format!("Nobody saw {dn} die."), at: self.square, counts: vec![("for".into(), yes as u32), ("against".into(), no as u32)], ..Default::default() }, believed: Some(format!("{an} killed {dn}.")), weight: 65, ..Default::default() })));
            ops.push(Op::Toast { title: if guilty { format!("{an} is cast out") } else { format!("{an} walks free") }, text: format!("{yes} for, {no} against."), icon: Sym::new("feud") });
        }
    }

    // ---------- the famous thing ----------
    /// A made thing was used or shown in front of people.
    pub(crate) fn fame(&mut self, thing: Thing, name: &str, by: u8) {
        match &mut self.echo.famous {
            Some(f) if f.thing == thing => f.fame = f.fame.saturating_add(by).min(100),
            Some(f) if f.fame >= 40 || f.holder != PLAYER => {}
            _ => self.echo.famous = Some(Famous { thing, name: name.to_string(), fame: by, holder: PLAYER, wanter: NOBODY, asked: 0, refused: 0, lent_day: 0, stolen: false, misused: false, ask_day: 0 }),
        }
    }
    fn famous_hourly(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let Some(mut f) = self.echo.famous.clone() else { return; };
        let tick = w.tick(); let h = self.hour as u32; let now = self.now;
        let what = Term::of_thing(f.thing);
        let extra = [("item", f.name.clone())];
        if f.holder == PLAYER {
            // Somebody wants it: the greediest and most curious of those who have seen it.
            if f.fame >= 30 && (f.wanter >= PLAYER || self.people[f.wanter as usize].dead) {
                f.wanter = self.living().filter(|v| !self.people[*v as usize].is_child() && self.people[*v as usize].mem.iter().any(|m| m.who == Term::YOU && m.kind == MemKind::SawMiracle))
                    .max_by_key(|v| { let p = &self.people[*v as usize]; (p.traits[GREEDY] as u32 + p.traits[CURIOUS] as u32 / 2 + p.traits[BOLD] as u32 / 4, std::cmp::Reverse(*v)) }).unwrap_or(NOBODY);
            }
            if f.wanter < PLAYER && f.ask_day != self.day + 1 && (9..=19).contains(&h) {
                let wp = &self.people[f.wanter as usize];
                if wp.near_player && !wp.dead && wp.activity != Activity::Sleep {
                    // First they ask about it, then to borrow it, then they stop asking.
                    let why = if f.asked == 0 { "ask" } else if f.refused < 2 { "borrow" } else { "want" };
                    let s = Slots { thing: what, extra: &extra, ..Default::default() };
                    self.people[f.wanter as usize].bark_cd = 0;
                    if self.exclaim(f.wanter, "famous", why, &s, tick, ops) { f.asked = f.asked.saturating_add(1); f.ask_day = self.day + 1; if f.asked >= 2 { f.refused = f.refused.saturating_add(1); self.people[f.wanter as usize].convo.pending = Pending::Lend; } }
                }
            }
            // Asked three times and refused: one night it goes.
            if f.wanter < PLAYER && f.refused >= 3 && f.fame >= 50 && !(5..22).contains(&h) && !self.people[f.wanter as usize].dead && self.people[f.wanter as usize].traits[KIND] < 70 {
                ops.push(Op::TakeItem { from: EntityId::PLAYER, thing: f.thing, count: 1 });
                f.holder = f.wanter; f.stolen = true; f.lent_day = self.day;
                let c = Claim::new(self.vid_term(f.wanter), Pred::Stole).about(Term::YOU).with(what);
                if self.facts.len() < 96 { self.facts.push(Fact { claim: Self::canon(c), tick: now, by: f.wanter, ongoing: true }); }
            }
        } else if (f.holder as usize) < self.people.len() {
            // In other hands it gets used, and not well.
            let hv = f.holder;
            if !f.misused && self.day > f.lent_day && (10..=17).contains(&h) && !self.people[hv as usize].dead {
                f.misused = true;
                let victim = self.living().filter(|v| *v != hv && self.people[*v as usize].loaded).min_by_key(|v| (self.people[*v as usize].pos.dist2(self.people[hv as usize].pos), *v));
                let s = Slots { thing: what, extra: &extra, to: NOBODY, ..Default::default() };
                self.people[hv as usize].bark_cd = 0;
                self.exclaim(hv, "famous", "misuse", &s, tick, ops);
                if let Some(vic) = victim {
                    ops.push(Op::Hurt { who: self.people[vic as usize].id, amount: 2, kind: DamageKind::Blunt, by: self.people[hv as usize].id });
                    self.remember(vic, Memory { tick: now, kind: MemKind::Harmed, who: self.vid_term(hv), what: Term::NONE, weight: 70, valence: -40, src: NOBODY, ..Default::default() });
                    self.affect(vic, hv, -20, -15, 15);
                    // And they know whose it was.
                    if !f.stolen { self.affect(vic, PLAYER, -8, -6, 0); self.remember(vic, Memory { tick: now, kind: MemKind::Told, who: Term::YOU, what, weight: 40, valence: -15, src: hv, ..Default::default() }); }
                    self.people[vic as usize].bark_cd = 0;
                    self.exclaim(vic, "famous", if f.stolen { "hurt_stolen" } else { "hurt_lent" }, &Slots { who: self.vid_term(hv), thing: what, extra: &extra, to: NOBODY, ..Default::default() }, tick, ops);
                }
            }
            // A borrowed thing comes back after two days, unless the borrower has decided it was a gift.
            if !f.stolen && self.day >= f.lent_day + 2 && !self.people[hv as usize].dead {
                if self.people[hv as usize].traits[GREEDY] >= 70 && self.people[hv as usize].affinity(PLAYER) < 40 { f.stolen = true; let c = Claim::new(self.vid_term(hv), Pred::Stole).about(Term::YOU).with(what); if self.facts.len() < 96 { self.facts.push(Fact { claim: Self::canon(c), tick: now, by: hv, ongoing: true }); } }
                else if self.people[hv as usize].near_player { ops.push(Op::GiveItem { to: EntityId::PLAYER, thing: f.thing, count: 1 }); f.holder = PLAYER; f.wanter = NOBODY; f.refused = 0; f.asked = 0; f.misused = false; self.people[hv as usize].bark_cd = 0; self.exclaim(hv, "famous", "return", &Slots { thing: what, extra: &extra, ..Default::default() }, tick, ops); }
            }
        }
        self.echo.famous = Some(f);
    }
    /// The famous thing changed hands by the player's own choice.
    pub(crate) fn famous_given(&mut self, v: Vid, thing: Thing) -> bool {
        let Some(f) = &mut self.echo.famous else { return false; };
        if f.thing != thing || f.holder != PLAYER { return false; }
        f.holder = v; f.lent_day = self.day; f.stolen = false; f.misused = false; true
    }
    /// The player asks for it back from whoever has it. True when it is handed over.
    /// The player hands over the thing everybody talks about, on loan or for good.
    pub(crate) fn lent(&mut self, v: Vid, thing: Thing, tick: u64, ops: &mut Vec<Op>) {
        self.people[v as usize].convo.pending = Pending::None;
        self.affect(v, PLAYER, 12, 8, 0);
        let what = Term::of_thing(thing); let now = self.now;
        self.remember(v, Memory { tick: now, kind: MemKind::Helped, who: Term::YOU, what, weight: 80, valence: 30, src: NOBODY, ..Default::default() });
        self.speak(v, "famous", "lent", &Slots { thing: what, ..Default::default() }, tick, 2, true, ops);
    }
    /// Somebody they grieve for died by the player's hand, and they know it.
    pub(crate) fn blood(&self, v: Vid) -> Option<Vid> {
        let d = self.people[v as usize].grief.1;
        if d == NOBODY || d == v { return None; }
        let h = self.hole_of(d)?;
        (h.by == PLAYER && (h.seen || self.hold(v, self.vid_term(PLAYER), &[Pred::Killed], 60).is_some())).then_some(d)
    }
    pub(crate) fn famous_demanded(&mut self, v: Vid, thing: Thing, ops: &mut Vec<Op>) -> Option<bool> {
        let f = self.echo.famous.clone()?;
        if f.thing != thing || f.holder != v { return None; }
        let r = self.rel_of(v, PLAYER);
        let gives = !f.stolen || r.fear >= 50 || r.affinity >= 40 || self.people[v as usize].secret_state & S_PLAYER_KNOWS != 0 && self.people[v as usize].traits[BOLD] < 50;
        if gives { ops.push(Op::GiveItem { to: EntityId::PLAYER, thing, count: 1 }); if let Some(f) = &mut self.echo.famous { f.holder = PLAYER; f.wanter = NOBODY; f.asked = 0; f.refused = 0; f.stolen = false; } }
        Some(gives)
    }

    // ---------- queries for the echo engine (ws-law echo*.rs). Plain data, no side effects. ----------
    /// Everyone this person loves (affinity >= 40) or holds a grudge against, living or dead.
    pub fn bonds_of(&self, id: EntityId) -> Vec<Bond> {
        let Some(v) = self.vid(id) else { return vec![]; };
        self.people[v as usize].rel.iter().filter(|r| r.affinity >= 40 || r.flags & R_GRUDGE != 0).map(|r| Bond { from: id, to: if r.other == PLAYER { EntityId::PLAYER } else { self.people[r.other as usize].id }, affinity: r.affinity, tie: r.tie, grudge: r.flags & R_GRUDGE != 0 }).collect()
    }
    /// Everyone who loves this one (use EntityId::PLAYER for the player), strongest first.
    pub fn who_loves(&self, id: EntityId) -> Vec<Bond> {
        let target = if id == EntityId::PLAYER { PLAYER } else { match self.vid(id) { Some(v) => v, None => return vec![] } };
        let mut out: Vec<Bond> = self.living().filter_map(|v| self.people[v as usize].rel(target).filter(|r| r.affinity >= 40).map(|r| Bond { from: self.people[v as usize].id, to: id, affinity: r.affinity, tie: r.tie, grudge: false })).collect();
        out.sort_by(|a, b| b.affinity.cmp(&a.affinity).then(a.from.cmp(&b.from))); out
    }
    /// Everyone who holds a grudge against this one.
    pub fn who_resents(&self, id: EntityId) -> Vec<Bond> {
        let target = if id == EntityId::PLAYER { PLAYER } else { match self.vid(id) { Some(v) => v, None => return vec![] } };
        self.living().filter_map(|v| self.people[v as usize].rel(target).filter(|r| r.flags & R_GRUDGE != 0).map(|r| Bond { from: self.people[v as usize].id, to: id, affinity: r.affinity, tie: r.tie, grudge: true })).collect()
    }
    /// What people saw the player do, or were told of it: newest first. `kind` None = everything.
    pub fn sightings(&self, kind: Option<MemKind>) -> Vec<Sighting> {
        let mut out: Vec<Sighting> = self.living().flat_map(|v| { let p = &self.people[v as usize]; p.mem.iter().filter(move |m| m.who == Term::YOU && kind.is_none_or(|k| k == m.kind)).map(move |m| Sighting { who: p.id, tick: m.tick, kind: m.kind, about: m.what, first_hand: m.src == NOBODY, weight: m.weight }) }).collect();
        out.sort_by(|a, b| b.tick.cmp(&a.tick).then(a.who.cmp(&b.who))); out
    }
    /// Did anyone see who killed this villager?
    pub fn death_was_seen(&self, id: EntityId) -> Option<bool> { self.vid(id).and_then(|v| self.hole_of(v)).map(|h| h.seen) }
    /// Every secret: whose it is, and who is in on it.
    pub fn secrets(&self) -> Vec<SecretView> {
        (0..self.people.len() as Vid).filter_map(|v| { let p = &self.people[v as usize]; self.secret_of(p)?; if p.secret_text.is_empty() && crate::data::data().personas.get(p.persona as usize).is_none_or(|x| x.secret.is_none()) { return None; }
            let text = if p.secret_text.is_empty() { self.secret_of(p).map(|s| s.0.confess.clone()).unwrap_or_default() } else { p.secret_text.clone() };
            Some(SecretView { holder: p.id, text, known_by: (0..self.people.len() as Vid).filter(|o| p.secret_known & bit(*o) != 0 && *o != v).map(|o| self.people[o as usize].id).collect(), player_knows: p.secret_state & S_PLAYER_KNOWS != 0, public: p.secret_state & S_PUBLIC != 0 }) }).collect()
    }
    /// Jobs nobody is doing, and jobs taken up by a stand-in.
    pub fn roles(&self) -> Vec<RoleView> {
        self.echo.holes.iter().filter(|h| !matches!(h.job.as_str(), "child" | "villager") && (h.filled_by != NOBODY || !self.role_kept(h.job.as_str()))).map(|h| RoleView { job: h.job, last: self.people[h.who as usize].id, last_name: self.people[h.who as usize].name.clone(), since_day: h.day, filled_by: self.people.get(h.filled_by as usize).filter(|p| !p.dead).map(|p| p.id), unwilling: h.unwilling }).collect()
    }
    pub fn empty_roles(&self) -> Vec<RoleView> { self.roles().into_iter().filter(|r| r.filled_by.is_none()).collect() }
    pub fn graves(&self) -> Vec<GraveView> {
        self.echo.holes.iter().map(|h| GraveView { who: self.people[h.who as usize].id, name: self.people[h.who as usize].name.clone(), at: h.grave, visitors: (0..self.people.len() as Vid).filter(|o| h.visitors & bit(*o) != 0).map(|o| self.people[o as usize].id).collect(), flowers: h.flowers, killed_by_player: h.by == PLAYER, seen: h.seen,
            blamed: self.people.get(h.blamed as usize).map(|p| p.id), heir: self.people.get(h.heir as usize).map(|p| p.id), last_words: h.last_words.clone() }).collect()
    }
    /// How someone is grieving, and for whom.
    pub fn grief_of(&self, id: EntityId) -> Option<(GriefForm, EntityId)> { let v = self.vid(id)?; let g = self.people[v as usize].grief; if g.0 == GriefForm::None { None } else { Some((g.0, self.people.get(g.1 as usize)?.id)) } }
    /// Children and the newly grown: (who, age, [kills, kindnesses, makings, harms] they saw the player do, grown up yet).
    pub fn young(&self) -> Vec<(EntityId, u8, [u8; 4], bool)> { self.living().filter(|v| { let p = &self.people[*v as usize]; p.is_child() || p.growing || p.shaped != [0; 4] }).map(|v| { let p = &self.people[v as usize]; (p.id, p.age, p.shaped, !p.is_child()) }).collect() }
    /// Who owes whom: (debtor, creditor, amount in value units).
    pub fn debts(&self) -> Vec<(EntityId, EntityId, i16)> { self.living().flat_map(|v| { let p = &self.people[v as usize]; p.rel.iter().filter(|r| r.debt > 0 && r.other < PLAYER).map(move |r| (p.id, self.people[r.other as usize].id, r.debt)) }).collect() }
    pub fn trials(&self) -> Vec<(EntityId, EntityId, TrialState, bool)> { self.echo.trials.iter().map(|t| (self.people[t.accused as usize].id, self.people[t.victim as usize].id, t.state, t.culprit == PLAYER)).collect() }
    /// The thing everyone talks about: (what, fame 0..=100, who holds it, who wants it, stolen, misused).
    pub fn famous_thing(&self) -> Option<(Thing, u8, EntityId, Option<EntityId>, bool, bool)> { self.echo.famous.as_ref().map(|f| (f.thing, f.fame, if f.holder == PLAYER { EntityId::PLAYER } else { self.people.get(f.holder as usize).map(|p| p.id).unwrap_or(EntityId::NONE) }, self.people.get(f.wanter as usize).map(|p| p.id), f.stolen, f.misused)) }
    pub fn letters_waiting(&self) -> Vec<(EntityId, EntityId)> { self.echo.letters.iter().filter(|l| !l.delivered).filter_map(|l| Some((self.people.get(l.from as usize)?.id, self.people.get(l.holder as usize)?.id))).collect() }
}
