//! What the village does about what it believes, where you can see it: a shrine raised and offerings laid, torches
//! and wardens on the side the danger comes from, food left out for what they have made peace with, doors barred
//! after a fright, and a wide berth round anything cursed. All through `Op`s, all with caps.
use crate::{model::*, voice::*, MindState};
use serde::{Deserialize, Serialize};
use ws_types::*;

pub const TORCH_CAP: u8 = 24; pub const TORCHES_A_DAY: u8 = 4; pub const FLOWER_CAP: u16 = 36; pub const QUEUE_CAP: usize = 64;

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Works {
    /// Blocks waiting to be set down: (tick due, where, what, only into empty space).
    pub queue: Vec<(u32, BlockPos, Sym, bool)>,
    pub torches: u8, pub flowers: u16, pub shrines: u8,
    /// Door cells with a bar across them tonight.
    pub bars: ArrayVec<BlockPos, 16>,
    /// Day (+1) on which something frightened the village enough to bar the doors.
    pub alarm_day: u32,
    /// Places and things held cursed by the village.
    pub shun: ArrayVec<Term, 4>,
    /// Kinds the village wards against, kinds it has a truce with.
    pub ward: ArrayVec<Term, 2>, pub truce: ArrayVec<Term, 2>,
}

fn has(reg: &Registry, key: &str) -> Option<Sym> { let k = Sym::new(key); if reg.block_ix.contains_key(&k) { Some(k) } else { None } }
fn step_toward(from: BlockPos, to: BlockPos, d: f32) -> BlockPos {
    let (dx, dz) = ((to.x - from.x) as f32, (to.z - from.z) as f32); let l = (dx * dx + dz * dz).sqrt().max(1.0);
    BlockPos::new(from.x + (dx / l * d) as i32, 0, from.z + (dz / l * d) as i32)
}

impl MindState {
    fn queue_block(&mut self, due: u32, at: BlockPos, block: Sym, soft: bool) { if self.works.queue.len() < QUEUE_CAP { self.works.queue.push((due, at, block, soft)); } }
    /// The village is afraid enough of something to bar its doors tonight.
    pub(crate) fn alarm(&mut self) { self.works.alarm_day = self.day + 1; }
    /// Where the village gathers: the square, unless something cursed stands too near it.
    pub(crate) fn meeting_place(&self) -> BlockPos {
        for t in &self.works.shun { if let Some(p) = self.place_of(*t) && p.dist2(self.square) <= 14 * 14 { let away = step_toward(p, self.square, 18.0); return BlockPos::new(away.x, self.square.y, away.z); } }
        self.square
    }
    /// A shunned place within `r` blocks of here.
    pub(crate) fn shunned_near(&self, at: BlockPos, r: i32) -> Option<Term> {
        self.works.shun.iter().copied().find(|t| self.place_of(*t).is_some_and(|p| { let (x, z) = (p.x - at.x, p.z - at.z); x * x + z * z <= r * r }))
    }

    /// Where this believer stands at a shrine: a loose half ring on the village side, so nobody crowds the lamps.
    pub(crate) fn worship_spot(&self, v: Vid, shrine: BlockPos) -> BlockPos {
        let toward = step_toward(shrine, self.square, 1.0);
        let (dx, dz) = ((toward.x - shrine.x).signum(), (toward.z - shrine.z).signum());
        let (dx, dz) = if dx == 0 && dz == 0 { (0, 1) } else { (dx, dz) };
        let k = v as i32; let side = (k % 5) - 2; let back = 3 + (k / 5) % 3 * 2;
        // back along the way to the village, spread sideways
        BlockPos::new(shrine.x + dx * back - dz * side * 2, shrine.y, shrine.z + dz * back + dx * side * 2)
    }

    /// Take the bar off this person's door (they are going out).
    pub(crate) fn unbar(&mut self, v: Vid) {
        let Some((x, y, z)) = crate::data::data().personas.get(self.people[v as usize].persona as usize).and_then(|p| p.door) else { return; };
        let at = BlockPos::new(x, y, z);
        if let Some(i) = self.works.bars.iter().position(|b| *b == at) { self.works.bars.swap_remove(i); self.works.queue.retain(|q| q.1 != at); let now = self.now; self.queue_block(now, at, Sym::new("unbar"), false); }
    }

