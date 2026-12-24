//! Magicians who are not the player: villagers with Magic on them (a focus gives it) and creatures with Magic in them.
//! They use the same `resolve` as the player, so they learn, show off and make the same mistakes.
use super::{glyphs::{self, Glyphs}, miscast, tune, Bend, BendOrigin, Caster, CasterKind, Host, MagicState, Mode, NpcCast, Outcome};
use ws_types::*;

pub(super) fn archetype(magic: u8) -> CasterKind { if magic >= 75 { CasterKind::Loremaster } else if magic >= 50 { CasterKind::Adept } else { CasterKind::Hedge } }
pub(super) fn book_size(k: CasterKind) -> usize { match k { CasterKind::Hedge => 3, CasterKind::Adept => 6, CasterKind::Loremaster => 10, CasterKind::Innate => 1, CasterKind::Player => 32 } }
fn start_rank(k: CasterKind) -> u8 { match k { CasterKind::Hedge | CasterKind::Innate => 1, CasterKind::Adept => 3, CasterKind::Loremaster => 5, CasterKind::Player => 0 } }
pub(super) fn rank_unlocks(r: u8) -> &'static str { match r { 1 => "Bolt and Burst spells will answer you.", 2 => "Aura and Wall spells, Bind, Turn, and one modifier.", 3 => "Rain spells, and power up to 80.", 4 => "Kind spells and two modifiers.", _ => "Full power." } }
const VERB_WORD: [&str; 12] = ["Rising", "Sinking", "Lent", "Pinched", "Swapped", "Stubborn", "Come-Hither", "Go-Away", "Wrong-Way", "Nosy", "Knotted", "Loose"];
fn is(e: &EntityInfo, k: Kinds) -> bool { e.kind.0 & k.0 != 0 }
fn spell(name: &str, form: SpellForm, verb: SpellVerb, subject: Prop, power: u8, tags: &[&str]) -> SpellDef {
    let mut d = SpellDef { name: name.into(), form, verb, subject: Some(subject), power, tags: tags.iter().map(|t| Sym::new(t)).collect(), origin: Origin::Magic, ..Default::default() }; glyphs::compile(&mut d); d
}

