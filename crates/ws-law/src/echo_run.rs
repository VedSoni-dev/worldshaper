//! Growth, blooming, the ways out, and the thread written back into the book.
use super::defs::*;
use super::{flat2, EchoState, Holder, Line, MindView, Ref, Run, Seed, SeedState, Trig, BEAT, BIG_GAP, ENTITY, FIRST, SMALL_GAP};
use ws_types::*;

/// The deed as the book will one day state it. Facts only: who, where, who saw.
pub(super) fn deed_line(d: Deed, secret: bool, _good: bool) -> &'static str {
    match (d, secret) {
        (Deed::KilledPerson, true) => "On {day} you killed {subject}, the {role}, at {place}. Nobody saw.",
        (Deed::KilledPerson, false) => "On {day} you killed {subject}, the {role}, at {place}. {witness} saw it.",
        (Deed::HurtPerson, true) => "On {day} you struck {subject} at {place}, with nobody by.", (Deed::HurtPerson, false) => "On {day} you struck {subject} at {place}, and {witness} saw.",
        (Deed::SavedPerson, _) => "On {day} you killed {pack} that had {subject} down at {place}.",
        (Deed::Robbed, true) => "On {day} you took from {subject} at {place}. Nobody saw.", (Deed::Robbed, false) => "On {day} you took from {subject} at {place}, and {witness} saw.",
        (Deed::Gifted, _) => "By {day} you had brought {subject} five gifts.",
        (Deed::Slandered, _) => "On {day} you said a hard thing about {subject}, where {witness} could hear.",
        (Deed::Taught, _) => "By {day} you had stopped five times to tell {subject} how things work.",
        (Deed::PromiseBroken, _) => "You gave {subject} your word, and by {day} had not kept it.", (Deed::PromiseKept, _) => "You gave {subject} your word, and on {day} you kept it.",
        (Deed::KilledParent, _) => "On {day} you killed one of the {pack} at {place} while another of its own stood by.",
        (Deed::Spared, _) => "On {day} you had {subject} beaten at {place}, and let it go.",
        (Deed::AbandonedPet, _) => "You tamed {subject}, fed it, and by {day} had not come back in three days.",
        (Deed::AbandonedMake, _) => "You made {subject} and by {day} had left it alone three days.",
        (Deed::MadePower, _) => "On {day} you made {item} out of {made}. Nothing like it had been in the valley.",
        (Deed::UsedPower, true) => "By {day} you had used {item} three times, unseen.", (Deed::UsedPower, false) => "By {day} you had used {item} three times, and {witness} had watched.",
        (Deed::CastAway, true) => "On {day} you left {item} at {place}, with nobody to see where.", (Deed::CastAway, false) => "On {day} you left {item} at {place}. {witness} saw where.",
        (Deed::GavePower, _) => "On {day} you put {item} into {holder}'s hands.",
        (Deed::Burned, true) => "On {day} you set fire among the houses at {place}. Nobody saw who.", (Deed::Burned, false) => "On {day} you set fire among the houses at {place}. {witness} saw who.",
        (Deed::Restored, _) => "By {day} you had put twenty pieces of {place} back with your own hands.",
        (Deed::BeliefBegan, _) => "By {day} half of {village} believed a thing you were the first to say.",
        (Deed::SlewGiant, _) => "On {day} you brought down {subject} at {place}.",
    }
}
/// Any of these phrases, ignoring case.
pub(super) fn says(words: &str, any: &[&str]) -> bool { any.iter().any(|n| words.as_bytes().windows(n.len()).any(|w| w.eq_ignore_ascii_case(n.as_bytes()))) }
const SORRY: &[&str] = &["sorry", "it was me", "my fault", "i did it", "forgive", "i confess", "i killed", "i took", "i lied", "i was wrong"];

fn tag(s: &str) -> Sym { Sym::new(s) }

