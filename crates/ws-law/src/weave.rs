//! Consequences: when two laws in force touch the same thing, they sometimes produce a third, named law, so a late world is woven
//! rather than stacked. A consequence shows its omen like any law, costs no slot, stands on both parents and fades if either is undone.
use crate::deeds::{self, Syms};
use crate::state::Who;
use crate::state::*;
use crate::{book, inst, Compiled, LawState};
use ws_types::*;

/// Points per divergence-minute while both parents hold: about five minutes from first sign to law.
const RATE: u32 = 200;
const GAP_MIN: u64 = 10;
const MAX_WEAVES: usize = 8;
/// Of the pairs that touch, this many in a hundred produce something (decided by the world's seed, so a pair either does or never will).
const CHANCE: u64 = 45;

struct Weave {
    pair: &'static str,
    /// About one thing both laws touch ({s}/{ss}), and about nothing in particular ({q} = "Law A and Law B").
    of_name: &'static str, name: &'static str, of_text: &'static str, text: &'static str,
    of_omen: &'static str, omen: &'static str, of_murmur: &'static str, murmur: &'static str,
    /// What it does to the thing when the thing is a creature; anything else becomes a little more precious and a little more magical.
    creature: &'static [(Prop, u8)], dials: &'static [(Dial, u32)],
}