    /// Set down what is due. Called every tick; cheap when the queue is empty.
    pub(crate) fn works_step(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        if self.works.queue.is_empty() { return; }
        let now = self.now; let mut i = 0;
        while i < self.works.queue.len() {
            let (due, mut at, block, soft) = self.works.queue[i];
            if due > now { i += 1; continue; }
            self.works.queue.swap_remove(i);
            if at.y == 0 { let Some(y) = w.surface_y(at.x, at.z) else { continue; }; at.y = y; }
            if !w.loaded(at) { continue; }
            // Taking a bar down: only if it is still our fence post standing there.
            if matches!(block.as_str(), "unbar") { let fence = has(w.registry(), "fence").map(|k| w.registry().block_id(k)); if fence.is_some_and(|b| w.cell(at).block() == b) { ops.push(Op::SetBlock { at, to: Sym::new("air"), soft: false }); } continue; }
            ops.push(Op::SetBlock { at, to: block, soft });
            if block.as_str() != "air" { ops.push(Op::Fx { at, fx: Sym::new("dust"), color: 0, sound: Sym::new("place_wood") }); }
        }
    }

    /// A faith has begun: its first believers raise something to it. Returns the site.
    pub(crate) fn raise_shrine(&mut self, fi: usize, w: &dyn WorldRead, ops: &mut Vec<Op>) -> BlockPos {
        let reg = w.registry(); let now = self.now; let tick = w.tick();
        let Some(&cid) = self.factions[fi].tenets.first() else { return self.square; };
        let subj = self.claims[cid as usize].claim.subj;
        let lx = self.cache.lex.clone();
        let village_shrine = self.place_of(lx.by_key(Sym::new("shrine")));
        // Where: by the thing itself if it stands within reach of the village, at the old stones for things of the sky,
        // otherwise at the village shrine that has stood empty.
        let own = self.place_of(subj).filter(|p| !matches!(subj.kind, TermKind::Player | TermKind::Person | TermKind::Village) && p.dist2(self.square) <= 260 * 260 && p.dist2(self.square) > 6 * 6);
        let stones = if lx.has_tag(subj, Sym::new("sky"), reg) { self.place_of(lx.by_key(Sym::new("the_count"))).filter(|p| p.dist2(self.square) <= 260 * 260) } else { None };
        let (site, indoors) = match (own.or(stones), village_shrine) {
            // Well clear of the thing itself (the old stones stand in a tight ring), on the village side.
            (Some(p), _) => (step_toward(p, self.square, 11.0), false),
            (None, Some(s)) => (s, true),
            (None, None) => (step_toward(self.square, self.square.offset(10, 0, 3), 9.0), false),
        };
        self.factions[fi].shrine = site;
        if self.works.shrines >= 4 { return site; }
        self.works.shrines += 1;
        let flowers = ["daisy", "bluebell", "poppy"];
        let mut t = now + 300;
        if indoors {
            // The empty shrine gets lamps and flowers by its door.
            for (dx, dz, b) in [(1, 0, "lantern"), (-1, 0, "lantern"), (1, 5, "daisy"), (-1, 5, "bluebell"), (2, 5, "poppy"), (-2, 5, "daisy")] { if let Some(k) = has(reg, b) { self.queue_block(t, site.offset(dx, 0, dz), k, true); t += 90; } }
        } else {
            let heart = has(reg, "shrine").or_else(|| has(reg, "altar")).or_else(|| has(reg, "standing_stone"));
            if let Some(k) = heart { self.queue_block(t, site, k, true); t += 120; }
            for (dx, dz) in [(2, 0), (-2, 0)] { if let Some(k) = has(reg, "lantern").or_else(|| has(reg, "torch")) { self.queue_block(t, site.offset(dx, 0, dz), k, true); t += 90; } }
            for (i, (dx, dz)) in [(1, 1), (-1, 1), (1, -1), (-1, -1)].into_iter().enumerate() { if let Some(k) = has(reg, flowers[i % 3]) { self.queue_block(t, site.offset(dx, 0, dz), k, true); t += 60; } }
        }
        // The builder (or whoever believes hardest) goes and does it.
        let fid = fi as u8;
        let who = (0..self.people.len() as Vid).filter(|v| { let p = &self.people[*v as usize]; !p.dead && p.faith == fid }).max_by_key(|v| { let p = &self.people[*v as usize]; (p.job.as_str() == "builder", p.traits[DEVOUT], std::cmp::Reverse(*v)) })
            .or_else(|| (0..self.people.len() as Vid).find(|v| self.people[*v as usize].job.as_str() == "builder"));
        if let Some(v) = who {
            let p = &mut self.people[v as usize]; p.activity = Activity::Errand; p.act_until = now + (t - now) + 200; p.errand = (site.offset(0, 0, 2), GoalKind::Work);
            let s = Slots { subj, to: NOBODY, ..Default::default() };
            self.exclaim(v, "bark", "raise", &s, tick, ops);
        }
        let name = self.factions[fi].name.clone(); let subj_name = self.term_name(subj, false);
        let near = if indoors { "in the old shrine".to_string() } else { self.nearest_place_name(site).map(|n| format!("by {n}")).unwrap_or_else(|| "outside the village".into()) };
        ops.push(Op::Record(Box::new(HistoryEntry { tick, kind: EntryKind::Faith, title: format!("A shrine to {subj_name}"), text: format!("{name} set lamps and flowers {near}."), cause: Cause { kind: CauseKind::Belief, actor: self.village.clone(), line: format!("{} believers wanted somewhere to stand.", self.people.iter().filter(|p| p.faith == fid).count()), at: site, ..Default::default() }, weight: 45, ..Default::default() })));
        site
    }
    pub(crate) fn nearest_place_name(&self, at: BlockPos) -> Option<String> {
        let mut best: Option<(i64, String)> = None;
        for t in &crate::data::data().terms {
            if t.kind != TermKind::Place { continue; }
            let term = Term::new(TermKind::Place, t.key);
            if let Some(p) = self.place_of(term) { let (x, z) = ((p.x - at.x) as i64, (p.z - at.z) as i64); let d = x * x + z * z; if d <= 30 * 30 && best.as_ref().is_none_or(|b| d < b.0) { best = Some((d, self.term_name(term, false))); } }
        }
        best.map(|b| b.1)
    }