impl EchoState {
    fn relevant(seed: &Seed, t: &Trig) -> bool {
        let carried = |id: EntityId, key: Sym| seed.carriers.iter().any(|c| (!id.is_none() && c.1.id == id) || (key.is_some() && c.1.key == key && matches!(c.0, Slot::Pack | Slot::Young | Slot::Beast | Slot::Item | Slot::Subject | Slot::Tale)));
        match t.when {
            When::Dawn | When::Dusk | When::Night | When::Rain | When::Storm | When::Sleep | When::Died | When::Law | When::Cast => true,
            When::Talk => carried(t.who, Sym::NONE) || seed.witnesses.contains(&t.who) || matches!(seed.deed, Deed::MadePower | Deed::UsedPower | Deed::CastAway | Deed::SlewGiant),
            When::Trade | When::Gift | When::Hurt | When::Kill | When::Death | When::Feed | When::Tame | When::Theft => carried(t.who, t.key),
            When::Birth | When::Use | When::Drop => carried(EntityId::NONE, t.key),
            When::Fire | When::Plant | When::Build => flat2(seed.at, t.at) <= 48 * 48,
            _ => false,
        }
    }
    fn sign_ok(&self, w: &dyn WorldRead, seed: &Seed, sign: &Sign) -> bool {
        let near = |s: Slot| self.draw(w, seed, s).is_some_and(|r| r.alive && !r.id.is_none() && flat2(r.at, self.player) <= 32 * 32);
        match sign { Sign::Say(s, _) | Sign::Mood(s, _) | Sign::Watch(s) | Sign::Avoid(s) => near(*s), Sign::Visit(s, to) => self.draw(w, seed, *s).is_some_and(|r| !r.id.is_none()) && self.draw(w, seed, *to).is_some(), Sign::Leave(s, b) => w.registry().block_ix.contains_key(b) && self.draw(w, seed, *s).is_some_and(|r| w.surface_y(r.at.x, r.at.z).is_some()), Sign::Fx(s, ..) => self.draw(w, seed, *s).is_some(), Sign::Give(i) => w.registry().item_ix.contains_key(i) || w.registry().block_ix.contains_key(i) }
    }
    /// A new carrier. A tale can always be told; anything else has to exist.
    fn take_on(&self, w: &dyn WorldRead, seed: &Seed, slot: Slot) -> Option<Ref> { if slot == Slot::Tale { Some(Ref { key: Sym::slug(&format!("echo tale {}", seed.id)), at: seed.at, alive: true, ..Default::default() }) } else { self.draw(w, seed, slot) } }
    fn fits(&self, w: &dyn WorldRead, seed: &Seed, st: &Step, tick: u64) -> bool {
        if !st.deeds.is_empty() && !st.deeds.contains(&seed.deed) { return false; }
        if st.secret.is_some_and(|s| s != seed.secret) || st.good.is_some_and(|g| g != seed.good) || seed.ripe < st.min_ripe || (st.max_ripe > 0 && seed.ripe > st.max_ripe) { return false; }
        if seed.done.iter().find(|d| d.0 == st.id).is_some_and(|d| d.1 >= st.times.max(1)) || seed.done.is_full() { return false; }
        if st.has.iter().any(|s| !self.draw(w, seed, *s).is_some_and(|r| r.alive)) || st.lacks.iter().any(|s| seed.carriers.iter().any(|c| c.0 == *s && c.1.alive)) { return false; }
        if let Some(a) = st.adds && (seed.carriers.is_full() || seed.carriers.iter().any(|c| c.0 == a) || self.take_on(w, seed, a).is_none()) { return false; }
        if let Some(s) = &st.sign && (seed.signs >= 5 || (seed.last_sign != 0 && tick.saturating_sub(seed.last_sign) < 1200) || !self.sign_ok(w, seed, s) || (matches!(s, Sign::Say(..)) && self.choose(seed, st, true).is_none())) { return false; }
        st.chance == 0 || Rng::new(w.seed(), tick / BEAT, ENTITY, rng::hash2(seed.id as u64, st.id.stable_hash())).below(100) < st.chance as u32
    }
    fn show(&self, w: &dyn WorldRead, seed: &Seed, sign: &Sign, line: &str, ops: &mut Vec<Op>) {
        let r = |s: Slot| self.draw(w, seed, s).unwrap_or_default();
        match sign {
            Sign::Say(s, _) => { ops.push(Op::Speech { who: r(*s).id, text: self.fill(w, seed, line), mood: Mood::Content, reply: false }); }
            Sign::Mood(s, m) => ops.push(Op::SetMood { who: r(*s).id, mood: *m, strength: 60 }),
            Sign::Watch(s) => ops.push(Op::Goal { who: r(*s).id, goal: GoalKind::Follow, target: EntityId::PLAYER, at: self.player, ticks: 400, speed_pct: 70 }),
            Sign::Avoid(s) => ops.push(Op::Goal { who: r(*s).id, goal: GoalKind::Flee, target: EntityId::PLAYER, at: self.player, ticks: 300, speed_pct: 100 }),
            Sign::Visit(s, to) => ops.push(Op::Goal { who: r(*s).id, goal: GoalKind::Seek, target: EntityId::NONE, at: r(*to).at, ticks: 1200, speed_pct: 80 }),
            Sign::Leave(s, b) => { let at = r(*s).at; if let Some(y) = w.surface_y(at.x, at.z) { ops.push(Op::SetBlock { at: BlockPos::new(at.x, y, at.z), to: *b, soft: true }); } }
            Sign::Fx(s, fx, sound) => ops.push(Op::Fx { at: r(*s).at.up(), fx: *fx, color: 0xD9C7A0, sound: *sound }),
            Sign::Give(i) => { let t = if w.registry().block_ix.contains_key(i) { Thing::block(*i) } else { Thing::item(*i) }; ops.push(Op::GiveItem { to: EntityId::PLAYER, thing: t, count: 1 }); }
        }
    }