const WEAVES: [Weave; 10] = [
    Weave { pair: "wild_wild", of_name: "The {Ss} Compare Notes", name: "The Wild Compares Notes",
        of_text: "Two things became true of the {ss} at once, and they have put them together. They keep closer company now and are harder to surprise.",
        text: "Two laws met in the wild: {q}. Animals of every kind noticed, and there are more of them about.",
        of_omen: "the {ss} are doing two odd things at once, and it looks rehearsed", omen: "tracks of different animals keep crossing at the same spot",
        of_murmur: "first one thing, then the other. Now the {ss} do both at once. That is planning, that is.", murmur: "the animals are up to something. All of them. Together.",
        creature: &[(Prop::Social, 20), (Prop::Senses, 15)], dials: &[(Dial::CreatureRate, 115)] },
    Weave { pair: "wild_people", of_name: "Wrenfold Tells Tales of the {Ss}", name: "Wrenfold Reads the Woods",
        of_text: "The village has put two and two together about the {ss}. Children hear the story at bedtime, and nobody goes near one without a reason.",
        text: "Two laws met: {q}. Wrenfold now plans its days around the animals, and gossips about it.",
        of_omen: "a villager is telling a story about the {ss}, with gestures", omen: "the villagers check the treeline before they go out",
        of_murmur: "my gran had a saying about {ss}. She did not, but she will have by tomorrow.", murmur: "we keep a tally of what the woods are doing. It is longer than last week.",
        creature: &[(Prop::Dread, 15), (Prop::Charm, 10)], dials: &[(Dial::GossipSpeed, 120)] },
    Weave { pair: "wild_land", of_name: "The Land Sides with the {Ss}", name: "The Seasons Take Sides",
        of_text: "The ground and the weather noticed what became of the {ss}, and chose a side. The {ss} thrive where the land has changed.",
        text: "Two laws met out of doors: {q}. The land helps its own now, and everything grows faster.",
        of_omen: "the {ss} gather where the ground has changed, as if invited", omen: "green shoots in a place that had none last week",
        of_murmur: "even the hill is on the side of the {ss} now. I would not argue with a hill.", murmur: "things are growing where we did not plant them. Nobody is complaining yet.",
        creature: &[(Prop::Breeds, 10), (Prop::Size, 10)], dials: &[(Dial::GrowthRate, 120)] },
    Weave { pair: "wild_self", of_name: "The {Ss} Know Your Handiwork", name: "The Wild Knows Your Handiwork",
        of_text: "The {ss} have learned how you live and what you make. They can tell your work from anyone else's, and they are curious about it.",
        text: "Two laws met where you live: {q}. Animals can tell what is yours, and find it fascinating.",
        of_omen: "a {s} is inspecting something you made, very seriously", omen: "paw prints all around the last thing you made",
        of_murmur: "a {s} sat outside your door all morning, looking at the hinges.", murmur: "the animals know which house is yours. I would lock the larder.",
        creature: &[(Prop::Curious, 25), (Prop::Senses, 10)], dials: &[(Dial::DropRate, 115)] },
    Weave { pair: "people_people", of_name: "Wrenfold Has a Policy on the {Ss}", name: "Wrenfold Holds Meetings Now",
        of_text: "Two customs about the {ss} have been written on one board in the square. Nobody is allowed an opinion that is not on it.",
        text: "Two laws met in the village: {q}. Wrenfold holds meetings about it. Word travels faster; joy, slower.",
        of_omen: "someone has nailed a board about the {ss} to the well", omen: "chairs have been set out in the square, in rows",
        of_murmur: "it is all on the board now. The {ss} have a policy. I voted, I think.", murmur: "there is a meeting tonight. There was one last night. I fear there is one tomorrow.",
        creature: &[(Prop::Sacred, 10), (Prop::Value, 10)], dials: &[(Dial::GossipSpeed, 125), (Dial::VillagerJoy, 94)] },
    Weave { pair: "people_land", of_name: "Wrenfold Plans Around the {Ss}", name: "Wrenfold Keeps a Weather Book",
        of_text: "Between what the village believes and what the land has become, the {ss} are something Wrenfold plans around. Paths bend to them and prices mention them.",
        text: "Two laws met: {q}. Wrenfold keeps a weather book now and sets its prices by it.",
        of_omen: "villagers pace out the ground near the {ss} and write things down", omen: "a villager licks a finger, holds it up, and changes a price",
        of_murmur: "we are planning the lane around the {ss}. They were here first, apparently.", murmur: "rain by evening, so bread is dearer. It is in the book.",
        creature: &[(Prop::Value, 15)], dials: &[(Dial::TradePrice, 112)] },
    Weave { pair: "people_self", of_name: "Wrenfold Wants {Ss} Like Yours", name: "Wrenfold Copies Your Mistakes Too",
        of_text: "What you do with the {ss} and what the village thinks of you have met in the middle. Everybody wants {ss} like yours, done your way.",
        text: "Two laws met: {q}. Wrenfold copies how you do things now, including the parts you got wrong.",
        of_omen: "a villager is holding their {s} the way you hold yours", omen: "someone in the square is doing an impression of you, kindly",
        of_murmur: "is this how you hold a {s}? No, do not tell me. I have nearly got it.", murmur: "we do it your way now. Even the bit that does not work.",
        creature: &[(Prop::Value, 10), (Prop::Charm, 10)], dials: &[(Dial::BuildCopy, 130)] },
    Weave { pair: "land_land", of_name: "The Weather Favours the {Ss}", name: "Sky and Ground Are in Cahoots",
        of_text: "Sky and ground have both changed around the {ss}, and now they answer each other. Where the {ss} are, it rains a little more.",
        text: "Two laws met: {q}. Sky and ground answer each other now: more rain, and more grows where it falls.",
        of_omen: "a small cloud keeps station over the {ss}", omen: "it rains on one field and not the next, twice in a row",
        of_murmur: "that cloud follows the {ss} about. It is not natural. It is quite handy.", murmur: "the sky and the hill are talking. We are not included.",
        creature: &[(Prop::Growth, 15)], dials: &[(Dial::RainRate, 120), (Dial::GrowthRate, 110)] },
    Weave { pair: "land_self", of_name: "The Land Keeps Your {Ss}", name: "The Land Edits Your Work",
        of_text: "What you make and what the land has become have met. The land has taken an interest in your {ss}: left alone, they weather into something better.",
        text: "Two laws met: {q}. The land has opinions about your work, and what you leave out weathers faster.",
        of_omen: "moss has picked one of your {ss} and left the rest", omen: "one corner of your work has weathered a year in a week",
        of_murmur: "the moss has a favourite of your {ss}. Do not ask me how I know.", murmur: "the hill has been editing your wall. I think it is an improvement.",
        creature: &[(Prop::Curious, 15)], dials: &[(Dial::DecayRate, 120)] },
    Weave { pair: "self_self", of_name: "Your {Ss} Picked Up Your Habits", name: "Your Habits Have Habits",
        of_text: "Two things you keep doing have met in the {ss}. They have picked up your habits and carry on a little without you.",
        text: "Two laws about you met: {q}. Your habits have habits of their own now, and wonder comes easier.",
        of_omen: "one of your {ss} did the thing before you asked", omen: "you catch yourself doing two things at once, well",
        of_murmur: "your {ss} were at it again this morning. You were still asleep.", murmur: "you have a way of doing things. Now the things have it too.",
        creature: &[(Prop::Smart, 15)], dials: &[(Dial::XpWonder, 120)] },
];

