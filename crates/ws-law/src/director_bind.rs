//! Eligibility and binding: which template fits what the player did, and the Cause that comes out of it.
use super::defs::*;
use super::deeds::Deeds;
use super::grammar::{self, Slots};
use super::{flat2, Bindings, Director, Stage};
use ws_types::*;

impl Director {
    pub(super) fn fact(&self, w: &dyn WorldRead, f: Fact) -> u32 {
        let tick = w.tick();
        match f {
            Fact::DirectorSpecies => self.made.iter().filter(|m| !m.reverted && w.count_species(m.key) > 0).count() as u32,
            Fact::GroundItems => self.probe.items as u32,
            Fact::RecentLaws => self.deeds.recent_laws(tick, 6000),
            Fact::GiftGap => if self.deeds.people.iter().any(|p| p.gifts == 0) { self.deeds.people.iter().map(|p| p.gifts as u32).max().unwrap_or(0) } else { 0 },
            Fact::TopTrades => self.deeds.people.iter().map(|p| p.trades as u32).max().unwrap_or(0),
            Fact::CreationNeglect => self.deeds.made.iter().map(|m| tick.saturating_sub(m.seen) as u32).max().unwrap_or(0),
            Fact::Bases => w.bases().len() as u32,
            Fact::TopPressure => self.press.iter().enumerate().filter(|(i, _)| *i != Channel::Neglect.ix() && *i != Channel::Roam.ix()).map(|(_, p)| *p as u32).max().unwrap_or(0),
            Fact::Pending => self.instances.iter().any(|i| i.stage == Stage::Omen && !i.prophesied && library().template(i.template).is_some_and(Self::foretold)) as u32,
            Fact::Villagers => self.deeds.people.len() as u32,
            Fact::CropShare => self.deeds.crop_share().0,
            Fact::Wildness => super::wildness(w.settings()),
            Fact::Robbed => self.deeds.people.iter().map(|p| p.robbed as u32).max().unwrap_or(0),
            Fact::Lost => self.deeds.lost as u32,
            Fact::Strangers => self.strangers as u32,
            Fact::Day => (tick / w.settings().ticks_per_day().max(1)) as u32,
            // Known villagers within 64 m of where the player builds most.
            Fact::BuildNearFolk => { let c = Channel::Build.ix(); match self.deeds.row(self.press_at[c]) { Some(r) if r.total[c] > 0 => self.deeds.people.iter().filter(|p| flat2(p.at, r.at[c]) <= 64 * 64).count() as u32, _ => 0 } }
        }
    }
    /// Prophecies are for what the player should brace for: harm and quarrels on their way.
    fn foretold(t: &EventTemplate) -> bool { t.tier >= EvTier::T && (t.is_harmful() || matches!(t.kind, EvKind::Feud | EvKind::Disaster)) }
    /// Youngest and oldest age of anything tagged so: milestones and finished events.
    fn hist_age(&self, tag: Sym, tick: u64) -> Option<(u64, u64)> {
        let mut out = self.deeds.mark_age(tag, tick);
        for p in self.past.iter().filter(|p| !p.reverted && p.tags.contains(&tag)) { let a = tick.saturating_sub(p.tick); out = Some(match out { Some((lo, hi)) => (lo.min(a), hi.max(a)), None => (a, a) }); }
        out
    }
    pub(super) fn needs_ok(&self, w: &dyn WorldRead, t: &EventTemplate) -> bool {
        let tick = w.tick();
        t.needs.iter().all(|n| match n {
            Need::Pressure(ch, v) => self.press[ch.ix()] >= *v,
            Need::Tally(verb, what, v) => self.deeds.tally(*verb, *what) >= *v,
            Need::Hist(tag, age) => self.hist_age(*tag, tick).is_some_and(|(_, hi)| hi >= *age as u64),
            Need::Recent(tag, within) => self.hist_age(*tag, tick).is_some_and(|(lo, _)| lo <= *within as u64),
            Need::LawTag(tag) => w.laws().iter().any(|l| matches!(l.status, LawStatus::Active | LawStatus::Locked) && l.tags.contains(tag)),
            Need::Belief(v) => self.deeds.beliefs.iter().any(|b| b.yours && b.holders >= *v),
            Need::Grudge(v) => self.deeds.people.iter().any(|p| p.grudge >= *v),
            Need::Fact(f, v) => self.fact(w, *f) >= *v,
            Need::Biome(k) => w.biome(self.probe.pos.x, self.probe.pos.z) == *k,
            Need::After(t) => tick >= *t as u64,
        })
    }
    pub(super) fn forbids_ok(&self, w: &dyn WorldRead, t: &EventTemplate) -> bool {
        let tick = w.tick(); let lib = library();
        !t.forbids.iter().any(|f| match f {
            Forbid::LiveKind(k) => self.instances.iter().any(|i| lib.template(i.template).is_some_and(|x| x.kind == *k)),
            Forbid::Recent(tag, within) => self.hist_age(*tag, tick).is_some_and(|(lo, _)| lo <= *within as u64),
            Forbid::Mode(m) => w.settings().mode == *m,
            Forbid::Fact(f, v) => self.fact(w, *f) >= *v,
        })
    }