    // ---------- beat: seeds grow on what the world did ----------
    pub(super) fn grow(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let lib = library(); let tick = w.tick(); let day = w.settings().ticks_per_day().max(1);
        let trigs = std::mem::take(&mut self.trigs);
        for i in 0..self.seeds.len() {
            if self.seeds[i].state != SeedState::Growing { continue; }
            let mut seed = std::mem::take(&mut self.seeds[i]);
            let mut local: ArrayVec<Trig, 40> = trigs.iter().filter(|t| Self::relevant(&seed, t)).copied().collect();
            let age = tick.saturating_sub(seed.tick) / day;
            for (bit, days, when) in [(1u8, 1u64, When::Day1), (2, 3, When::Day3), (4, 7, When::Day7)] { if age >= days && seed.aged & bit == 0 { seed.aged |= bit; local.push(Trig { when, ..Default::default() }); } }
            if let Some(c) = seed.carriers.iter().find(|c| c.1.alive && !c.1.id.is_none() && flat2(c.1.at, self.player) <= 12 * 12) && tick.saturating_sub(seed.last_meet) >= 2400 { seed.last_meet = tick; local.push(Trig { when: When::Meet, who: c.1.id, key: c.1.key, at: c.1.at }); }
            let far = flat2(seed.at, self.player) > 200 * 200;
            if far { if seed.away_since == 0 { seed.away_since = tick; } else if !seed.was_away && tick - seed.away_since >= day / 2 { seed.was_away = true; local.push(Trig { when: When::Away, ..Default::default() }); } }
            else if flat2(seed.at, self.player) <= 64 * 64 { if seed.was_away { local.push(Trig { when: When::Return, ..Default::default() }); } seed.was_away = false; seed.away_since = 0; }
            let mut applied = 0;
            for t in &local {
                if applied >= 2 { break; }
                let Some(st) = lib.steps.iter().find(|st| st.when == t.when && self.fits(w, &seed, st, tick)) else { continue };
                if let Some(a) = st.adds && let Some(r) = self.take_on(w, &seed, a) { seed.carriers.push((a, r)); }
                seed.ripe = (seed.ripe as i32 + st.ripen as i32).clamp(0, 100) as u8;
                if let Some(s) = &st.sign { let line = if matches!(s, Sign::Say(..)) { self.choose(&seed, st, true) } else { None }; if let Some(l) = line { self.tell(l); } self.show(w, &seed, s, line.unwrap_or(""), ops); seed.signs += 1; seed.last_sign = tick; }
                if let Some(t) = self.choose(&seed, st, false) { let note = self.fill(w, &seed, t); self.tell(t); seed.thread.push(Line { tick, text: note }); }
                match seed.done.iter_mut().find(|d| d.0 == st.id) { Some(d) => d.1 += 1, None => seed.done.push((st.id, 1)) }
                applied += 1;
            }
            // No carrier left alive and nothing to move into: the seed dies. The player prevented it, knowingly or not.
            if !seed.carriers.iter().any(|c| c.1.alive) { seed.state = SeedState::Dead; seed.thread.push(Line { tick, text: "Nothing was left to carry it. It ended here.".into() }); }
            self.seeds[i] = seed;
        }
    }