fn domain(g: LawGroup) -> (u8, &'static str) {
    match g { LawGroup::Fauna | LawGroup::Flora => (0, "wild"), LawGroup::Folk | LawGroup::Faith => (1, "people"), LawGroup::Earth | LawGroup::Sky => (2, "land"), LawGroup::Craft | LawGroup::Self_ => (3, "self") }
}
/// Template key for two groups and whether there is a thing to be about.
fn key_for(a: LawGroup, b: LawGroup, of: bool) -> Sym {
    let (x, y) = if domain(a).0 <= domain(b).0 { (domain(a).1, domain(b).1) } else { (domain(b).1, domain(a).1) };
    Sym::new(&format!("weave.{x}_{y}{}", if of { ".of" } else { "" }))
}

/// Twenty built-in templates: each of the ten pairs of domains, about a thing and about nothing in particular.
pub fn templates(sy: &Syms) -> Vec<LawTemplate> {
    let mut out = Vec::new();
    for w in &WEAVES {
        for of in [false, true] {
            let Some(key) = Sym::try_new(&format!("weave.{}{}", w.pair, if of { ".of" } else { "" })) else { continue };
            let mods = if of { w.creature.iter().map(|&(prop, v)| PropMod { sel: Sel::key(sy.bind), prop, op: Math::Add, v }).collect() } else { vec![] };
            let dials = w.dials.iter().map(|&(dial, v)| DialMod { dial, v }).collect();
            out.push(LawTemplate {
                law: Law { key, name: (if of { w.of_name } else { w.name }).into(), text: (if of { w.of_text } else { w.text }).into(), icon: Sym::new("knot"), tags: vec![Sym::new("weave")], mods, dials, strength: START_STRENGTH, ..Law::default() },
                tier: Tier::Minor, wild: 1, group: LawGroup::Self_, aspect: Sym::new("weave"),
                // Never fed by the usual routes: a consequence is fed by its two parents (see `weave_step`).
                feeds: vec![Feed { src: FeedSrc::LawActive(Sym::new("weave")), sel: Sel::default(), pts_pct: 0 }], gates: vec![],
                omen: (if of { w.of_omen } else { w.omen }).into(), omen_rules: vec![], murmur: (if of { w.of_murmur } else { w.murmur }).into(), next: Sym::NONE,
            });
        }
    }
    out
}

pub(crate) fn is_weave(tpl: Sym) -> bool { tpl.as_str().starts_with("weave.") }

impl LawState {
    /// Do laws `i` and `j` touch the same thing? A thing both are about, a thing one is about and the other changes, or a dial both move.
    fn touch(&self, i: usize, j: usize, reg: &Registry) -> Option<Option<Thing>> {
        let (la, lb, ma, mb) = (&self.laws[i], &self.laws[j], &self.core.meta[i], &self.core.meta[j]);
        if ma.bind.key.is_some() && ma.bind == mb.bind { return Some(Some(ma.bind)); }
        let sy = &self.rt.cp.sy;
        let changes = |l: &Law, t: Thing| -> bool {
            if t.key.is_none() || !reg.exists(t) { return false; }
            let (kind, tags, props) = deeds::facts(reg, t, sy);
            l.mods.iter().map(|m| &m.sel).chain(l.rules.iter().map(|r| &r.host)).any(|s| (s.id.is_some() || s.tag.is_some() || !s.need.is_empty()) && s.matches(kind, t.key, tags, &props))
        };
        if changes(lb, ma.bind) { return Some(Some(ma.bind)); }
        if changes(la, mb.bind) { return Some(Some(mb.bind)); }
        if la.dials.iter().any(|d| !crate::sig::is_tint(d.dial) && lb.dials.iter().any(|e| e.dial == d.dial)) { return Some(None); }
        None
    }
    fn weave_parent_ok(&self, i: usize) -> bool {
        let (l, m) = (&self.laws[i], &self.core.meta[i]);
        matches!(l.status, LawStatus::Active | LawStatus::Locked) && l.expires.is_none() && m.fade_tick.is_none() && !is_weave(m.tpl) && m.parent2.is_none()
    }