    /// Once an hour: work out what the village holds as custom and do the thing that belongs to the hour.
    pub(crate) fn works_hourly(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let reg = w.registry(); let now = self.now; let tick = w.tick(); let h = self.hour as u32; let ht = self.hticks;
        // What counts: a custom (half the village, strongly), including the old ways.
        let (mut shun, mut ward, mut truce) = (ArrayVec::<Term, 4>::new(), ArrayVec::<Term, 2>::new(), ArrayVec::<Term, 2>::new());
        for (c, s) in self.claims.iter().zip(&self.stats) {
            if c.claim.neg || s.stage < Stage::Custom { continue; }
            let subj = c.claim.subj;
            match c.claim.pred {
                Pred::IsCursed if !c.old && !matches!(subj.kind, TermKind::Player | TermKind::Person | TermKind::Village) && self.place_of(subj).is_some() => { let _ = shun.try_push(subj); }
                Pred::IsDangerous | Pred::IsEnemy if subj.kind == TermKind::Creature && !ward.contains(&subj) => { let _ = ward.try_push(subj); }
                Pred::IsFriend | Pred::IsSafe if subj.kind == TermKind::Creature && !truce.contains(&subj) => { let _ = truce.try_push(subj); }
                _ => {}
            }
        }
        // A truce ends the ward against the same kind.
        ward.retain(|k| !truce.contains(k));
        self.works.shun = shun; self.works.ward = ward; self.works.truce = truce;
        let square = self.square;
        let edge = |me: &MindState, kind: Term, d: f32| -> BlockPos { let haunt = me.place_of(kind).unwrap_or(square.offset(-60, 0, 20)); step_toward(square, haunt, d) };
        // Dusk: torches and wardens on the side the danger comes from; food left out for friends.
        if h == 18 {
            for i in 0..self.works.ward.len() {
                let kind = self.works.ward[i]; let post = edge(self, kind, 36.0);
                if let Some(torch) = has(reg, "torch") {
                    let side = step_toward(square, post, 1.0); let (px, pz) = ((side.z - square.z).signum(), -(side.x - square.x).signum());
                    for n in 0..TORCHES_A_DAY { if self.works.torches >= TORCH_CAP { break; } let k = self.works.torches as i32; let off = (k / 2 + 1) * 5 * if k % 2 == 0 { 1 } else { -1 }; self.queue_block(now + 100 + n as u32 * 120, BlockPos::new(post.x + px * off, 0, post.z + pz * off), torch, true); self.works.torches += 1; }
                }
                let mut wardens: ArrayVec<Vid, 2> = ArrayVec::new();
                let mut order: ArrayVec<(u32, Vid), 64> = (0..self.people.len() as Vid).filter(|v| { let p = &self.people[*v as usize]; p.loaded && !p.dead && !p.is_child() && (p.job.as_str() == "hunter" || p.traits[BOLD] >= 60) && p.sick_until <= now && !matches!(p.activity, Activity::Flee | Activity::Hide | Activity::Errand) }).map(|v| { let p = &self.people[v as usize]; (if p.job.as_str() == "hunter" { 200 } else { 0 } + p.traits[BOLD] as u32, v) }).collect();
                order.sort_unstable_by(|a, b| b.cmp(a));
                for &(_, v) in order.iter().take(if i == 0 { 2 } else { 1 }) { let _ = wardens.try_push(v); }
                for (n, &v) in wardens.iter().enumerate() {
                    let p = &mut self.people[v as usize]; p.activity = Activity::Errand; p.act_until = now + ht * 5 / 2; p.errand = (post.offset(n as i32 * 4 - 2, 0, 0), GoalKind::Guard);
                    if n == 0 { self.bark(v, "ward", &Slots { subj: kind, to: NOBODY, ..Default::default() }, tick, ops); }
                }
            }
            for i in 0..self.works.truce.len() {
                let kind = self.works.truce[i]; let spot = edge(self, kind, 30.0);
                let Some(v) = (0..self.people.len() as Vid).filter(|v| { let p = &self.people[*v as usize]; p.loaded && !p.dead && !matches!(p.activity, Activity::Errand | Activity::Flee | Activity::Hide) && self.hold(*v, kind, &[Pred::IsFriend, Pred::IsSafe], 60).is_some() }).max_by_key(|v| (self.people[*v as usize].traits[KIND], std::cmp::Reverse(*v))) else { continue; };
                if !self.ledger.take_food() { continue; }
                let p = &mut self.people[v as usize]; p.activity = Activity::Errand; p.act_until = now + 700; p.errand = (spot, GoalKind::Seek);
                self.bark(v, "feed", &Slots { subj: kind, to: NOBODY, ..Default::default() }, tick, ops);
            }
        }
        // Late afternoon: a few of the faithful carry something to their shrine.
        if h == 17 {
            for fi in 0..self.factions.len() {
                let f = &self.factions[fi]; if !f.alive || f.kind != FactionKind::Religion { continue; }
                let site = f.shrine; let Some(&cid) = f.tenets.first() else { continue; };
                let subj = self.claims[cid as usize].claim.subj;
                let mut givers: ArrayVec<Vid, 3> = ArrayVec::new();
                for v in 0..self.people.len() as Vid { let p = &self.people[v as usize]; if p.faith == fi as u8 && p.loaded && !p.dead && !matches!(p.activity, Activity::Errand | Activity::Flee | Activity::Hide) && !rng::hash2(self.seed ^ self.day as u64, v as u64 ^ 0x0ff).is_multiple_of(3) && givers.try_push(v).is_err() { break; } }
                let flowers = ["daisy", "poppy", "bluebell"];
                for (n, &v) in givers.iter().enumerate() {
                    let spot = self.worship_spot(v, site);
                    let p = &mut self.people[v as usize]; p.activity = Activity::Errand; p.act_until = now + 800; p.errand = (spot, GoalKind::Worship);
                    let _ = self.ledger.take_food();
                    if self.works.flowers < FLOWER_CAP && let Some(k) = has(reg, flowers[(self.works.flowers % 3) as usize]) {
                        // A widening ring of flowers, one per offering.
                        let i = self.works.flowers as i32; let (ring, a) = (2 + i / 8, i % 8);
                        let (dx, dz) = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)][a as usize];
                        self.queue_block(now + 500 + n as u32 * 60, site.offset(dx * ring, 0, dz * ring), k, true); self.works.flowers += 1;
                    }
                    if n == 0 { self.bark(v, "offering", &Slots { subj, to: NOBODY, ..Default::default() }, tick, ops); }
                }
            }
        }
        // Night: bar the doors after a fright. Before the baker gets up: take the bars down.
        let afraid_of_you = self.player.outcast || self.people.iter().filter(|p| !p.dead && p.rel(PLAYER).is_some_and(|r| r.fear >= 40 || r.flags & R_GRUDGE != 0)).count() * 2 >= self.people.len().max(1);
        // Each household bars up once its last member is in, so late vigils and wardens are not locked out.
        if matches!(h, 21..=23 | 0 | 1) && (self.works.alarm_day == self.day + 1 || self.works.alarm_day == self.day || afraid_of_you) && let Some(bar) = has(reg, "fence") {
            let d = crate::data::data(); let mut said = false;
            for v in 0..self.people.len() as Vid {
                let p = &self.people[v as usize]; if p.dead { continue; }
                let Some((x, y, z)) = d.personas.get(p.persona as usize).and_then(|x| x.door) else { continue; };
                let at = BlockPos::new(x, y, z);
                if d.personas.get(p.persona as usize).is_some_and(|x| x.pool) || self.works.bars.contains(&at) || self.works.bars.is_full() { continue; }
                // Only once everyone who lives behind that door is in for the night.
                let all_in = self.people.iter().all(|o| o.dead || d.personas.get(o.persona as usize).and_then(|x| x.door) != Some((x, y, z)) || (matches!(o.activity, Activity::Sleep | Activity::Hide) && o.pos.dist2(o.home) <= 5 * 5));
                if !all_in { continue; }
                self.works.bars.push(at); self.queue_block(now + 200 + v as u32 * 15, at, bar, true);
                if !said { said = self.bark(v, "bar", &Slots::default(), tick, ops); }
            }
        }
        if h == 3 && !self.works.bars.is_empty() {
            for at in std::mem::take(&mut self.works.bars) { self.queue_block(now + 1, at, Sym::new("unbar"), false); }
        }
    }
}