    // ---------- beat: bloom, or wait for the answer ----------
    fn hour_ok(&self, h: Hour) -> bool { match h { Hour::Any => true, Hour::Day => self.phase == 0, Hour::Dusk => self.phase == 1, Hour::Night => self.phase == 2 } }
    fn place_ok(&self, w: &dyn WorldRead, seed: &Seed, b: &Bloom) -> bool {
        let folk = |r: i64| self.people.iter().filter(|p| p.alive && flat2(p.at, self.player) <= r * r).count();
        match b.place {
            Place::Anywhere => true, Place::Home => if w.bases().is_empty() { folk(32) >= 2 } else { w.bases().iter().any(|x| flat2(x.0, self.player) <= 32 * 32) },
            Place::Near => self.draw(w, seed, b.near).is_some_and(|r| r.alive && flat2(r.at, self.player) <= 24 * 24), Place::Village => folk(32) >= 2, Place::Wild => folk(64) == 0, Place::AtPlace => flat2(seed.at, self.player) <= 32 * 32,
        }
    }
    /// The animals of this seed are the kind that hunts.
    fn fierce(&self, w: &dyn WorldRead, seed: &Seed) -> bool { [Slot::Beast, Slot::Young, Slot::Pack].iter().find_map(|s| self.draw(w, seed, *s)).and_then(|r| w.registry().species(r.key)).is_some_and(|d| d.tags.iter().any(|t| t.as_str() == "predator") || d.props.get(Prop::Aggressive) >= 40) }
    fn shape_fits(&self, w: &dyn WorldRead, seed: &Seed, b: &Bloom) -> bool {
        (b.deeds.is_empty() || b.deeds.contains(&seed.deed)) && seed.ripe >= b.ripe() && seed.signs >= b.signs() && !b.secret.is_some_and(|s| s != seed.secret) && !b.good.is_some_and(|g| g != seed.good)
            && (!b.fierce || self.fierce(w, seed)) && (b.role.is_none() || self.job_of(seed.subject.key) == b.role)
            && b.has.iter().all(|s| self.draw(w, seed, *s).is_some_and(|r| r.alive)) && !b.lacks.iter().any(|s| seed.carriers.iter().any(|c| c.0 == *s && c.1.alive))
            && self.hour_ok(b.hour) && (b.hour != Hour::Any || self.phase != 2 || matches!(b.place, Place::Anywhere | Place::Wild | Place::AtPlace)) && self.place_ok(w, seed, b)
    }
    /// A made thing feels each force in turn: what it has not felt yet pulls hardest, more the better known it is.
    fn pull(&self, seed: &Seed, b: &Bloom) -> u32 {
        if b.force == Force::None { return 0; } let Some(it) = seed.carriers.iter().find(|c| c.0 == Slot::Item).and_then(|c| self.items.iter().find(|i| i.thing.key == c.1.key)) else { return 0 };
        if it.felt & (1 << b.force as u8) != 0 { 0 } else { 60 + it.notoriety as u32 }
    }
    pub(super) fn bloom_beat(&mut self, w: &dyn WorldRead, mind: &MindView, ops: &mut Vec<Op>) {
        let lib = library(); let tick = w.tick();
        // Those who were sent for and have arrived now say what they came to say.
        for (id, d, until) in std::mem::take(&mut self.late) {
            let Some(i) = self.seeds.iter().position(|s| s.id == id) else { continue };
            if self.seeds[i].carriers.iter().any(|c| c.0 == Slot::Stranger && !c.1.id.is_none()) { let mut seed = std::mem::take(&mut self.seeds[i]); self.act(w, mind, &mut seed, &d, ops); self.seeds[i] = seed; } else if tick < until { self.late.push((id, d, until)); }
        }
        if self.run.is_some() { self.wait(w, mind, ops); return; }
        if tick < FIRST { return; }
        let big_ok = self.last_big == 0 || tick.saturating_sub(self.last_big) >= BIG_GAP; let small_ok = self.last_small == 0 || tick.saturating_sub(self.last_small) >= SMALL_GAP;
        // a death does not wait its turn behind lighter things: it has the next large place, sooner
        let heavy = |s: &Seed| s.weight >= 90 && matches!(s.deed, Deed::KilledPerson | Deed::Burned); let due = self.last_big == 0 || tick.saturating_sub(self.last_big) >= BIG_GAP / 2;
        if !due && !small_ok { return; } let reserved = self.seeds.iter().any(|s| s.state == SeedState::Growing && heavy(s) && tick.saturating_sub(s.tick) < BIG_GAP);
        let day = w.settings().ticks_per_day().max(1);
        // Good deeds bloom as often as bad ones: whichever side is behind goes first.
        let lean = |good: bool| if (good && self.good_n < self.bad_n) || (!good && self.bad_n < self.good_n) { 40 } else { 0 };
        let mut best: Option<(u32, usize, usize)> = None;
        for (si, seed) in self.seeds.iter().enumerate().filter(|(_, s)| s.state == SeedState::Growing) {
            for (bi, b) in lib.blooms.iter().enumerate() {
                // a deed needs time to become something: two days for a large one, one for a small
                let age = tick.saturating_sub(seed.tick); if age < if b.big { 2 * day } else if heavy(seed) { 4 * day } else { day } { continue; } // the heaviest wait for something of their own size
                if (b.big && !(big_ok && !reserved || due && heavy(seed))) || (!b.big && !small_ok) || self.used.contains(&b.id) || !self.shape_fits(w, seed, b) { continue; }
                let score = seed.ripe as u32 + seed.weight as u32 / 2 + b.weight as u32 + lean(seed.good) + (rng::hash2(rng::hash2(w.seed(), seed.id as u64), b.id.stable_hash()) % 16) as u32 + if b.big { 10 } else { 0 } + self.pull(seed, b) + if b.has.contains(&Slot::Blamed) { 40 } else { 0 };
                if best.is_none_or(|x| score > x.0) { best = Some((score, si, bi)); }
            }
        }
        let Some((_, si, bi)) = best else { return };
        let b = &lib.blooms[bi]; let mut seed = std::mem::take(&mut self.seeds[si]);
        seed.state = SeedState::Blooming; seed.bloom = b.id;
        let mut run = Run { seed: seed.id, bloom: b.id, start: tick, at: self.player, ..Default::default() };
        if let Some(it) = self.items.iter().find(|i| seed.carriers.iter().any(|c| c.0 == Slot::Item && c.1.key == i.thing.key)) && it.holder != Holder::Player { run.bits |= 128; }
        if b.force != Force::None && let Some(k) = seed.carriers.iter().find(|c| c.0 == Slot::Item).map(|c| c.1.key) && let Some(it) = self.items.iter_mut().find(|i| i.thing.key == k) { it.felt |= 1 << b.force as u8; }
        for d in &b.open { self.act(w, mind, &mut seed, d, ops); }
        let title = self.fill(w, &seed, &b.title); let text = self.fill(w, &seed, &b.text[(rng::hash2(w.seed(), seed.id as u64) % b.text.len() as u64) as usize]);
        ops.push(Op::Toast { title: title.clone(), text: crate::story::opening(&text, 238), icon: sym!("page") });
        ops.push(Op::Emit(Box::new(Event { tick, pos: self.player, actor: EntityId::NONE, kind: EventKind::SignalFired { signal: sym!("echo_bloom") } })));
        seed.thread.push(Line { tick, text: if title.ends_with(['?', '!', '.']) { format!("{title} {text}") } else { format!("{title}. {text}") } });
        if b.big { self.last_big = tick; } else { self.last_small = tick; }
        if seed.good { self.good_n += 1; } else { self.bad_n += 1; }
        if self.used.len() >= 48 { self.used.remove(0); } self.used.push(b.id); self.run = Some(run); self.seeds[si] = seed;
    }
    /// How far one event carries each way out of the bloom the player is in.
    pub(super) fn answer(&mut self, w: &dyn WorldRead, _mind: &MindView, ev: &Event) {
        use EventKind::*;
        let Some(run) = &self.run else { return }; if run.n[5] != 0 || ev.actor != EntityId::PLAYER { return; }
        let lib = library(); let Some(b) = lib.blooms.iter().find(|b| b.id == run.bloom) else { return }; let Some(seed) = self.seeds.iter().find(|s| s.id == run.seed) else { return };
        let reg = w.registry(); let mut add = [0u32; 5];
        for (i, o) in b.outs.iter().take(5).enumerate() {
            let Some(by) = &o.by else { continue };
            let is = |s: Slot, id: EntityId, key: Sym| self.draw(w, seed, s).is_some_and(|r| (!r.id.is_none() && r.id == id) || (r.id.is_none() && key.is_some() && r.key == key) || (key.is_some() && r.key == key && matches!(s, Slot::Pack | Slot::Young | Slot::Beast)));
            let tagged = |k: Sym, t: Sym| k == t || reg.block_by_key(k).is_some_and(|d| d.tags.contains(&t));
            add[i] = match (by, &ev.kind) {
                (By::Say(s), Said { to, .. }) => is(*s, *to, Sym::NONE) as u32, (By::Sorry(s), Said { to, words }) => (is(*s, *to, Sym::NONE) && says(words, SORRY)) as u32,
                (By::Gift(s, _), Gave { to, count, .. }) => if is(*s, *to, Sym::NONE) { *count as u32 } else { 0 },
                (By::GiftTag(s, t, _), Gave { to, thing, count }) => if is(*s, *to, Sym::NONE) && (thing.key == *t || reg.tags(*thing).contains(t)) { *count as u32 } else { 0 },
                (By::Hurt(s), Hurt { who, species, .. }) | (By::Kill(s), Killed { who, species }) | (By::Feed(s), Fed { who, species, .. }) => is(*s, *who, *species) as u32,
                (By::Trade(s), Traded { with, .. }) => is(*s, *with, Sym::NONE) as u32,
                (By::Build(t, _), BlockPlaced { block }) => (flat2(ev.pos, seed.at) <= 64 * 64 || flat2(ev.pos, run.at) <= 64 * 64) as u32 * (t.is_none() || tagged(*block, *t)) as u32,
                (By::Plant(_), Planted { .. }) => 1, (By::Plant(_), BlockPlaced { block }) => tagged(*block, tag("sapling")) as u32, (By::Dig(_), BlockBroken { .. }) => (flat2(ev.pos, seed.at) <= 64 * 64) as u32,
                (By::Claim(s), ClaimMade { topic, .. }) => self.draw(w, seed, *s).is_some_and(|r| r.key.is_some() && topic.as_str().ends_with(r.key.as_str())) as u32,
                _ => 0,
            };
        }
        let run = self.run.as_mut().unwrap();
        for (i, o) in b.outs.iter().take(5).enumerate() { run.n[i] += add[i]; let need = match &o.by { Some(By::Gift(_, n) | By::GiftTag(_, _, n) | By::Build(_, n) | By::Plant(n) | By::Dig(n)) => *n as u32, _ => 1 }; if add[i] > 0 && run.n[i] >= need.max(1) && run.n[5] == 0 { run.n[5] = i as u32 + 1; } }
    }
    /// Ways out that are about where the player stands and what they hold; then the answer, or silence.
    fn wait(&mut self, w: &dyn WorldRead, mind: &MindView, ops: &mut Vec<Op>) {
        let lib = library(); let tick = w.tick();
        let Some(mut run) = self.run.take() else { return };
        let (Some(b), Some(si)) = (lib.blooms.iter().find(|b| b.id == run.bloom), self.seeds.iter().position(|s| s.id == run.seed)) else { return };
        let mut seed = std::mem::take(&mut self.seeds[si]);
        let item = seed.carriers.iter().find(|c| c.0 == Slot::Item).and_then(|c| self.items.iter().find(|i| i.thing.key == c.1.key)).map(|i| (i.thing, i.last_use));
        if run.n[5] == 0 { for (i, o) in b.outs.iter().take(5).enumerate() {
            let won = match &o.by {
                Some(By::Leave(t)) => { if flat2(run.at, self.player) > 96 * 96 { run.n[i] += BEAT as u32; } run.n[i] >= *t }
                Some(By::Stay(s, t)) => { if self.draw(w, &seed, *s).is_some_and(|r| flat2(r.at, self.player) <= 16 * 16) { run.n[i] += BEAT as u32; } run.n[i] >= *t }
                Some(By::Take) => item.is_some_and(|(t, _)| run.bits & 128 != 0 && (mind.pack)(t) > 0), Some(By::Drop) => item.is_some_and(|(t, _)| run.bits & 128 == 0 && (mind.pack)(t) == 0 && tick > run.start + 200),
                Some(By::Use) => item.is_some_and(|(_, used)| used > run.start), _ => false,
            };
            if won { run.n[5] = i as u32 + 1; break; }
        } }
        let after = if b.after > 0 { b.after as u64 } else { 3600 };
        let out = if run.n[5] != 0 { Some(&b.outs[run.n[5] as usize - 1]) } else if tick.saturating_sub(run.start) >= after { Some(&b.silence) } else { None };
        let Some(out) = out else { self.seeds[si] = seed; self.run = Some(run); return };
        let text = self.fill(w, &seed, &out.text);
        for d in &out.then { self.act(w, mind, &mut seed, d, ops); }
        seed.thread.push(Line { tick, text: text.clone() }); seed.out = if out.id.is_some() { out.id } else { sym!("silence") }; seed.state = SeedState::Done;
        ops.push(Op::Toast { title: self.fill(w, &seed, &b.title), text: crate::story::opening(&text, 238), icon: sym!("page") });
        ops.push(Op::Emit(Box::new(Event { tick, pos: self.player, actor: EntityId::PLAYER, kind: EventKind::SignalFired { signal: sym!("echo_out") } })));
        self.write(w, &mut seed, b, ops);
        // people saw how that went
        if matches!(out.kind, OutKind::Kind | OutKind::Fair | OutKind::Hard) && out.id.is_some() { let pool = format!("{}.{}", seed.deed.name().to_ascii_lowercase(), if out.kind == OutKind::Hard { "hard" } else { "kind" }); self.gossip(w, &pool, &seed); }
        self.seeds[si] = seed;
    }
    /// Only now does the book speak: the thread, page by page, from the day it began.
    fn write(&self, w: &dyn WorldRead, seed: &mut Seed, b: &Bloom, ops: &mut Vec<Op>) {
        let day = w.settings().ticks_per_day().max(1); let n = seed.thread.len(); let title = self.fill(w, seed, &b.title);
        let kind = match seed.deed { Deed::Slandered | Deed::Taught | Deed::PromiseBroken | Deed::PromiseKept | Deed::BeliefBegan => CauseKind::Words, Deed::MadePower | Deed::UsedPower | Deed::CastAway | Deed::GavePower | Deed::AbandonedMake => CauseKind::Creation, Deed::AbandonedPet => CauseKind::Neglect, _ => CauseKind::Deed };
        let cause = Cause { kind, actor: "you".into(), actor_id: EntityId::PLAYER, line: seed.line.clone(), at: seed.at, counts: vec![("days from the deed to this".into(), (w.tick().saturating_sub(seed.tick) / day).max(1) as u32)], ..Default::default() };
        for (i, l) in seed.thread.iter().enumerate() {
            let (k, t, weight) = if i == 0 { (EntryKind::Deed, format!("Where '{title}' began"), 40) } else if i + 2 == n { (if seed.good { EntryKind::Miracle } else if b.harm { EntryKind::Disaster } else { EntryKind::Deed }, title.clone(), if b.big { 80 } else { 50 }) } else if i + 1 == n { (EntryKind::Deed, format!("How '{title}' ended"), 45) } else { (EntryKind::Omen, "A sign, in hindsight".to_string(), 15) };
            ops.push(Op::Record(Box::new(HistoryEntry { tick: l.tick.max(1), kind: k, title: t, text: l.text.clone(), cause: cause.clone(), weight, ..Default::default() })));
        }
        seed.written = true;
    }