    /// Feed consequences that are forming, land the one that is ready, and now and then start a new one.
    pub(crate) fn weave_step(&mut self, cp: &Compiled, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let (dc, tick, reg) = (self.core.dc, w.tick(), w.registry());
        let ticks = (200 * 100 / self.core.speed.max(1) as u32).max(1);
        let on = |s: &Self, id: LawId| s.laws.iter().position(|l| l.id == id).is_some_and(|i| s.weave_parent_ok(i));
        // Forming ones: both parents must still hold.
        let mut i = 0;
        while i < self.core.records.len() {
            let Some((a, b)) = self.core.records[i].weave else { i += 1; continue };
            let Some(tp) = cp.by_key.get(&self.core.records[i].tpl).map(|t| &cp.tpl[*t as usize]) else { i += 1; continue };
            if !(on(self, a) && on(self, b)) {
                if self.core.records[i].stage.shows_omen() { self.omen_end(i, tp, tick); }
                self.core.records.remove(i);
                continue;
            }
            let theta = self.theta(tp.t.tier, 0, 100) as u32;
            let r = &mut self.core.records[i];
            if r.stage != Stage::Proposed {
                r.pts = (r.pts + RATE / 6).min(theta * 2); r.fed_dc = dc;
                if let Some(c) = r.contrib.first_mut() { c.pts = r.pts; c.count = c.count.saturating_add(ticks); }
            }
            let ready = r.stage == Stage::Looming && r.pts >= theta && tick.saturating_sub(r.stage_tick) >= 1200;
            if ready && self.core.approved.is_empty() && dc.saturating_sub(self.core.gov.last_weave_dc) >= GAP_MIN * DC_MIN && self.propose_weave(i, tp, a, b, w, ops) { self.core.gov.last_weave_dc = dc; }
            i += 1;
        }
        // A new one: at most one forming at a time, and not too many in force.
        if self.core.records.iter().any(|r| r.weave.is_some()) || self.core.records.len() >= RECORD_CAP || self.core.gov.first_law_tick.is_none() { return; }
        if self.core.gov.last_weave_dc != 0 && dc.saturating_sub(self.core.gov.last_weave_dc) < GAP_MIN * DC_MIN { return; }
        let woven = self.laws.iter().zip(&self.core.meta).filter(|(l, m)| matches!(l.status, LawStatus::Active | LawStatus::Locked) && is_weave(m.tpl)).count();
        let plain = self.laws.iter().zip(&self.core.meta).filter(|(l, m)| matches!(l.status, LawStatus::Active | LawStatus::Locked) && !is_weave(m.tpl) && l.expires.is_none()).count();
        if woven >= MAX_WEAVES || woven * 3 >= plain || self.wild() < 1 { return; }
        let n = self.laws.len();
        for j in 0..n {
            if !self.weave_parent_ok(j) { continue; }
            for i in 0..j {
                if !self.weave_parent_ok(i) { continue; }
                let (ma, mb) = (&self.core.meta[i], &self.core.meta[j]);
                // Not a law and its own stages, parent or child.
                if ma.tpl == mb.tpl && ma.tpl.is_some() || ma.parent == Some(mb.id) || mb.parent == Some(ma.id) || ma.stages.contains(&mb.tpl) || mb.stages.contains(&ma.tpl) { continue; }
                let (ka, kb) = (self.laws[i].key.stable_hash(), self.laws[j].key.stable_hash());
                if rng::hash2(w.seed(), ka.min(kb) ^ ka.max(kb).rotate_left(17)) % 100 >= CHANCE { continue; }
                let Some(thing) = self.touch(i, j, reg) else { continue };
                let of = thing.is_some_and(|t| reg.exists(t));
                let tkey = key_for(ma.group, mb.group, of);
                let Some(tp) = cp.by_key.get(&tkey).map(|t| &cp.tpl[*t as usize]) else { continue };
                let (a, b) = (self.laws[i].id, self.laws[j].id);
                let bind = if of { thing.unwrap_or_default() } else { Thing { kind: ThingKind::Building, key: Sym::new(&format!("l{}_l{}", a.0, b.0)) } };
                let ikey = inst::instance_key(tkey, bind);
                if self.laws.iter().any(|l| l.key == ikey) || self.core.sealed.contains(&(tkey, bind)) { continue; }
                let Err(pos) = self.record_ix(tkey, bind) else { continue };
                let mut names = if of { inst::names(reg, bind) } else { Names::default() };
                names.q = text::clean(&format!("{} and {}", self.laws[i].name, self.laws[j].name), 110);
                let at = self.laws[j].cause.at;
                let serial = self.core.next_serial & 0x0FFF_FFFF; self.core.next_serial = serial + 1;
                let mut contrib = ArrayVec::new();
                contrib.push(Contrib { who: Who::You, verb: Verb::Neglect, what: bind, sub: SUB_CHAIN, pts: 0, count: 0 });
                self.core.records.insert(pos, Record { tpl: tkey, bind, names, serial, first_tick: tick, fed_dc: dc, contrib, parent: Some(a), weave: Some((a, b)), escalating: true, forced: true, sx: at.x as i64, sy: at.y as i64, sz: at.z as i64, sw: 1, ..Record::default() });
                let _ = tp;
                return;
            }
        }
    }