impl MagicState {
    /// Find the magicians near the player. Cheap: one spatial query every 100 ticks.
    pub(super) fn discover(&mut self, w: &dyn WorldRead) {
        let Some(p) = w.entity(EntityId::PLAYER) else { return }; let tick = w.tick();
        let mut v = std::mem::take(&mut self.scratch); v.clear(); w.near(p.pos, 96.0, 96, &mut v);
        for e in &v {
            if e.id == EntityId::PLAYER { continue; }
            if let Some(c) = self.casters.get_mut(&e.id.0) { c.seen = tick; c.home = BlockPos::from_vec(e.pos); continue; }
            let magic = e.props.get(Prop::Magic);
            let kind = if is(e, Kinds::VILLAGER) && magic >= tune::MAGICIAN_MAGIC { archetype(magic) } else if is(e, Kinds::CREATURE) && magic >= tune::INNATE_MAGIC { CasterKind::Innate } else { continue };
            if self.casters.len() < 96 { self.enroll_npc(w, e, kind); }
        }
        self.scratch = v;
        let day = w.settings().ticks_per_day();
        // creatures are forgotten after a day out of sight; magicians are people and go on with their lives (see `far`)
        self.casters.retain(|id, c| *id == EntityId::PLAYER.0 || c.kind != CasterKind::Innate || tick.saturating_sub(c.seen) < day);
    }
    pub(super) fn enroll_npc(&mut self, w: &dyn WorldRead, e: &EntityInfo, kind: CasterKind) {
        let (reg, tick) = (w.registry(), w.tick()); let rank = start_rank(kind);
        let mut c = Caster { kind, rank, name: self.names.get(&e.id.0).cloned().unwrap_or_else(|| Self::entity_name(w, e)), seen: tick, idle_since: tick, home: BlockPos::from_vec(e.pos), ..Default::default() };
        c.sway = c.sway_max();
        if kind == CasterKind::Innate {
            // one spell, from what the creature is most of
            let top = e.props.top(12).into_iter().map(|x| x.0).find(|p| !matches!(p, Prop::Magic | Prop::Alive | Prop::Size | Prop::Senses | Prop::Smart | Prop::Hunger | Prop::Breeds | Prop::Aging | Prop::Edible)).unwrap_or(Prop::Glow);
            c.book.push(spell(&format!("{} Flare", top.name()), SpellForm::Burst, SpellVerb::Raise, top, 25, &["repel"]));
        } else {
            let mut pool: Vec<SpellDef> = reg.spells.iter().filter(|s| Glyphs::of(s).rank() <= rank && !s.tags.contains(&sym!("counter"))).cloned().collect();
            if pool.is_empty() { pool = vec![spell("Lantern Thought", SpellForm::Self_, SpellVerb::Raise, Prop::Glow, 50, &["need:dark"]), spell("Mend Flesh", SpellForm::Touch, SpellVerb::Raise, Prop::Healing, 50, &["heal"]), spell("Quickroot", SpellForm::Touch, SpellVerb::Raise, Prop::Growth, 50, &["need:crops"]), spell("Dread", SpellForm::Burst, SpellVerb::Raise, Prop::Fearful, 50, &["repel"])]; }
            Rng::new(w.seed(), 0, e.id.0 as u64, 0x4D10).shuffle(&mut pool);
            // a healer's spell and a useful one first, if there are any
            for tag in ["need:", "heal"] { if let Some(i) = pool.iter().position(|s| s.tags.iter().any(|t| t.as_str().starts_with(tag))) { let s = pool.remove(i); pool.insert(0, s); } }
            pool.truncate(book_size(kind));
            for mut s in pool { glyphs::compile(&mut s); c.book.push(s); }
        }
        for s in &c.book { let g = Glyphs::of(s); c.forms |= 1 << g.form as u8; c.verbs |= 1 << g.verb as u16; c.subjects |= 1 << g.subject as u64; c.practised.push(g.hash()); }
        c.forms |= 1 << SpellForm::Touch as u8 | 1 << SpellForm::Self_ as u8; c.verbs |= 1 << SpellVerb::Raise as u16 | 1 << SpellVerb::Lower as u16;
        c.practised.sort_unstable(); c.practised.dedup();
        self.casters.insert(e.id.0, c);
    }
    /// Each magician thinks once per `THINK_EVERY` ticks, staggered by id; creatures with innate magic react within a second of being hurt.
    pub(super) fn think_all(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let tick = w.tick(); let mut due: ArrayVec<u32, 8> = ArrayVec::new(); let mut far: ArrayVec<u32, 8> = ArrayVec::new();
        for (id, c) in &self.casters {
            if c.kind == CasterKind::Player || tick < c.ready || due.is_full() { continue; }
            if c.kind != CasterKind::Innate && tick.saturating_sub(c.seen) > tune::FAR_AFTER { if (tick + *id as u64 * 37).is_multiple_of(tune::FAR_EVERY) && !far.is_full() { far.push(*id); } continue; }
            let turn = if c.kind == CasterKind::Innate { c.threat != 0 && tick.saturating_sub(c.threat) < 100 && (tick + *id as u64).is_multiple_of(20) } else { (tick + *id as u64 * 37).is_multiple_of(tune::THINK_EVERY) };
            if turn { due.push(*id); }
        }
        for id in due { self.think(w, EntityId(id), ops); }
        for id in far { self.far(w, EntityId(id), ops); }
    }
    fn think(&mut self, w: &dyn WorldRead, id: EntityId, ops: &mut Vec<Op>) {
        let Some(me) = w.entity(id) else { return }; let Some(c) = self.casters.get(&id.0) else { return };
        if c.book.is_empty() || me.hp_pct == 0 { return; }
        let (tick, reg, pos) = (w.tick(), w.registry(), BlockPos::from_vec(me.pos)); let mut rng = Rng::new(w.seed(), tick, id.0 as u64, 0x4D11);
        let mut near = std::mem::take(&mut self.scratch); near.clear(); w.near(me.pos, 24.0, 32, &mut near);
        let dist = |e: &EntityInfo| e.pos.distance(me.pos);
        let tagged = |c: &Caster, tag: &str| c.book.iter().position(|s| s.tags.iter().any(|t| t.as_str() == tag) && Glyphs::of(s).cost() <= c.sway + 2);
        // (book index, aimed block, aimed entity, mode, what they say first)
        let mut pick: Option<(usize, BlockPos, EntityId, Mode, &str)> = None;
        let aim_for = |s: &SpellDef, e: &EntityInfo| if s.form == SpellForm::Self_ { (pos, EntityId::NONE) } else { (BlockPos::from_vec(e.pos), e.id) };
        if c.kind == CasterKind::Innate { pick = Some((0, pos, EntityId::NONE, Mode::Innate, "")); }
        // a job somebody is paying for comes before everything else
        let mut job = None;
        if pick.is_none() && let Some(di) = self.open_deal(id) {
            let d = &self.deals[di]; let want = d.want.as_str(); let other = d.target != id;
            let i = c.book.iter().position(|s| (s.key == d.want || s.tags.contains(&d.want)) && Glyphs::of(s).cost() <= c.sway + 2 && (!other || s.form != SpellForm::Self_ || want.starts_with("need:")));
            let t = near.iter().find(|e| e.id == d.target).or_else(|| near.iter().find(|e| e.id == d.client));
            if let (Some(i), Some(e)) = (i, t) && dist(e) <= 24.0 {
                let s = &c.book[i];
                let (at, tid) = if s.form == SpellForm::Self_ || s.form == SpellForm::Burst { (pos, EntityId::NONE) } else if want == "need:crops" { (Self::find_block(w, BlockPos::from_vec(e.pos), 5, |cell, p| p.get(Prop::Growth) >= 1 && cell.level() < 15).unwrap_or(BlockPos::from_vec(e.pos)), EntityId::NONE) } else { aim_for(s, e) };
                job = Some(di); pick = Some((i, at, tid, Mode::Normal, "As agreed."));
            }
        }
        // 1. someone is hurt
        if pick.is_none() && let Some(i) = tagged(c, "heal") && let Some(e) = near.iter().find(|e| is(e, Kinds::VILLAGER.or(Kinds::PLAYER)) && e.hp_pct > 0 && e.hp_pct < 60 && dist(e) <= 8.0 && (e.id != id || c.book[i].form == SpellForm::Self_ || c.book[i].form == SpellForm::Touch)) {
            let (at, t) = aim_for(&c.book[i], e); pick = Some((i, at, t, Mode::Normal, "Hold still.")); }
        // 2. something is attacking
        if pick.is_none() && let Some(i) = tagged(c, "repel") && let Some(e) = near.iter().find(|e| is(e, Kinds::CREATURE) && e.id != id && dist(e) <= (if c.book[i].form == SpellForm::Burst { Glyphs::of(&c.book[i]).radius() as f32 + 0.5 } else { 16.0 }) && (e.goal == GoalKind::Attack || e.props.get(Prop::Aggressive) >= 70) && e.owner.is_none()) {
            let (at, t) = if c.book[i].form == SpellForm::Burst { (pos, EntityId::NONE) } else { aim_for(&c.book[i], e) }; pick = Some((i, at, t, Mode::Normal, "Back. Back, I said.")); }
        // 3. somebody nearby has it coming
        let mut cursed = EntityId::NONE;
        if pick.is_none() && let Some(i) = tagged(c, "curse") && let Some(e) = near.iter().find(|e| e.id != id && is(e, Kinds::LIVING) && dist(e) <= 24.0 && self.grudge(id, e.id) >= tune::GRUDGE) {
            let (at, t) = if c.book[i].form == SpellForm::Burst { (pos, EntityId::NONE) } else { aim_for(&c.book[i], e) };
            if c.book[i].form != SpellForm::Burst || dist(e) <= 3.5 { cursed = e.id; pick = Some((i, at, t, Mode::Normal, "I have not forgotten.")); }
        }
        // strained air: a careful magician waits it out. Healing and defence do not wait.
        let wary = self.strain(pos) >= if c.kind == CasterKind::Hedge { tune::HEDGE_WARY_STRAIN } else { tune::WARY_STRAIN };
        let mut need = false;
        // 3. the village needs something
        if pick.is_none() && !wary && tick.saturating_sub(c.needed) >= tune::NEED_EVERY {
            let night = w.time_of_day() >= 0.5; let weather = w.weather();
            if w.light(pos.up()) <= 4 && let Some(i) = tagged(c, "need:dark") { pick = Some((i, pos, if c.book[i].form == SpellForm::Self_ { EntityId::NONE } else { id }, Mode::Normal, "")); }
            else if weather == WeatherKind::Snow && let Some(i) = tagged(c, "need:cold") && let Some(e) = near.iter().find(|e| is(e, Kinds::VILLAGER.or(Kinds::PLAYER)) && e.id != id && dist(e) <= 6.0) { let (at, t) = aim_for(&c.book[i], e); pick = Some((i, at, t, Mode::Normal, "You look frozen.")); }
            else if let Some(i) = tagged(c, "need:fire") && let Some(at) = Self::find_block(w, pos, 6, |cell, _| cell.has(Flag::Burning)) { pick = Some((i, at, EntityId::NONE, Mode::Normal, "Fire!")); }
            else if !night && rng.below(4) == 0 && let Some(i) = tagged(c, "need:crops") && let Some(at) = Self::find_block(w, pos, 5, |cell, p| p.get(Prop::Growth) >= 1 && cell.level() < 15) { pick = Some((i, at, EntityId::NONE, Mode::Normal, "")); }
            else if !night && weather == WeatherKind::Clear && rng.below(24) == 0 && let Some(i) = tagged(c, "need:dry") { pick = Some((i, pos, EntityId::NONE, Mode::Normal, "The fields want rain.")); }
            need = pick.is_some();
        }
        // 4. somebody is watching
        let audience = near.iter().find(|e| e.id != id && is(e, Kinds::VILLAGER.or(Kinds::PLAYER)) && dist(e) <= 10.0);
        if pick.is_none() && !wary && audience.is_some() && tick.saturating_sub(c.shown) >= tune::SHOW_OFF_EVERY && rng.below(3) == 0 {
            // something that will show: on themself, all around, held in the air, or on a creature that is actually there
            let beast = near.iter().any(|e| e.id != id && is(e, Kinds::CREATURE) && dist(e) <= 4.0);
            let mut showy: ArrayVec<(u16, usize), 32> = (0..c.book.len()).filter(|i| { let s = &c.book[*i]; let g = Glyphs::of(s); g.cost() <= c.sway && !s.tags.iter().any(|t| ["curse", "heal", "counter"].contains(&t.as_str())) && if matches!(s.form, SpellForm::Touch | SpellForm::Bolt) { beast && !g.picky() } else { !matches!(s.form, SpellForm::Kind | SpellForm::Burst) } }).map(|i| (Glyphs::of(&c.book[i]).cost(), i)).take(32).collect();
            showy.sort_unstable_by(|a, b| b.cmp(a)); showy.truncate(3);
            if let Some(&(_, i)) = rng.pick(&showy) { let (at, t) = self.somewhere(w, &c.book[i], id, pos, &near, &mut rng); pick = Some((i, at, t, Mode::ShowOff, ["Watch this.", "You will want to see this.", "Stand back a little. A little more."][rng.below(3) as usize])); }
        }
        // 5. nothing to do, and curious: try a sentence nobody taught them
        let mut made = None;
        if pick.is_none() && !wary && matches!(c.kind, CasterKind::Hedge | CasterKind::Adept) && tick.saturating_sub(c.idle_since) >= tune::IDLE_BEFORE_EXPERIMENT && (c.kind == CasterKind::Hedge || rng.below(4) == 0) {
            // study whatever is closest first
            let studied = near.iter().find(|e| e.id != id && is(e, Kinds::CREATURE) && dist(e) <= 12.0).map(|e| e.props).or_else(|| Self::find_block(w, pos, 3, |_, p| p.top(1).first().is_some_and(|x| x.1 >= 60)).map(|at| *reg.bprops(w.cell(at).block())));
            let mut subjects = c.subjects; if let Some(p) = studied && let Some((top, _)) = p.top(6).into_iter().find(|(q, v)| *v >= 60 && !matches!(q, Prop::Solid | Prop::Opaque | Prop::Alive)) { subjects |= 1 << top as u64; }
            let pick_bit = |bits: u64, n: u32, rng: &mut Rng| -> Option<u8> { let k = bits.count_ones(); if k == 0 { return None; } let mut j = rng.below(k); (0..n as u8).find(|i| bits >> *i & 1 == 1 && { let hit = j == 0; j = j.saturating_sub(1); hit }) };
            let forms: u64 = SpellForm::ALL.iter().filter(|f| c.forms & 1 << **f as u8 != 0 && glyphs::form_info(**f).rank <= c.rank && **f != SpellForm::Kind).fold(0, |a, f| a | 1 << *f as u64);
            let verbs: u64 = SpellVerb::ALL.iter().filter(|v| c.verbs & 1 << **v as u16 != 0 && glyphs::verb_info(**v).rank <= c.rank && **v != SpellVerb::Unbind).fold(0, |a, v| a | 1 << *v as u64);
            if let (Some(f), Some(v), Some(s)) = (pick_bit(forms, 8, &mut rng), pick_bit(verbs, 12, &mut rng), pick_bit(subjects, 63, &mut rng)) && let Some(subject) = Prop::from_index(s) {
                let (mut form, verb) = (SpellForm::ALL[f as usize], SpellVerb::ALL[v as usize]);
                if form == SpellForm::Self_ && matches!(verb, SpellVerb::Give | SpellVerb::Steal | SpellVerb::Call | SpellVerb::Send) { form = SpellForm::Touch; }
                let name = format!("{} {}", VERB_WORD[v as usize % 12], subject.name());
                let d = spell(&name, form, verb, subject, if c.rank >= 1 && rng.below(2) == 0 { 50 } else { 25 }, &[]);
                if Glyphs::of(&d).cost() <= c.sway + 4 && !c.knows_spell(Glyphs::of(&d).hash()) { made = Some(d); }
            }
        }
        let cast = match (&made, pick) {
            (Some(d), _) => { let (at, t) = self.somewhere(w, d, id, pos, &near, &mut rng); Some((d.clone(), at, t, Mode::Experiment, "I have had an idea.")) }
            (None, Some((i, at, t, mode, say))) => Some((c.book[i].clone(), at, t, mode, say)), _ => None,
        };
        self.scratch = near;
        let Some((d, at, target, mode, say)) = cast else { return };
        let who = self.name_of(w, id);
        if !say.is_empty() && mode != Mode::Innate { ops.push(Op::Speech { who: id, text: say.into(), mood: if mode == Mode::Normal { Mood::Content } else { Mood::Joy }, reply: false }); self.note(w, format!("{who}: \"{say}\"")); }
        let mut plan = self.resolve(w, id, &d, at, target, mode);
        if plan.outcome == Outcome::Refused { return; }
        if let Some(c) = self.casters.get_mut(&id.0) { match mode { Mode::ShowOff => c.shown = tick, Mode::Innate => c.threat = 0, _ => {} }; c.needed = if need { tick } else { c.needed }; }
        let landed = !plan.hits.is_empty() || plan.ops.iter().any(|o| matches!(o, Op::ProposeLaw(_)));
        if !cursed.is_none() { self.bump(id, cursed, -40); }
        if let Some(di) = job { let bad = matches!(&plan.outcome, Outcome::Miscast { kind, .. } if *kind >= miscast::MiscastKind::Drift); if (plan.outcome == Outcome::Clean && landed) || bad { self.settle(w, di, &d.name, !bad, &mut plan.ops); } }
        let after = match (mode, &plan.outcome) {
            (Mode::ShowOff, Outcome::Clean) if !landed => Some("It was better in rehearsal."), (Mode::Experiment, Outcome::Clean) if !landed => Some("Hm. Nothing. I will write that down too."),
            (Mode::ShowOff, Outcome::Clean) => Some(["Thank you. No, please, sit down.", "And that is with one hand.", "Tell the others what you saw."][rng.below(3) as usize]),
            (Mode::Experiment, Outcome::Clean) => Some(["That one is going in the book.", "It worked. I am as surprised as you are.", "Nobody saw the first three tries. Good."][rng.below(3) as usize]),
            _ => None,
        };
        if let Some(say) = after { ops.push(Op::Speech { who: id, text: say.into(), mood: Mood::Joy, reply: false }); self.note(w, format!("{who}: \"{say}\"")); }
        ops.append(&mut plan.ops);
        if self.npc_casts.len() >= tune::NPC_QUEUE { self.npc_casts.remove(0); }
        self.npc_casts.push(NpcCast { caster: id, spell: d, at, plan });
    }
    /// A magician nobody is watching still casts. No targets, no rules: only what would be left behind for someone to find.
    /// Strain at home, practice, a held spell as a law, and now and then a lasting mistake with its scar and cause.
    fn far(&mut self, w: &dyn WorldRead, id: EntityId, ops: &mut Vec<Op>) {
        let Some(c) = self.casters.get(&id.0) else { return }; let (tick, set) = (w.tick(), w.settings());
        let mut rng = Rng::new(w.seed(), tick, id.0 as u64, 0x4D20);
        if c.book.is_empty() || rng.below(3) != 0 { return; }
        let (home, who, rank) = (c.home, if c.name.is_empty() { "A magician".to_string() } else { c.name.clone() }, c.rank); let strain = self.strain(home);
        if strain >= if c.kind == CasterKind::Hedge { tune::HEDGE_WARY_STRAIN } else { tune::WARY_STRAIN } { return; }
        let trying = c.kind == CasterKind::Hedge && rng.below(3) == 0;
        let d = c.book[rng.below(c.book.len() as u32) as usize].clone(); let g = Glyphs::of(&d); let cost = g.cost();
        let base = 4 * g.count() as i32 + strain as i32 / 2 + if trying { tune::EXPERIMENT } else { 0 } - 6 * rank as i32 - c.focus as i32;
        let miss = if set.rules.magicians { (base.clamp(1, 90) as u32 * super::wild_pct(w) / 100).min(100) } else { 0 };
        let (roll, d100, pick) = (rng.below(100), rng.below(100) + 1, rng.below(1000)); let miscast = roll < miss;
        let cell = self.cells.entry(super::cell_of(home)).or_default(); cell.strain = (cell.strain as u16 + cost.div_ceil(2) + if miscast { 5 } else { 0 }).min(100) as u8;
        if let Some(c) = self.casters.get_mut(&id.0) { c.casts += 1; c.idle_since = tick; if miscast { c.miscasts += 1; } }
        self.stats.casts += 1; self.stats.far += 1; if miscast { self.stats.miscasts += 1; } else { self.stats.clean += 1; }
        ops.push(Op::Emit(Box::new(Event { tick, pos: home, actor: id, kind: EventKind::Cast { spell: d.key, clean: !miscast } })));
        if !miscast {
            if !g.persistent() { return; } // an instant spell out of sight leaves only the strain
            let (radius, dur, effect) = (g.radius().max(2), g.dur() as u64, glyphs::effect_words(&g, g.power));
            let b = Bend { key: self.next_key(), law: None, slot: 0, owner: id, owner_name: who.clone(), owner_rank: rank, spell: d.clone(), hash: g.hash(), center: home, radius, power: g.power, born: tick, proposed: tick, expires: tick + dur, origin: BendOrigin::Cast, host: Host::Any, every: 40,
                scar: None, locked: false, suspended: None, name: text::clean(&format!("{} {}", super::whose(&who), d.name), limits::NAME_LEN), text: format!("Within {radius} m of where it was cast: {effect}. It fades in {}.", super::span(dur)),
                cause: Cause { kind: CauseKind::Magic, actor: who.clone(), actor_id: id, line: format!("{who} cast {} at home while nobody was looking. The risk was {miss}%.", d.name), at: home, from: vec![], counts: vec![("risk %".into(), miss)], thing: Some(Thing::spell(d.key)) } };
            let text = b.text.clone();
            if self.install(w, b, ops) { self.note(w, format!("Far off, {who} cast {}. {text}", d.name)); }
            return;
        }
        let sev = miscast::severity(d100, strain, g.power, 0, super::magic_pct(w), super::wild_pct(w)); let (_, row) = miscast::variant(sev, pick);
        ops.push(Op::Emit(Box::new(Event { tick, pos: home, actor: id, kind: EventKind::Miscast { spell: d.key, severity: sev.min(100) } })));
        if !row.lasting { self.note(w, format!("Far off, {} {} went wrong (severity {sev}). Nobody was there to say how.", super::whose(&who), d.name)); return; }
        let m = miscast::Mishap { caster: id, who: &who, rank, spell: &d, g, power: g.power, at: home, host: Host::Any, kind_words: "everything living", target_words: "something at home", miss: miss as u8, sev, strain, witnesses: 0 };
        match self.lasting(w, row, &m, ops) { Some((name, text)) => self.note(w, format!("Far off, {who} miscast {}. Nobody you know saw it. It is now a law, \"{name}\". {text}", d.name)), None => self.note(w, format!("Far off, {} {} went badly wrong, and the world would not hold it.", super::whose(&who), d.name)) }
    }
    /// Something harmless to aim a showy or untried spell at: self, the nearest creature, or the ground in front.
    fn somewhere(&self, w: &dyn WorldRead, s: &SpellDef, id: EntityId, pos: BlockPos, near: &[EntityInfo], rng: &mut Rng) -> (BlockPos, EntityId) {
        let f = glyphs::form_info(s.form);
        if s.form == SpellForm::Self_ || s.form == SpellForm::Burst { return (pos, EntityId::NONE); }
        let ground = { let (x, z) = (pos.x + rng.range(-2, 2), pos.z + rng.range(-2, 2)); BlockPos::new(x, w.surface_y(x, z).map_or(pos.y - 1, |y| y - 1), z) };
        if f.persistent && s.form != SpellForm::Kind { return (ground.up(), EntityId::NONE); }
        let me = pos.center();
        // nothing in reach: a touch spell gets tried on the magician's own hand
        match near.iter().find(|e| e.id != id && is(e, Kinds::CREATURE) && e.pos.distance(me) <= (f.range as f32).max(4.0)) { Some(e) => (BlockPos::from_vec(e.pos), e.id), None if s.form == SpellForm::Touch => (pos, id), None => (ground, EntityId::NONE) }
    }
    /// Nearest block within `r` that passes the test. Called only when a magician thinks.
    fn find_block(w: &dyn WorldRead, c: BlockPos, r: i32, test: impl Fn(Cell, &Props) -> bool) -> Option<BlockPos> {
        let reg = w.registry(); let mut best: Option<(i64, BlockPos)> = None;
        for dy in -2..=2 { for dz in -r..=r { for dx in -r..=r {
            let p = c.offset(dx, dy, dz); let cell = w.cell(p); if cell.is_air() { continue; }
            let d = c.dist2(p); if best.is_none_or(|b| d < b.0) && test(cell, reg.bprops(cell.block())) { best = Some((d, p)); }
        } } }
        best.map(|b| b.1)
    }
}