    /// Fill the slots of a template in order. None when a selector finds nothing.
    pub(super) fn bind(&self, w: &dyn WorldRead, t: &EventTemplate) -> Option<Bindings> {
        let tick = w.tick(); let reg = w.registry(); let lib = library(); let mut b = Bindings::default();
        let place = |b: &mut Bindings, at: BlockPos| { if !b.has_place { b.has_place = true; b.place = RegionId::of(at); b.at = at; } };
        let count = |b: &mut Bindings, n: u32, when: u64| { if b.count == 0 { b.count = n; b.when = when; } };
        for Slot(name, sel) in &t.binds {
            let second = name.as_str() == "other" || name.as_str() == "actor";
            match sel {
                Selector::RegionMaxPressure(ch) => {
                    let c = ch.ix(); if self.press[c] == 0 { return None; }
                    let row = self.deeds.row(self.press_at[c])?; let src = if *ch == Channel::Neglect { Channel::Build.ix() } else { c };
                    b.has_place = true; b.place = row.region; b.at = row.at[src]; b.ch = Some(*ch);
                    if *ch == Channel::Neglect { count(&mut b, (tick.saturating_sub(row.visit) / w.settings().ticks_per_day().max(1)).max(1) as u32, row.visit); } else { count(&mut b, row.total[c], row.first[c]); }
                    let what = row.what[c]; if reg.block_ix.contains_key(&what) && b.thing.key.is_none() { b.thing = Thing::block(what); } else if reg.species_ix.contains_key(&what) && b.species.is_none() { b.species = what; }
                }
                Selector::TopDeeds(ch, _, _) => {
                    if !b.has_place { return None; } let row = self.deeds.row(b.place)?; let c = ch.ix(); if row.total[c] == 0 { return None; }
                    if b.ch.is_none() || b.ch == Some(*ch) { b.ch = Some(*ch); b.count = row.total[c]; b.when = row.first[c]; }
                }
                Selector::SpeciesMaxTally(tag) => {
                    let ok = |s: Sym| reg.species(s).is_some_and(|d| tag.is_none() || d.tags.contains(tag) || (tag.as_str() == "herd" && d.props.get(Prop::Social) >= 40));
                    let row = self.deeds.species.iter().filter(|r| r.total > 0 && ok(r.species) && r.species != b.species).max_by(|x, y| (x.kills, x.total).cmp(&(y.kills, y.total)).then(y.species.cmp(&x.species)))?;
                    if second { b.other = row.species; } else { b.species = row.species; }
                    place(&mut b, row.at); count(&mut b, row.total, row.last_kill); if b.ch.is_none() { b.ch = Some(Channel::Hunt); }
                }
                Selector::SpeciesMaxFed => {
                    let row = self.deeds.species.iter().filter(|r| r.fed > 0 && reg.species_ix.contains_key(&r.species)).max_by(|x, y| x.fed.cmp(&y.fed).then(y.species.cmp(&x.species)))?;
                    if second { b.other = row.species; } else { b.species = row.species; }
                }
                Selector::Species(k) => { if !reg.species_ix.contains_key(k) { return None; }
                if second { b.other = *k; } else { b.species = *k; } }
                Selector::Tallied(verb, what) => { let n = self.deeds.tally(*verb, *what); if n == 0 { return None; } count(&mut b, n, self.deeds.last_deed); }
                Selector::Kind(tag) => {
                    // A shipped kind with this tag: one that lives in this biome if there is any; which one depends on the place and the template.
                    let biome = w.biome(self.probe.pos.x, self.probe.pos.z);
                    let fits = |d: &SpeciesDef, local: bool| d.origin == Origin::Core && d.key != b.species && d.key != b.other && d.tags.contains(tag) && (!local || d.habitat.biomes.contains(&biome));
                    let local = reg.species.iter().any(|d| fits(d, true)); let n = reg.species.iter().filter(|d| fits(d, local)).count(); if n == 0 { return None; }
                    let pick = (rng::hash2(rng::hash2(w.seed(), t.id.stable_hash()), rng::hash_pos(7, self.probe.pos.x >> 7, 0, self.probe.pos.z >> 7)) % n as u64) as usize;
                    let k = reg.species.iter().filter(|d| fits(d, local)).nth(pick)?.key;
                    if second { b.other = k; } else { b.species = k; }
                }
                Selector::LocalSpecies(tag) => {
                    let mut best: Option<(u32, Sym)> = None;
                    for d in &reg.species { if d.key == b.species || d.origin != Origin::Core || !(tag.is_none() || d.tags.contains(tag)) { continue; } let n = w.count_species(d.key); if n > 0 && best.is_none_or(|x| n > x.0) { best = Some((n, d.key)); } }
                    let k = best?.1; if second { b.other = k; } else { b.species = k; }
                }
                Selector::DirectorSpecies(n) => {
                    // The second of two kinds has to share ground with the first (within a region and a half).
                    let first = self.made.iter().find(|m| m.key == b.species).map(|m| m.at);
                    let m = self.made.iter().filter(|m| !m.reverted && m.key != b.species && reg.species_ix.contains_key(&m.key) && w.count_species(m.key) > 0 && (!second || first.is_none_or(|f| flat2(f, m.at) <= 192 * 192))).nth(if second { 0 } else { *n as usize })?;
                    if second { b.other = m.key; } else { b.species = m.key; } place(&mut b, m.at); if b.from.is_none() { b.from = self.past.iter().find(|p| p.id == m.event).and_then(|p| p.entry); } count(&mut b, w.count_species(m.key), m.born);
                }
                Selector::VillagerMaxGifts | Selector::VillagerMaxTrades | Selector::VillagerRobbed | Selector::VillagerByGrudge => {
                    let val = |p: &super::deeds::Person| match sel { Selector::VillagerMaxGifts => p.gifts as u32, Selector::VillagerMaxTrades => p.trades as u32, Selector::VillagerRobbed => p.robbed as u32, _ => p.grudge as u32 };
                    let p = self.deeds.people.iter().filter(|p| val(p) > 0 && p.id != b.a && p.id != b.b).max_by(|x, y| val(x).cmp(&val(y)).then(y.id.cmp(&x.id)))?;
                    if second { b.b = p.id; } else { b.a = p.id; } place(&mut b, p.at); count(&mut b, val(p), p.last);
                }
                Selector::VillagerLeastGifts => {
                    let from = self.deeds.people.iter().find(|p| p.id == b.a).map(|p| p.at).unwrap_or(self.probe.pos);
                    let p = self.deeds.people.iter().filter(|p| p.id != b.a && p.id != b.b && p.gifts == 0).min_by_key(|p| (flat2(p.at, from), p.id))?;
                    if second { b.b = p.id; } else { b.a = p.id; }
                }
                Selector::VillagerNear(n) => {
                    // A teller is welcome but never required.
                    let id = self.probe.near_v.iter().take(self.probe.near_n as usize).filter(|v| **v != b.a && **v != b.b).nth(*n as usize).copied()
                        .or_else(|| self.deeds.people.iter().filter(|p| p.id != b.a && p.id != b.b).min_by_key(|p| (flat2(p.at, self.probe.pos), p.id)).map(|p| p.id));
                    if let Some(id) = id { if second { b.b = id; } else { b.a = id; } }
                }
                Selector::BeliefMaxFollowers => {
                    let bl = self.deeds.beliefs.iter().filter(|x| x.yours && x.holders > 0).max_by(|x, y| x.holders.cmp(&y.holders).then(y.topic.cmp(&x.topic)))?;
                    b.belief = bl.topic; place(&mut b, bl.at); count(&mut b, bl.holders as u32, bl.tick);
                    if b.thing.key.is_none() { if reg.block_ix.contains_key(&bl.topic) { b.thing = Thing::block(bl.topic); } else if reg.species_ix.contains_key(&bl.topic) { b.thing = Thing::creature(bl.topic); } }
                }
                Selector::PastEvent(tag) => {
                    // Old stories are only worth retelling until the player has made newer ones.
                    let real = self.past.iter().any(|p| !p.tags.contains(&sym!("prehistory")) && p.entry.is_some());
                    let p = self.past.iter().rev().find(|p| p.entry.is_some() && !p.reverted && (tag.is_none() || p.tags.contains(tag)) && (if p.tags.contains(&sym!("prehistory")) { !real } else { p.foreign || p.kind != EvKind::Legend }) && { let mut x = b; x.past = p.id; self.inherit(&mut x, &p.bind); !self.is_taboo(x.taboo_key(t), tick) })?;
                    b.past = p.id; b.from = p.entry; let pb = p.bind; self.inherit(&mut b, &pb); if b.count == 0 { b.count = p.count; b.when = p.tick; }
                }
                Selector::PendingEvent => {
                    let i = self.instances.iter().find(|i| i.stage == Stage::Omen && !i.prophesied && lib.template(i.template).is_some_and(Self::foretold))?;
                    b.past = i.id; b.from = i.entry; let pb = i.bind; self.inherit(&mut b, &pb); if b.count == 0 { b.count = pb.count; b.when = pb.when; }
                }
                Selector::NeglectedCreation => {
                    let m = self.deeds.made.iter().filter(|m| reg.exists(m.thing)).max_by_key(|m| (tick.saturating_sub(m.seen), m.born))?;
                    b.thing = m.thing; place(&mut b, m.at); count(&mut b, (tick.saturating_sub(m.seen) / w.settings().ticks_per_day().max(1)).max(1) as u32, m.seen); if b.ch.is_none() { b.ch = Some(Channel::Create); }
                }
                Selector::DeathSite => self.bind_mark(&mut b, sym!("death_site"), reg, false)?,
                Selector::Mark(tag) => self.bind_mark(&mut b, *tag, reg, false)?,
                Selector::OldMark(tag) => self.bind_mark(&mut b, *tag, reg, true)?,
                Selector::TopChannel => {
                    let ch = self.top_channel(); let c = ch.ix(); let total: u32 = self.deeds.rows.iter().map(|r| r.total[c]).sum(); if total == 0 { return None; }
                    let row = self.deeds.rows.iter().max_by_key(|r| (r.total[c], std::cmp::Reverse(r.region)))?;
                    b.ch = Some(ch); count(&mut b, total, row.first[c]); place(&mut b, row.at[c]);
                    let what = row.what[c]; if reg.species_ix.contains_key(&what) && b.species.is_none() { b.species = what; } else if reg.block_ix.contains_key(&what) && b.thing.key.is_none() { b.thing = Thing::block(what); }
                }
                Selector::RecentLaw => {
                    let l = w.laws().iter().filter(|l| l.status == LawStatus::Active && l.expires.is_none() && tick.saturating_sub(l.born) <= 24_000 && !l.tags.contains(&sym!("storm")) && super::compose::invert_law(l).is_some()).max_by_key(|l| (l.born, l.id))?;
                    b.law = Some(l.id); b.law_key = l.key; if b.from.is_none() && l.entry.0 != 0 { b.from = Some(l.entry); }
                    if !b.has_place { b.at = if l.cause.at != BlockPos::default() { l.cause.at } else { self.probe.pos }; b.place = RegionId::of(b.at); b.has_place = true; }
                    count(&mut b, self.deeds.recent_laws(tick, 6000).max(1), l.born);
                }
                Selector::Base => {
                    let base = w.bases().iter().min_by_key(|x| (flat2(x.0, self.probe.pos), x.0))?;
                    b.has_place = true; b.place = RegionId::of(base.0); b.at = base.0; count(&mut b, base.2, tick);
                }
                Selector::Player => { b.has_place = true; b.at = self.probe.pos; b.place = RegionId::of(b.at); }
            }
        }
        Some(b)
    }
    /// Only what the settlers did before anybody arrived stands behind this: every world began with it, so it may bring a visit
    /// but never a law.
    pub(super) fn before_you(&self, b: &Bindings) -> bool { b.mark.is_some() && !self.deeds.marks.iter().any(|m| m.tag == b.mark && m.bias == 0) }
    fn bind_mark(&self, b: &mut Bindings, tag: Sym, reg: &Registry, oldest: bool) -> Option<()> {
        let own = self.deeds.marks.iter().any(|m| m.tag == tag && m.bias == 0);
        let m = if oldest { self.deeds.marks.iter().filter(|m| m.tag == tag && (m.bias == 0 || !own)).min_by_key(|m| m.tick as i64 - m.bias as i64) } else { self.deeds.find_mark(tag) }?;
        b.mark = tag; if !b.has_place { b.has_place = true; b.place = RegionId::of(m.at); b.at = m.at; }
        if reg.species_ix.contains_key(&m.what) { if b.species.is_none() { b.species = m.what; } } else if reg.block_ix.contains_key(&m.what) && b.thing.key.is_none() { b.thing = Thing::block(m.what); }
        if b.count == 0 { b.count = m.n.max(1); b.when = m.tick; }
        if b.from.is_none() { b.from = m.entry.or_else(|| self.past.iter().find(|p| m.bias > 0 && p.tags.contains(&sym!("prehistory")) && p.tags.contains(&tag) && p.bind.at == m.at).and_then(|p| p.entry)); }
        Some(())
    }
    /// A later event takes over what the earlier one was about, wherever it has nothing of its own.
    fn inherit(&self, b: &mut Bindings, p: &Bindings) {
        if !b.has_place && p.has_place { b.has_place = true; b.place = p.place; b.at = p.at; }
        if b.species.is_none() { b.species = p.species; }
        if b.other.is_none() { b.other = p.other; }
        if b.a.is_none() { b.a = p.a; }
        if b.b.is_none() { b.b = p.b; }
        if b.belief.is_none() { b.belief = p.belief; }
        if b.thing.key.is_none() { b.thing = p.thing; }
        if b.ch.is_none() { b.ch = p.ch; }
        if b.law_key.is_none() { b.law_key = p.law_key; }
    }
    /// Bind a legend straight to one finished event.
    pub(super) fn bind_past(&self, w: &dyn WorldRead, t: &EventTemplate, past: u32) -> Option<Bindings> {
        let p = self.past.iter().find(|p| p.id == past)?; let mut b = Bindings { past, from: p.entry, count: p.count, when: p.tick, ..Default::default() };
        let pb = p.bind; self.inherit(&mut b, &pb);
        // Other slots (a teller, say) still bind the usual way.
        for Slot(name, sel) in &t.binds { if let Selector::VillagerNear(_) = sel { let id = self.probe.near_v.iter().take(self.probe.near_n as usize).find(|v| **v != b.a && **v != b.b).copied(); if let Some(id) = id { if name.as_str() == "actor" { b.b = id } else if b.a.is_none() { b.a = id } } } }
        let _ = w; b.has_cause().then_some(b)
    }