    /// A spot some metres from the player, on the ground, outside any base.
    fn spot(&self, w: &dyn WorldRead, dist: i32, salt: u64) -> BlockPos {
        const DIRS: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
        for k in 0..8 { let (dx, dz) = DIRS[((salt + k) % 8) as usize]; let (x, z) = (self.player.x + dx * dist, self.player.z + dz * dist); if let Some(y) = w.surface_y(x, z) { let p = BlockPos::new(x, y, z); if !w.bases().iter().any(|b| flat2(b.0, p) <= (b.1 as i64).max(16).pow(2)) { return p; } } }
        self.player
    }
    /// One thing the world does. A slot the graph cannot fill makes it nothing.
    fn act(&mut self, w: &dyn WorldRead, mind: &MindView, seed: &mut Seed, d: &Do, ops: &mut Vec<Op>) {
        let reg = w.registry(); let tick = w.tick(); let lib = library();
        let r = |me: &Self, seed: &Seed, s: Slot| me.draw(w, seed, s).filter(|r| r.alive);
        if matches!(d, Do::Come(Slot::Stranger) | Do::Say(Slot::Stranger, _) | Do::Mood(Slot::Stranger, ..)) && seed.carriers.iter().any(|c| c.0 == Slot::Stranger && c.1.id.is_none()) { if self.late.len() < 16 { self.late.push((seed.id, d.clone(), tick + 1200)); } return; }
        match d {
            Do::Come(s) => if let Some(x) = r(self, seed, *s).filter(|x| !x.id.is_none()) { ops.push(Op::Goal { who: x.id, goal: GoalKind::Follow, target: EntityId::PLAYER, at: self.player, ticks: 1200, speed_pct: 110 }); if !seed.carriers.iter().any(|c| c.0 == *s) && !seed.carriers.is_full() { seed.carriers.push((*s, x)); } },
            Do::Say(s, t) => if let Some(x) = r(self, seed, *s).filter(|x| !x.id.is_none()) { if !seed.carriers.iter().any(|c| c.0 == *s) && !seed.carriers.is_full() { seed.carriers.push((*s, x)); } ops.push(Op::Speech { who: x.id, text: self.fill(w, seed, t), mood: Mood::Content, reply: true }); },
            Do::Mood(s, m, n) => if let Some(x) = r(self, seed, *s).filter(|x| !x.id.is_none()) { ops.push(Op::SetMood { who: x.id, mood: *m, strength: *n }); },
            Do::Spawn(s, n) => if let Some(x) = self.draw(w, seed, *s).filter(|x| reg.species_ix.contains_key(&x.key) && super::graph::villager(x.key).is_none()) { let at = self.spot(w, 26, seed.id as u64); ops.push(Op::Spawn { species: x.key, at, count: (*n).min(limits::SPAWN_COUNT), r: 4 }); },
            Do::SpawnKind(t, n) => { let c = reg.species.iter().filter(|d| d.origin == Origin::Core && d.tags.contains(t)).count(); if c > 0 && let Some(d) = reg.species.iter().filter(|d| d.origin == Origin::Core && d.tags.contains(t)).nth((rng::hash2(w.seed(), seed.id as u64) % c as u64) as usize) { ops.push(Op::Spawn { species: d.key, at: self.spot(w, 30, seed.id as u64 + 3), count: (*n).min(limits::SPAWN_COUNT), r: 4 }); } }
            Do::Arrive(role) => {
                let near = self.people.iter().filter(|p| p.alive).min_by_key(|p| (flat2(p.at, self.player), p.id)).map(|p| p.at).unwrap_or(self.player);
                let at = BlockPos::new(near.x + 3, w.surface_y(near.x + 3, near.z + 2).unwrap_or(near.y), near.z + 2);
                let name = crate::director::grammar::person_name(crate::director::defs::library(), w.seed(), rng::hash2(seed.id as u64, 0xEC0));
                let key = Sym::slug(&format!("echo {} {}", seed.id, tick % 100_000)); let mut g = Rng::new(w.seed(), tick, ENTITY, seed.id as u64);
                let v = AuthoredVillager { key, name: name.clone(), age: 16 + g.below(30) as u8, job: sym!("villager"), traits: [40 + g.below(40) as u8, 40 + g.below(40) as u8, 50, 40, 30, 50], home: (at.x, at.y, at.z), work: (at.x, at.y, at.z), bio: self.fill(w, seed, role), ..Default::default() };
                ops.push(Op::SpawnVillager(Box::new(v)));
                if self.people.len() < 96 { self.people.push(super::Person { key, name, at, alive: true, ..Default::default() }); }
                if !seed.carriers.is_full() { seed.carriers.push((Slot::Stranger, Ref { key, at, alive: true, ..Default::default() })); }
            }
            Do::Give(i, n) => { let t = if reg.block_ix.contains_key(i) { Thing::block(*i) } else { Thing::item(*i) }; if reg.exists(t) { ops.push(Op::GiveItem { to: EntityId::PLAYER, thing: t, count: *n as u16 }); } }
            Do::Take(_) | Do::GiveBack => {
                let Some(key) = seed.carriers.iter().find(|c| c.0 == Slot::Item).map(|c| c.1.key) else { return }; let Some(i) = self.items.iter().position(|i| i.thing.key == key) else { return };
                let thing = self.items[i].thing;
                if matches!(d, Do::GiveBack) { ops.push(Op::GiveItem { to: EntityId::PLAYER, thing, count: 1 }); self.items[i].holder = Holder::Player; }
                else if (mind.pack)(thing) > 0 { ops.push(Op::TakeItem { from: EntityId::PLAYER, thing, count: 1 }); let h = self.draw(w, seed, Slot::Holder); self.items[i].holder = h.map(|h| Holder::Villager(h.id)).unwrap_or(Holder::Gone); if let Some(h) = h && !seed.carriers.iter().any(|c| c.0 == Slot::Holder) && !seed.carriers.is_full() { seed.carriers.push((Slot::Holder, h)); } }
            }
            Do::Block(s, b) => if reg.block_ix.contains_key(b) && let Some(x) = self.draw(w, seed, *s) && let Some(y) = w.surface_y(x.at.x, x.at.z) { ops.push(Op::SetBlock { at: BlockPos::new(x.at.x, y, x.at.z), to: *b, soft: true }); },
            Do::Law(k, ticks) => self.law(w, seed, *k, *ticks, ops),
            Do::Grudge(s) => if let Some(x) = r(self, seed, *s).filter(|x| !x.id.is_none()) { ops.push(Op::SetMood { who: x.id, mood: Mood::Anger, strength: 60 }); ops.push(Op::Emit(Box::new(Event { tick, pos: x.at, actor: x.id, kind: EventKind::SignalFired { signal: sym!("echo_grudge") } }))); },
            Do::Nemesis(s) => if let Some(x) = r(self, seed, *s).filter(|x| !x.id.is_none()) { ops.push(Op::Emit(Box::new(Event { tick, pos: x.at, actor: x.id, kind: EventKind::SignalFired { signal: sym!("echo_nemesis") } }))); },
            Do::Adapt(s) => {
                // Those that lived through it breed young that it bites less: the parent's own properties, hardened.
                let Some(x) = self.draw(w, seed, *s) else { return }; let Some(parent) = reg.species(x.key) else { return };
                let recipe = crate::director::defs::SpeciesRecipe { channel: crate::director::defs::Channel::Hunt, deltas: vec![(Prop::Armor, 30), (Prop::Speed, 10)], ..Default::default() };
                let mut n = crate::director::compose::species(crate::director::defs::library(), reg, &recipe, parent, None, recipe.channel, 50, w.seed(), 0xEC00 + seed.id);
                n.def.props.set(Prop::Breeds, parent.props.get(Prop::Breeds).max(10)); n.def.habitat.weight = parent.habitat.weight / 2; n.def.lore = self.fill(w, seed, "Born to the ones that lived through {item}. It bites them less.");
                let key = n.def.key; let mut c = Creation::Species(n.def); if validate::creation(&mut c, reg).is_err() { return; }
                ops.push(Op::Register(Box::new(c))); ops.push(Op::Spawn { species: key, at: self.spot(w, 40, seed.id as u64 + 5), count: 3, r: 5 });
                if !seed.carriers.is_full() { seed.carriers.push((Slot::Young, Ref { key, at: seed.at, alive: true, ..Default::default() })); }
            }
            Do::Plant(deed, s, good) => if let Some(x) = self.draw(w, seed, *s) { let mut carriers: ArrayVec<(Slot, Ref), 4> = ArrayVec::new(); for c in seed.carriers.iter().filter(|c| matches!(c.0, Slot::Item | Slot::Pack | Slot::Place | Slot::Tale)).take(3) { carriers.push(*c); } if let Some(id) = self.plant(w, *deed, *good, 50, x, x.at, ArrayVec::new(), &carriers, seed.id) {
                // It did not begin with a deed of its own but with how the last one ended. Say that, and nothing untrue.
                let title = lib.blooms.iter().find(|b| b.id == seed.bloom).map(|b| self.fill(w, seed, &b.title)).unwrap_or_default();
                if let Some(s) = self.seeds.iter_mut().find(|s| s.id == id) { s.line = format!("This one began on day {}, with how '{title}' ended.", tick / w.settings().ticks_per_day().max(1) + 1); if let Some(l) = s.thread.first_mut() { l.text = s.line.clone(); } }
            } },
            Do::Tale(t) => { let teller = self.people.iter().filter(|p| p.alive && !p.id.is_none() && flat2(p.at, self.player) <= 24 * 24).min_by_key(|p| (flat2(p.at, self.player), p.id)).map(|p| p.id); if let Some(who) = teller { ops.push(Op::Speech { who, text: self.fill(w, seed, t), mood: Mood::Content, reply: false }); }
                let topic = Sym::slug(&format!("echo tale {}", seed.id)); ops.push(Op::Emit(Box::new(Event { tick, pos: self.player, actor: EntityId::NONE, kind: EventKind::ClaimMade { topic, text: self.fill(w, seed, t), believed: 3 } }))); if !seed.carriers.iter().any(|c| c.0 == Slot::Tale) && !seed.carriers.is_full() { seed.carriers.push((Slot::Tale, Ref { key: topic, at: seed.at, alive: true, ..Default::default() })); } }
            Do::Fx(s, fx, sound) => if let Some(x) = self.draw(w, seed, *s) { ops.push(Op::Fx { at: x.at.up(), fx: *fx, color: 0xD9C7A0, sound: *sound }); },
            Do::Name => { const A: [&str; 8] = ["Old", "Long", "Quiet", "Red", "Patient", "Hungry", "Last", "Kind"]; const B: [&str; 8] = ["Tooth", "Word", "Promise", "Answer", "Neighbour", "Winter", "Debt", "Mercy"]; if let Some(key) = seed.carriers.iter().find(|c| c.0 == Slot::Item).map(|c| c.1.key) && let Some(it) = self.items.iter_mut().find(|i| i.thing.key == key && i.name.is_empty()) { let h = rng::hash2(w.seed(), key.stable_hash()); it.name = format!("{} {}", A[(h % 8) as usize], B[((h >> 8) % 8) as usize]); } }
            Do::Cost => {
                // What it is made of comes due, by its own strongest property.
                let Some(c) = seed.carriers.iter().find(|c| c.0 == Slot::Item).map(|c| c.1) else { return }; let Some(it) = self.items.iter().find(|i| i.thing.key == c.key) else { return }; let p = reg.props(it.thing); let rest = it.at;
                if p.get(Prop::Heat) >= 50 { self.law(w, seed, sym!("cost_long_winter"), 6000, ops); } else if p.get(Prop::Cold) >= 50 { self.law(w, seed, sym!("cost_thaw"), 6000, ops); }
                else if p.get(Prop::Alive) >= 30 || reg.tags(it.thing).iter().any(|t| t.as_str() == "wood") { if let Some(y) = w.surface_y(rest.x, rest.z) && reg.block_ix.contains_key(&sym!("paleleaf_sapling")) { ops.push(Op::SetBlock { at: BlockPos::new(rest.x, y, rest.z), to: sym!("paleleaf_sapling"), soft: true }); } }
                else if p.get(Prop::Loud) >= 40 || p.get(Prop::Magic) >= 50 { self.act(w, mind, seed, &Do::SpawnKind(sym!("deep"), 2), ops); } else if p.get(Prop::Glow) >= 40 { self.act(w, mind, seed, &Do::SpawnKind(sym!("insect"), 4), ops); } else { self.law(w, seed, sym!("cost_heavy_hands"), 6000, ops); }
            }
            Do::Strike(s, n) => { let by = self.draw(w, seed, *s).map(|r| r.id).unwrap_or(EntityId::NONE); let hp = w.entity(EntityId::PLAYER).map(|p| p.hp_pct).unwrap_or(0); if hp > n.saturating_add(10) { ops.push(Op::Hurt { who: EntityId::PLAYER, amount: *n as u16, kind: DamageKind::Shock, by }); } }
            Do::Ripen(n) => seed.ripe = (seed.ripe as i32 + *n as i32).clamp(0, 100) as u8,
        }
        let _ = lib;
    }
    fn law(&mut self, w: &dyn WorldRead, seed: &Seed, key: Sym, ticks: u32, ops: &mut Vec<Op>) {
        let Some(src) = library().law(key) else { return }; let tick = w.tick();
        // the same air does not come over the valley twice in three days
        if self.airs.iter().any(|a| a.0 == key && tick < a.1 + 72_000) { return; } self.airs.retain(|a| a.0 != key); if self.airs.is_full() { self.airs.remove(0); } self.airs.push((key, tick)); let mut l = src.clone();
        let pack = seed.carriers.iter().find(|c| matches!(c.0, Slot::Pack | Slot::Young | Slot::Beast)).map(|c| c.1.key).unwrap_or(Sym::NONE); let item = seed.carriers.iter().find(|c| c.0 == Slot::Item).map(|c| c.1.key).unwrap_or(Sym::NONE);
        crate::director::compose::bind_law(&mut l, pack, item);
        l.id = LawId(0); l.status = LawStatus::Active; l.born = tick; l.strength = 60; l.expires = (ticks > 0).then(|| tick + ticks.min(12_000) as u64);
        l.scope = LawScope::Sphere { center: if flat2(seed.at, self.player) <= 200 * 200 { seed.at } else { self.player }, r: 72 };
        if ticks == 0 { l.key = crate::director::compose::key2(key, &seed.id.to_string()); }
        l.name = self.fill(w, seed, &l.name); l.text = self.fill(w, seed, &l.text);
        let kind = src.tags.iter().any(|t| t.as_str() == "kind"); let title = library().blooms.iter().find(|b| b.id == seed.bloom).filter(|_| kind).map(|b| self.fill(w, seed, &b.title));
        l.cause = Cause { kind: CauseKind::Deed, actor: "you".into(), actor_id: EntityId::PLAYER, line: title.map(|t| format!("'{t}' ended the way it did.")).unwrap_or_else(|| seed.line.clone()), at: seed.at, counts: vec![("deeds behind it".into(), seed.count.max(1))], ..Default::default() };
        if !l.tags.contains(&sym!("echo")) { l.tags.push(sym!("echo")); }
        if validate::law(&mut l, w.registry()).is_ok() { ops.push(Op::ProposeLaw(Box::new(l))); }
    }
}