    /// The consequence becomes law: built from its template and its two parents, no slot.
    fn propose_weave(&mut self, i: usize, tp: &crate::Tpl, a: LawId, b: LawId, w: &dyn WorldRead, ops: &mut Vec<Op>) -> bool {
        let (reg, tick) = (w.registry(), w.tick());
        let (Some(la), Some(lb)) = (self.law(a), self.law(b)) else { return false };
        let (Some(ma), Some(mb)) = (self.core.meta.iter().find(|m| m.id == a), self.core.meta.iter().find(|m| m.id == b)) else { return false };
        let r = &self.core.records[i];
        let (bind, key) = (r.bind, r.tpl);
        if self.laws.len() >= limits::ACTIVE_LAWS { return false; }
        let Some(mut law) = inst::instantiate(&tp.t, bind, &r.names, reg, &self.rt.cp.sy) else { return false };
        // A thing that is not a creature becomes a little more precious and a little stranger instead.
        if !law.mods.is_empty() && bind.kind != ThingKind::Creature { let sel = law.mods[0].sel.clone(); law.mods = vec![PropMod { sel: sel.clone(), prop: Prop::Value, op: Math::Add, v: 15 }, PropMod { sel, prop: Prop::Magic, op: Math::Add, v: 10 }]; }
        let (tier, group) = (ma.tier.min(mb.tier), ma.group);
        let cand = crate::press::Cand { key: law.key, aspect: tp.t.aspect, bind, tier, group, rules: 0, replaces: vec![] };
        let Ok((supersede, retire)) = self.admit(&cand, 999) else { return false };
        let minutes = r.contrib.first().map(|c| c.count / 1200).unwrap_or(0).max(1);
        let mut from: Vec<EntryId> = [la.entry, lb.entry].into_iter().filter(|e| e.0 != 0).collect();
        if let Some(e) = r.omen_entry { from.push(e); }
        law.cause = Cause { kind: la.cause.kind, actor: "you".into(), actor_id: EntityId::PLAYER, line: text::clean(&format!("Two laws you brought about leaned on each other for {}: {} and {}.", book::count(minutes, "minute", "minutes"), la.name, lb.name), limits::LORE_LEN),
            at: r.centroid(lb.cause.at), from, counts: vec![("minutes both were law".into(), minutes)], thing: (reg.exists(bind)).then_some(bind) };
        law.strength = START_STRENGTH;
        self.core.approved.push(Approved { key: law.key, tpl: key, bind, supersede, retire, slot: false, how: How::Weave, tick, from: Some(b), tier, group, aspect: tp.t.aspect });
        self.core.records[i].stage = Stage::Proposed;
        ops.push(Op::ProposeLaw(Box::new(law)));
        true
    }
}