    fn channel_cause(ch: Option<Channel>, kind: CauseKind) -> CauseKind {
        if kind != CauseKind::Deed { return kind; }
        match ch { Some(Channel::Neglect) => CauseKind::Neglect, Some(Channel::Preach) => CauseKind::Words, Some(Channel::Create) => CauseKind::Creation, Some(Channel::Magic) => CauseKind::Magic, _ => CauseKind::Deed }
    }
    /// The traceable reason: who, what was counted, where, and which earlier entries it grew out of.
    pub(super) fn cause(&self, w: &dyn WorldRead, t: &EventTemplate, b: &Bindings, event: u32) -> Cause {
        let lib = library(); let mut kind = Self::channel_cause(b.ch, t.cause);
        // What happened before the world began was not the player's doing. (Not Origin: that is never made to wait for a slot.)
        if kind == CauseKind::Deed && b.mark.is_some() && b.ch.is_none() && self.deeds.marks.iter().any(|m| m.tag == b.mark && m.bias > 0 && m.at == b.at) { kind = CauseKind::Director; }
        let slots = self.slots(w, b, "", "");
        let pick = |pre: &str| -> String { let by_id = format!("{pre}.{}", t.id); if lib.has(&by_id) { return by_id; }
        if let Some(ch) = b.ch { let by_ch = format!("{pre}.{}", ch.name().to_ascii_lowercase()); if lib.has(&by_ch) { return by_ch; } } format!("{pre}.any") };
        let mut c = Cause { kind, actor: match kind { CauseKind::Belief => "the faithful".into(), CauseKind::Origin => "the first settlers".into(), CauseKind::Director => "fate".into(), _ => "you".into() }, actor_id: if matches!(kind, CauseKind::Belief | CauseKind::Origin | CauseKind::Director) { EntityId::NONE } else { EntityId::PLAYER },
            line: grammar::render(lib, &pick("c"), w.seed(), event, t.tone, &slots), at: b.at, thing: b.thing.key.is_some().then_some(b.thing), ..Default::default() };
        if b.count > 0 { c.counts.push((grammar::word(lib, &pick("n"), w.seed(), event as u64, t.tone, &slots), b.count)); }
        for e in [b.from, b.from2].into_iter().flatten() { if !c.from.contains(&e) { c.from.push(e); } }
        // A thread hands its root down, so chains read as chains in the book.
        if t.kind != EvKind::Legend && let Some(i) = self.thread_of(b) && let Some(r) = self.threads[i].root && !c.from.contains(&r) { c.from.push(r); }
        c
    }
    /// Who somebody is. Strangers the Director brought carry their names; the authored villagers of a Classic world are
    /// recognised by the order they were born in (ws-sim spawns them first, in content order); anyone else is "a neighbour".
    pub(super) fn person_name(&self, w: &dyn WorldRead, id: EntityId) -> String {
        if id.is_none() { return String::new(); }
        if id == EntityId::PLAYER { return "you".into(); }
        let row = self.deeds.people.iter().find(|p| p.id == id);
        if let Some(p) = row && !p.name.is_empty() { return p.name.clone(); }
        let people = &ws_content::content().villagers;
        let key = row.map(|p| p.key).filter(|k| k.is_some()).or_else(|| w.entity(id).map(|e| e.species)).unwrap_or(Sym::NONE);
        if let Some(v) = people.iter().find(|v| v.key == key) { return v.name.clone(); }
        if self.first_villager != 0 && id.0 >= self.first_villager && w.settings().classic_valley && let Some(v) = people.get((id.0 - self.first_villager) as usize) { return v.name.clone(); }
        if key.is_none() || key.as_str() == "villager" || key.as_str() == "person" { grammar::person_name(library(), w.seed(), id.0 as u64) } else { text::title_case(&key.as_str().replace('_', " ")) }
    }
    /// Values for the grammar slots of one binding. `name` = the new thing, `title` = the title of the event itself.
    pub(super) fn slots(&self, w: &dyn WorldRead, b: &Bindings, name: &str, title: &str) -> Slots {
        let reg = w.registry(); let lib = library(); let tick = w.tick();
        let sp = |k: Sym| reg.species(k).map(|d| (d.name.to_lowercase(), if d.plural.is_empty() { grammar::plural(&d.name.to_lowercase()) } else { d.plural.to_lowercase() })).unwrap_or_default();
        let (species, species_pl) = sp(b.species); let other = sp(b.other).1;
        let belief = self.deeds.beliefs.iter().find(|x| x.topic == b.belief).map(|x| x.text.trim_end_matches(['.', '!']).to_string()).unwrap_or_default();
        let event = if b.past != 0 { self.past.iter().find(|p| p.id == b.past).map(|p| p.title.clone()).or_else(|| self.instances.iter().find(|i| i.id == b.past).map(|i| i.title.clone())).unwrap_or_default() } else { title.to_string() };
        let law = b.law.and_then(|id| w.laws().iter().find(|l| l.id == id)).map(|l| l.name.clone()).unwrap_or_default();
        Slots { actor: if b.b.is_none() { String::new() } else { self.person_name(w, b.b) }, victim: self.person_name(w, b.a), species, species_pl, other,
            place: if b.has_place { grammar::place_name(lib, w, b.place) } else { String::new() }, block: if b.thing.key.is_some() && reg.exists(b.thing) { reg.name(b.thing).to_lowercase() } else { String::new() },
            belief, count: b.count, ago: if b.when > 0 || b.count > 0 { grammar::ago(tick, b.when, w.settings().ticks_per_day(), 0) } else { String::new() }, title: self.title.clone(), name: name.to_string(), event, law, god: if b.belief.is_some() { grammar::god_name(lib, w.seed(), b.belief) } else { String::new() } }
    }
    /// The channel the player leans on hardest, for titles.
    pub(super) fn top_channel(&self) -> Channel {
        let mut best = (0u32, Channel::Build);
        for ch in Channel::ALL { if matches!(ch, Channel::Neglect | Channel::Roam) { continue; } let total: u32 = self.deeds.rows.iter().map(|r| r.total[ch.ix()]).sum(); let score = total * 100 / super::deeds::FULL[ch.ix()]; if score > best.0 { best = (score, *ch); } }
        best.1
    }
    /// Most common target of a channel across the regions, for titles ("the Wolf-Ender").
    pub(super) fn top_what(&self, ch: Channel) -> Sym { self.deeds.rows.iter().max_by_key(|r| r.total[ch.ix()]).map(|r| r.what[ch.ix()]).unwrap_or(Sym::NONE) }
    #[allow(dead_code)] pub(super) fn pressure_at(&self, r: RegionId, ch: Channel, tick: u64) -> u8 { self.deeds.row(r).map(|row| Deeds::pressure(row, ch, tick)).unwrap_or(0) }
}
