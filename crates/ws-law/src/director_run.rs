//! Event lifecycle: Seeded -> Omen(1..n) -> Active -> Aftermath -> Recorded, with the side exits Averted and Faded.
//! Also feuds, counter-deeds, and every effect a template can ask for. Effects pass the rails before they become Ops.
use super::compose;
use super::defs::*;
use super::grammar::{self, Slots};
use super::rails::{self, allow, Intent, Verdict};
use super::{flat2, omen_need, wildness, Bindings, DPhase, Director, EventInstance, Feud, FeudStage, Made, Outcome, Past, Stage, Thread, BEAT, ENTITY};
use ws_types::*;

const DIRS: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
const FADE_AFTER: u64 = 12_000;
const FEUD_STEP: u64 = 3600;

fn tone_mood(t: Tone) -> Mood { match t { Tone::Grim => Mood::Fear, Tone::Warm => Mood::Joy, Tone::Wild => Mood::Awe, _ => Mood::Curiosity } }
fn tone_cue(t: Tone) -> (Sym, Sym, u32) { match t { Tone::Grim => (sym!("dust"), sym!("shiver"), 0x8A8378), Tone::Warm => (sym!("glow_motes"), sym!("chirp"), 0xF0C674), Tone::Wild => (sym!("spark"), sym!("ripple"), 0x9A7FD1), _ => (sym!("leaves"), sym!("wind"), 0x9DB27C) } }
fn confesses(words: &str) -> bool {
    let has = |n: &str| words.as_bytes().windows(n.len()).any(|w| w.eq_ignore_ascii_case(n.as_bytes()));
    ["sorry", "i took", "it was me", "my fault", "i did it", "forgive", "i confess"].iter().any(|n| has(n))
}
/// ws-law reads strength 60 as "as authored"; an event at full scale proposes exactly that.
fn strength(scale: u8) -> u8 { (scale as u32 * 60 / 100).clamp(1, 100) as u8 }
/// Cut at a word, never leaving a trailing space.
fn clip(mut s: String, max: usize) -> String { if s.chars().count() > max { let cut = s.char_indices().nth(max).map(|(i, _)| i).unwrap_or(s.len()); s.truncate(cut); if let Some(i) = s.rfind(' ') && i > max / 2 { s.truncate(i); } } while s.ends_with([' ', ',', ':', ';']) { s.pop(); } s }
/// Titles may run to three times a name's length in the book: an omen is a sentence.
const TITLE: usize = limits::NAME_LEN * 3;

impl Director {
    // ---------- beat 60: advance every live event ----------
    pub(super) fn beat_advance(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let tick = w.tick(); let mut i = 0;
        // A kind whose law was thrown back stops breeding and spreading; what lives, lives out its days.
        for key in self.retire.drain(..) { ops.push(Op::Retire(Thing::creature(key))); }
        while i < self.instances.len() {
            let mut inst = std::mem::take(&mut self.instances[i]);
            if self.advance(&mut inst, w, ops, tick) { self.instances[i] = inst; i += 1; } else { if self.pending == inst.id { self.pending = 0; } self.instances.remove(i); }
        }
    }
    fn inst_ctx<'a>(&self, w: &'a dyn WorldRead, inst: &EventInstance, t: &EventTemplate) -> rails::Ctx<'a> {
        let mut c = self.ctx(w, t.kind, t.tier, t.is_harmful(), inst.warned_ticks, inst.base_named, inst.faded);
        c.base_cap_pct = if w.settings().mode == GameMode::Creative { 0 } else { persona(inst.persona).base_dmg }; c
    }
    fn say(&self, w: &dyn WorldRead, symbol: &str, inst: &EventInstance, t: &EventTemplate, s: &Slots) -> String { grammar::render(library(), symbol, w.seed(), inst.id, t.tone, s) }

    /// False = the instance is finished (or cancelled) and leaves the list.
    fn advance(&mut self, inst: &mut EventInstance, w: &dyn WorldRead, ops: &mut Vec<Op>, tick: u64) -> bool {
        let lib = library(); let Some(t) = lib.template(inst.template) else { return false }; let p = persona(inst.persona);
        match inst.stage {
            Stage::Seeded => {
                if t.omens.is_empty() { return self.activate(inst, t, w, ops, tick); }
                inst.stage = Stage::Omen; inst.omen = 0; inst.stage_start = tick; inst.delivered = false; inst.last_near = tick; inst.quiet_from = tick; self.averting = true; true
            }
            Stage::Omen => {
                if tick < inst.hold { return true; }
                if let Some(Avert::Deed(kind, _, n, _)) = &t.avert {
                    match kind { AvertKind::Quiet => inst.avert = tick.saturating_sub(inst.quiet_from) as u32, AvertKind::Attend if self.probe.ok && flat2(self.probe.pos, inst.bind.at) <= 256 => inst.avert += BEAT as u32, _ => {} }
                    if inst.avert >= *n { self.averted(inst, t, w, ops, tick); return false; }
                }
                let Some(&(ch, sym)) = t.omens.get(inst.omen as usize) else { return self.activate(inst, t, w, ops, tick) };
                let need = omen_need(t, &p); let stage_len = (need as u64 / t.omens.len() as u64).max(200);
                if self.omen_cue(inst, t, ch, sym, stage_len as u32, w, ops, tick) { inst.warned_ticks = inst.warned_ticks.saturating_add(BEAT as u32); inst.last_near = tick; }
                if tick.saturating_sub(inst.stage_start) < stage_len || !inst.delivered { return true; }
                if (inst.omen as usize) + 1 < t.omens.len() { inst.omen += 1; inst.stage_start = tick; inst.delivered = false; return true; }
                // All omens shown. Enough of them seen? Otherwise it lingers, and fades if the player never comes.
                let faded = tick.saturating_sub(inst.last_near) >= FADE_AFTER;
                if inst.warned_ticks < need && !faded { return true; }
                inst.ready = true;
                if faded { inst.faded = true; inst.scale = 25; }
                else if t.needs_peak() && !(self.phase == DPhase::Peak && self.peak_event == 0 && self.tension <= p.peak) { return true; }
                match allow(&Intent::Activate, &self.inst_ctx(w, inst, t)) { Verdict::Deny("grace") => return true, Verdict::Deny(_) => return false, _ => {} }
                // Mercy: the player is already in trouble.
                if t.is_harmful() && !faded && self.tension >= p.peak.saturating_add(15) { if inst.postponed < 3 { inst.postponed += 1; inst.hold = tick + 600; return true; } inst.scale = inst.scale.min(50); }
                self.activate(inst, t, w, ops, tick)
            }
            Stage::Active => {
                if inst.founders > 0 && inst.tries < 20 { self.spawn_founders(inst, t, w, ops, tick); }
                if tick.saturating_sub(inst.stage_start) >= t.active_ticks() && (inst.founders == 0 || inst.tries >= 20) { inst.stage = Stage::Aftermath; inst.stage_start = tick; }
                true
            }
            Stage::Aftermath => {
                for e in &t.aftermath { self.effect(inst, t, e, w, ops, tick); }
                self.finish(inst, t, if inst.faded { Outcome::Faded } else { Outcome::Recorded }, tick); false
            }
        }
    }

    /// Show the current omen. True when the player could perceive it this beat: within 48 m of its cue.
    /// A line in words (spoken, or a rumour in the book) is credited once, when it is delivered, for the length of its stage.
    fn omen_cue(&mut self, inst: &mut EventInstance, t: &EventTemplate, ch: OmenCh, sym: Sym, stage_len: u32, w: &dyn WorldRead, ops: &mut Vec<Op>, tick: u64) -> bool {
        let at = inst.bind.at; let player = self.probe.pos; let near = self.probe.ok && flat2(at, player) <= 48 * 48;
        // Harm has to be sought out to be seen coming. Kinder things come to the edge of view.
        let cue = if !near && !t.is_harmful() && self.probe.ok { let (dx, dz) = DIRS[inst.id as usize % 8]; let (x, z) = (player.x + dx * 14, player.z + dz * 14); BlockPos::new(x, w.surface_y(x, z).unwrap_or(player.y), z) } else { at };
        let seen = near || (!t.is_harmful() && self.probe.ok);
        if !inst.delivered {
            let mut how = ch;
            // A spoken warning needs a speaker nearby; after a minute it travels as a rumour instead.
            if ch == OmenCh::Villager && self.probe.near_n == 0 { if tick.saturating_sub(inst.stage_start) < 1200 { return false; } how = OmenCh::Rumour; }
            let words = matches!(how, OmenCh::Villager | OmenCh::Rumour);
            let slots = self.slots(w, &inst.bind, &inst.name, "");
            let mut line = self.say(w, sym.as_str(), inst, t, &slots);
            if words && t.is_harmful() && !inst.base_named && w.bases().iter().any(|b| flat2(b.0, at) <= 96 * 96) { line = clip(format!("{line} {}", self.say(w, "warn.base", inst, t, &slots)), limits::LORE_LEN); inst.base_named = true; }
            match how {
                OmenCh::Villager => ops.push(Op::Speech { who: self.probe.near_v[0], text: line.clone(), mood: tone_mood(t.tone), reply: false }),
                OmenCh::Sky => ops.push(Op::Weather { kind: match t.tone { Tone::Grim => WeatherKind::Cloudy, Tone::Wild => WeatherKind::Fog, _ => WeatherKind::Clear }, ticks: 600 }),
                _ => {}
            }
            ops.push(Op::Emit(Box::new(Event { tick, pos: cue, actor: EntityId::NONE, kind: EventKind::Omen { text: line.clone() } })));
            let title = self.say(w, match how { OmenCh::Villager => "t.said", OmenCh::Rumour if t.is_harmful() => "t.warning", OmenCh::Rumour => "t.rumour", _ => "t.omen" }, inst, t, &slots);
            self.record(ops, inst.id, false, HistoryEntry { tick, kind: if words { EntryKind::Rumor } else { EntryKind::Omen }, title, text: line, cause: inst.cause.clone(), weight: if words { 20 } else { 10 }, ..Default::default() });
            inst.delivered = true;
            if words { inst.words += 1; inst.warned_ticks = inst.warned_ticks.saturating_add(stage_len); inst.last_near = tick; }
        }
        let beat = tick / BEAT;
        match ch {
            OmenCh::Ambient => { if beat.is_multiple_of(3) && w.loaded(cue) { let (fx, sound, color) = tone_cue(t.tone); ops.push(Op::Fx { at: cue.up(), fx, color, sound }); } seen }
            OmenCh::Creatures => {
                if beat.is_multiple_of(6) && w.loaded(cue) {
                    self.scratch.clear(); w.near(cue.center(), 24.0, 6, &mut self.scratch);
                    let goal = if matches!(t.tone, Tone::Grim | Tone::Wild) { GoalKind::Flee } else { GoalKind::Gather };
                    for e in self.scratch.iter().filter(|e| e.kind == Kinds::CREATURE) { ops.push(Op::Goal { who: e.id, goal, target: EntityId::NONE, at: cue, ticks: 200, speed_pct: 120 }); }
                }
                seen
            }
            OmenCh::Sky => seen || (self.probe.ok && flat2(at, player) <= 192 * 192),
            // Already credited when delivered; standing at the place still counts.
            OmenCh::Villager | OmenCh::Rumour => near,
        }
    }

    /// The event happens: effects through the rails, then the entry in the book with its cause.
    fn activate(&mut self, inst: &mut EventInstance, t: &EventTemplate, w: &dyn WorldRead, ops: &mut Vec<Op>, tick: u64) -> bool {
        inst.stage = Stage::Active; inst.stage_start = tick; inst.step = 0; inst.tries = 0; inst.ready = true;
        for e in &t.effects { if !self.effect(inst, t, e, w, ops, tick) { return false; } }
        let slots = self.slots(w, &inst.bind, &inst.name, "");
        let title = clip(self.say(w, &format!("t.{}", t.id), inst, t, &slots), TITLE); let text = self.say(w, &format!("x.{}", t.id), inst, t, &slots);
        inst.title = title.clone();
        let weight = if inst.faded { TIER_WEIGHT[t.tier.ix()] / 2 } else { TIER_WEIGHT[t.tier.ix()] };
        self.record(ops, inst.id, true, HistoryEntry { tick, kind: t.kind.entry(), title, text, cause: inst.cause.clone(), believed: inst.believed.take(), weight, ..Default::default() });
        self.boredom = 0; self.last_entry_tick = tick; self.any_story = true;
        if t.needs_peak() { self.peak_event = inst.id; if self.pending == inst.id { self.pending = 0; } }
        if t.tier >= EvTier::T { self.any_turn = true; if t.is_harmful() { self.harm_last = Some(tick); } }
        if t.kind != EvKind::Legend { self.thread_join(inst.id, &inst.bind, inst.law_key, inst.made, tick); }
        true
    }
    fn thread_join(&mut self, id: u32, b: &Bindings, law_key: Sym, made: Sym, tick: u64) {
        let i = match self.joins_thread(b) { Some(i) => i, None => {
            if self.threads.is_full() { let cold = self.threads.iter().enumerate().min_by_key(|(_, t)| (t.heat, t.last_tick)).map(|(i, _)| i).unwrap_or(0); self.threads.remove(cold); }
            self.threads.push(Thread { species: b.species, place: b.place, has_place: b.has_place, a: b.a, law_key, ..Default::default() }); self.threads.len() - 1 } };
        let th = &mut self.threads[i];
        if th.events.is_full() { th.events.remove(0); } th.events.push(id); th.heat = th.heat.saturating_add(20).min(100); th.last_tick = tick;
        // A thread follows the newest kind it produced, so the next event can be about the sprites, not the trees.
        if made.is_some() { th.species = made; } else if th.species.is_none() { th.species = b.species; }
        if !th.has_place && b.has_place { th.has_place = true; th.place = b.place; }
        if th.a.is_none() { th.a = b.a; }
        if th.law_key.is_none() { th.law_key = law_key; }
    }
    fn finish(&mut self, inst: &mut EventInstance, t: &EventTemplate, outcome: Outcome, tick: u64) {
        let mut tags: ArrayVec<Sym, 8> = t.tags.iter().copied().take(5).collect(); tags.push(t.kind.tag());
        tags.push(match outcome { Outcome::Recorded => sym!("recorded"), Outcome::Averted => sym!("averted"), Outcome::Faded => sym!("faded") });
        if outcome == Outcome::Averted && t.kind == EvKind::Disaster { tags.push(sym!("averted_disaster")); }
        let count = inst.cause.counts.first().map(|c| c.1).unwrap_or(inst.bind.count); if count >= super::BIG { let _ = tags.try_push(sym!("big")); }
        if self.peak_event == inst.id { self.peak_done = true; }
        let mut bind = inst.bind; if inst.made.is_some() { bind.other = bind.species; bind.species = inst.made; }
        self.push_past(Past { id: inst.id, template: t.id, kind: t.kind, tier: t.tier, outcome, tick, entry: inst.main, bind, law_key: inst.law_key, law: inst.law, made: inst.made, title: std::mem::take(&mut inst.title), tags, reverted: inst.reverted, harmful: t.is_harmful(), missed: outcome == Outcome::Faded, count, bind_key: inst.bind_key, foreign: false });
    }
    /// A counter-deed landed in time. It still goes in the book, and it earns a tale.
    fn averted(&mut self, inst: &mut EventInstance, t: &EventTemplate, w: &dyn WorldRead, ops: &mut Vec<Op>, tick: u64) {
        let mut slots = self.slots(w, &inst.bind, &inst.name, "");
        // What was turned aside has no new name yet: `ta.<id>` names it, else the event's own title.
        let named = format!("ta.{}", t.id);
        let name = self.say(w, &if library().has(&named) { named } else { format!("t.{}", t.id) }, inst, t, &slots); slots.event = name.clone();
        let title = clip(self.say(w, "t.averted", inst, t, &slots), TITLE); let text = self.say(w, &format!("av.{}", t.id), inst, t, &slots);
        self.record(ops, inst.id, true, HistoryEntry { tick, kind: t.kind.entry(), title, text, cause: inst.cause.clone(), weight: TIER_WEIGHT[t.tier.ix()] / 2 + 10, ..Default::default() });
        ops.push(Op::Fx { at: self.probe.pos.up(), fx: sym!("stars"), color: 0xF0C674, sound: sym!("forming_end") });
        // Keeping still is not heroism: only a deed done earns the tale and the stone.
        let active = !matches!(t.avert, Some(Avert::Deed(AvertKind::Quiet | AvertKind::Attend, ..)));
        if active { self.deeds.mark(sym!("averted"), t.id, inst.bind.at, 1, tick); if t.kind == EvKind::Disaster { self.deeds.mark(sym!("averted_disaster"), t.id, inst.bind.at, 1, tick); } }
        inst.title = name; self.boredom = 0; self.last_entry_tick = tick; self.any_story = true;
        self.thread_join(inst.id, &inst.bind, Sym::NONE, Sym::NONE, tick);
        self.finish(inst, t, Outcome::Averted, tick);
        if active { self.queue_legend(sym!("le_tall_tale"), inst.id, tick); } else if let Some(p) = self.past.last_mut() { p.tags.retain(|x| *x != sym!("averted_disaster")); }
    }

    /// Free ground around a spot: loaded, outside every base, at least `min_player` metres from the player.
    fn find_site(&self, w: &dyn WorldRead, around: BlockPos, min_player: i64, rings: &[i32], salt: u32) -> Option<BlockPos> {
        let ok = |x: i32, z: i32| { let p = BlockPos::new(x, w.surface_y(x, z)?, z); (flat2(p, self.probe.pos) >= min_player * min_player && rails::in_base(w.bases(), p, 4).is_none()).then_some(p) };
        for (centre, rs) in [(around, rings), (self.probe.pos, &[min_player as i32 + 8, min_player as i32 + 24][..])] {
            for r in rs { for k in 0..8 { let (dx, dz) = DIRS[(k + salt as usize) % 8]; if let Some(p) = ok(centre.x + dx * r, centre.z + dz * r) { return Some(p); }
            if *r == 0 { break; } } }
        }
        None
    }
    fn spawn_founders(&mut self, inst: &mut EventInstance, t: &EventTemplate, w: &dyn WorldRead, ops: &mut Vec<Op>, tick: u64) {
        inst.tries += 1;
        if !w.registry().species_ix.contains_key(&inst.made) { return; }
        let Some(site) = self.find_site(w, inst.site, rails::SPAWN_FAR, &[0, 20, 40, 64], inst.id + inst.tries as u32) else { return };
        if !allow(&Intent::Spawn { at: site, have: w.count_species(inst.made), n: inst.founders }, &self.inst_ctx(w, inst, t)).ok() { return; }
        ops.push(Op::Forming { at: site, kind: ThingKind::Creature, ticks: 60, color: w.registry().species(inst.made).map(|d| d.look.base).unwrap_or(0xFFFFFF) });
        let mut left = inst.founders; while left > 0 { let n = left.min(limits::SPAWN_COUNT); ops.push(Op::Spawn { species: inst.made, at: site, count: n, r: 6 }); left -= n; }
        inst.founders = 0; inst.site = site; if let Some(m) = self.made.iter_mut().find(|m| m.key == inst.made) { m.at = site; }
        let _ = tick;
    }

    /// Propose a law from the Director's library, bound to this event. Temp laws expire; harmful ones are spheres clipped at base edges.
    fn propose(&mut self, inst: &mut EventInstance, t: &EventTemplate, key: Sym, site: Site, ticks: Option<u32>, budget: u16, w: &dyn WorldRead, ops: &mut Vec<Op>, tick: u64) -> bool {
        let lib = library(); let Some(src) = lib.law(key) else { return false }; let ctx = self.inst_ctx(w, inst, t); let b = inst.bind;
        if !allow(if ticks.is_some() { &Intent::TempLaw } else { &Intent::Law }, &ctx).ok() { return false; }
        let mut scope = match site { Site::Region(_) if b.has_place => LawScope::Region(b.place), Site::Sphere(_, r) => LawScope::Sphere { center: if inst.site != BlockPos::default() { inst.site } else { b.at }, r }, _ => LawScope::World };
        if t.is_harmful() {
            let r = if let Site::Sphere(_, r) = site { r } else { 64 };
            let Some((center, r)) = harm_sphere(allow(&Intent::Harm { at: b.at, r }, &ctx), b.at, r) else { return false }; scope = LawScope::Sphere { center, r };
        }
        let mut l = src.clone(); l.id = LawId(0); l.scope = scope; l.status = LawStatus::Active; l.born = tick; l.expires = ticks.map(|n| tick + n.min(rails::TEMP_TICKS) as u64); l.strength = strength(inst.scale); l.cause = inst.cause.clone();
        for tag in [Some(sym!("director")), ticks.map(|_| sym!("temp"))].into_iter().flatten() { if !l.tags.contains(&tag) { l.tags.push(tag); } }
        if ticks.is_none() { l.key = if inst.made.is_some() { compose::key2(key, inst.made.as_str()) } else { compose::key2(key, &inst.id.to_string()) }; }
        if inst.made.is_some() && ticks.is_none() {
            // What the kind does by itself is already in its definition; the law keeps the rest and a small share of its breeding.
            let bind = Sym::new(BIND); l.rules.retain(|x| x.host.id != bind); l.mods.retain(|m| m.sel.id != bind);
            l.mods.push(PropMod { sel: Sel { kinds: Kinds::CREATURE, id: inst.made, ..Default::default() }, prop: Prop::Breeds, op: Math::Add, v: 5 });
        }
        let (a, b2) = if inst.made.is_some() { (inst.made, b.species) } else if b.species.is_some() { (b.species, b.other) } else if b.thing.key.is_some() { (b.thing.key, b.other) } else { (b.belief, b.other) };
        compose::bind_law(&mut l, a, b2);
        if budget > 0 { let cap = (budget as u32 * inst.scale as u32 / 800).clamp(1, limits::BUDGET_CAP as u32) as u8; for r in &mut l.rules { r.rule.budget.cap = cap; } }
        let slots = self.slots(w, &b, &inst.name, "");
        l.name = clip(grammar::cap(&grammar::fill_text(lib, &l.name, w.seed(), inst.id, t.tone, &slots)), limits::NAME_LEN); l.text = grammar::cap(&grammar::fill_text(lib, &l.text, w.seed(), inst.id, t.tone, &slots));
        if validate::law(&mut l, w.registry()).is_err() { return false; }
        inst.law_key = l.key; inst.law = None; if ticks.is_some() { self.proposed_now += 1; }
        ops.push(Op::ProposeLaw(Box::new(l))); true
    }

    /// One effect of a template. False = the event cannot happen at all (only for the effects an event is made of).
    fn effect(&mut self, inst: &mut EventInstance, t: &EventTemplate, e: &EffectDef, w: &dyn WorldRead, ops: &mut Vec<Op>, tick: u64) -> bool {
        let lib = library(); let reg = w.registry(); let b = inst.bind; let seed = w.seed();
        match e {
            EffectDef::TempLaw { law, site, ticks, budget } => { self.propose(inst, t, *law, *site, Some(*ticks), *budget, w, ops, tick); }
            EffectDef::ProposeLaw { law, site } => {
                // The settlers' doing, not the player's: it is felt for a while and leaves no law.
                if self.before_you(&b) { if w.laws().iter().any(|l| l.expires.is_none() && !matches!(l.cause.kind, CauseKind::Origin | CauseKind::Setting)) { self.propose(inst, t, *law, *site, Some(rails::TEMP_TICKS), 0, w, ops, tick); } return true; }
                let ok = self.propose(inst, t, *law, *site, None, 0, w, ops, tick);
                // A lasting law waits its turn in the world's shared queue (ws-law's governor). So that the event is felt
                // when it happens, a passing copy of the same body runs at once. In the classic valley nothing may look like a law
                // before the first one lands at the first sunset, so an early event keeps its copy back.
                let early = w.settings().classic_valley && !w.laws().iter().any(|l| l.expires.is_none() && !matches!(l.cause.kind, CauseKind::Origin | CauseKind::Setting));
                if ok && !early && !t.is_harmful() { let key = inst.law_key; self.propose(inst, t, *law, *site, Some(rails::TEMP_TICKS), 0, w, ops, tick); inst.law_key = key; }
            }
            EffectDef::SpawnSpecies { recipe } => {
                let Some(r) = lib.recipe(*recipe) else { return false };
                if !allow(&Intent::Species, &self.inst_ctx(w, inst, t)).ok() { return false; }
                let pk = match r.parent { ParentSel::Bound if reg.species_ix.contains_key(&b.species) => b.species, ParentSel::Local if reg.species_ix.contains_key(&b.other) => b.other, _ => r.fallback };
                let Some(parent) = reg.species(pk) else { return false };
                let donor = match r.donor { Donor::None => None, Donor::Biome => reg.biome(w.biome(b.at.x, b.at.z)).and_then(|bd| reg.block_by_key(bd.surface)).map(|d| d.props), Donor::Creation => (b.thing.key.is_some() && reg.exists(b.thing)).then(|| reg.props(b.thing)) };
                let mut n = compose::species(lib, reg, r, parent, donor, r.channel, wildness(w.settings()), seed, inst.id);
                inst.bind.species = pk; inst.name = n.def.name.to_lowercase(); inst.made = n.def.key;
                let slots = self.slots(w, &inst.bind, &inst.name, ""); let by_recipe = format!("lore.{}", r.key);
                n.def.lore = self.say(w, if lib.has(&by_recipe) { &by_recipe } else { "lore.species" }, inst, t, &slots);
                // The kind carries its own breeding and habits (the parts of its law that are about itself), so it lives
                // whether or not the law has had its turn. The law is the handle History can revert: that retires the kind.
                if let Some(law) = lib.law(r.law) {
                    let bind = Sym::new(BIND); let mut own = law.clone(); own.rules.retain(|x| x.host.id == bind);
                    for m in law.mods.iter().filter(|m| m.sel.id == bind) { n.def.props.apply(m.prop, m.op, m.v); }
                    compose::bind_law(&mut own, n.def.key, pk);
                    for x in own.rules { if n.def.rules.len() < limits::RULES_PER_DEF { n.def.rules.push(x.rule); } }
                }
                let mut c = Creation::Species(n.def); if validate::creation(&mut c, reg).is_err() { return false; }
                inst.founders = 4 + Rng::new(seed, tick, ENTITY, inst.id as u64).below(3) as u8;
                inst.site = match r.founders { Near::Place => b.at, Near::Player => self.probe.pos, Near::Base => w.bases().iter().min_by_key(|x| flat2(x.0, self.probe.pos)).map(|x| x.0).unwrap_or(b.at), Near::Villagers => self.deeds.people.iter().min_by_key(|p| (flat2(p.at, self.probe.pos), p.id)).map(|p| p.at).unwrap_or(b.at) };
                ops.push(Op::Register(Box::new(c))); self.species_made += 1; self.last_species = Some(tick);
                self.propose(inst, t, r.law, Site::World, None, 0, w, ops, tick);
                if self.made.is_full() { let i = self.made.iter().position(|m| m.reverted).unwrap_or(0); self.made.remove(i); }
                self.made.push(Made { key: inst.made, parent: pk, law_key: inst.law_key, law: None, born: tick, reverted: false, at: inst.site, event: inst.id });
            }
            EffectDef::SpawnGroup { slot, count } => {
                let sp = if slot.as_str() == "other" { b.other } else { b.species };
                if reg.species_ix.contains_key(&sp) && let Some(site) = self.find_site(w, b.at, rails::SPAWN_FAR, &[0, 20, 40, 64], inst.id) && allow(&Intent::Spawn { at: site, have: w.count_species(sp), n: *count }, &self.inst_ctx(w, inst, t)).ok() {
                    let mut left = *count; while left > 0 { let n = left.min(limits::SPAWN_COUNT); ops.push(Op::Spawn { species: sp, at: site, count: n, r: 6 }); left -= n; } inst.site = site;
                }
            }
            EffectDef::StartFeud => {
                let war = b.a.is_none() || b.b.is_none();
                if (war && (b.species.is_none() || b.other.is_none())) || self.feuds.is_full() { return false; }
                self.feuds.push(Feud { id: inst.id, template: t.id, a: if war { EntityId::NONE } else { b.a }, b: if war { EntityId::NONE } else { b.b }, sa: if war { b.species } else { Sym::NONE }, sb: if war { b.other } else { Sym::NONE }, stage: FeudStage::Slight, cause: inst.cause.clone(), started: tick, last_step: tick, at: b.at, thing: if b.thing.key.is_none() && !war && b.species.is_some() { Thing::creature(b.species) } else { b.thing }, ..Default::default() });
                if !war { ops.push(Op::SetMood { who: b.b, mood: Mood::Anger, strength: 40 }); ops.push(Op::Emit(Box::new(Event { tick, pos: b.at, actor: b.b, kind: EventKind::SignalFired { signal: sym!("feud_slight") } }))); }
            }
            EffectDef::SetGrudge { v } => { if let Some(p) = self.deeds.people.iter_mut().find(|p| p.id == b.b) { p.grudge = p.grudge.max(*v); }
            if !b.b.is_none() { ops.push(Op::SetMood { who: b.b, mood: Mood::Anger, strength: *v }); } }
            EffectDef::SeedBelief { text, distort } => {
                let mut s = self.slots(w, &b, &inst.name, "");
                match distort { Distort::CountX3 => s.count = s.count.max(1) * 3, Distort::WrongCause => s.actor = grammar::word(lib, "wrong.cause", seed, inst.id as u64, t.tone, &s), Distort::SwapActor => { std::mem::swap(&mut s.actor, &mut s.victim); if s.actor.is_empty() { s.actor = "a stranger".into(); } } _ => {} }
                // A tale is told in the words that fit what it is about: `<symbol>.<template of the event>`, then `<symbol>.<kind>`.
                let about = self.past.iter().find(|p| p.id == b.past && b.past != 0).map(|p| (p.template, if p.foreign { "law" } else { p.kind.name() }));
                let symbol = match about { Some((tpl, _)) if lib.has(&format!("{text}.{tpl}")) => format!("{text}.{tpl}"), Some((_, kind)) if lib.has(&format!("{text}.{}", kind.to_ascii_lowercase())) => format!("{text}.{}", kind.to_ascii_lowercase()), _ => text.to_string() };
                let mut line = self.say(w, &symbol, inst, t, &s);
                if *distort == Distort::AddOmen { line = clip(format!("{line} {}", self.say(w, "add.omen", inst, t, &s)), limits::LORE_LEN); }
                let topic = if b.belief.is_some() { b.belief } else if inst.made.is_some() { inst.made } else if b.species.is_some() { b.species } else { t.id };
                ops.push(Op::Emit(Box::new(Event { tick, pos: b.at, actor: EntityId::NONE, kind: EventKind::ClaimMade { topic, text: line.clone(), believed: 2 } })));
                let teller = if !b.b.is_none() { b.b } else if !b.a.is_none() { b.a } else { self.probe.near_v[0] };
                if self.probe.near_n > 0 && !teller.is_none() { ops.push(Op::Speech { who: teller, text: line.clone(), mood: tone_mood(t.tone), reply: false }); }
                inst.believed = Some(line);
            }
            EffectDef::Stamp { structure } => {
                if let Some(sd) = lib.structure(*structure) && let Some(site) = self.find_site(w, if inst.site != BlockPos::default() { inst.site } else { b.at }, 6, &[0, 8, 16, 30, 44], inst.id) && allow(&Intent::Stamp { at: site, size: sd.size }, &self.inst_ctx(w, inst, t)).ok() {
                    let mut known = reg.structure_ix.contains_key(&sd.key);
                    if !known { let mut c = Creation::Building(sd.clone()); if validate::creation(&mut c, reg).is_ok() { ops.push(Op::Register(Box::new(c))); known = true; } }
                    if known { ops.push(Op::Stamp { structure: sd.key, at: site, turn: (inst.id % 4) as u8, rate: 8 }); inst.site = site; if inst.name.is_empty() { inst.name = sd.name.to_lowercase(); } }
                }
            }
            EffectDef::GiveTitle => {
                let ch = self.top_channel(); let what = self.top_what(ch); let mut s = self.slots(w, &b, &inst.name, "");
                if let Some(d) = reg.species(what) { s.species = d.name.to_lowercase(); } else if let Some(d) = reg.block_by_key(what) { s.block = d.name.to_lowercase(); }
                let title = grammar::word(lib, &format!("title.{}", ch.name().to_ascii_lowercase()), seed, inst.id as u64, t.tone, &s);
                if title.is_empty() || title == self.title { return false; }
                self.title = title.clone(); inst.name = title;
                let law = match ch { Channel::Hunt | Channel::Cruel => sym!("renown_feared"), Channel::Kind | Channel::Farm | Channel::Preach => sym!("renown_loved"), _ => sym!("renown_known") };
                if self.propose(inst, t, law, Site::World, None, 0, w, ops, tick) && let Some(Op::ProposeLaw(l)) = ops.last_mut() { if self.renown.is_some() { l.replaces.push(self.renown); } self.renown = l.key; }
            }
            EffectDef::Mood { mood, strength } => {
                if w.loaded(b.at) { self.scratch.clear(); w.near(b.at.center(), 32.0, 12, &mut self.scratch); for v in self.scratch.iter().filter(|v| v.kind == Kinds::VILLAGER) { ops.push(Op::SetMood { who: v.id, mood: *mood, strength: *strength }); } }
            }
            EffectDef::Weather { kind, ticks } => ops.push(Op::Weather { kind: *kind, ticks: *ticks }),
            EffectDef::ReturnItem => {
                if self.deeds.lost && self.deeds.keepsake.key.is_some() && reg.exists(self.deeds.keepsake) { ops.push(Op::GiveItem { to: EntityId::PLAYER, thing: self.deeds.keepsake, count: 1 }); ops.push(Op::Fx { at: self.probe.pos.up(), fx: sym!("hearts"), color: 0xF0C674, sound: sym!("pickup") }); }
                self.deeds.lost = false;
            }
            EffectDef::Cue { fx, sound } => ops.push(Op::Fx { at: b.at.up(), fx: *fx, color: tone_cue(t.tone).2, sound: *sound }),
            EffectDef::Legend(id) => self.queue_legend(*id, inst.id, tick),
            EffectDef::Scatter { block, count, r } => {
                let key = if block.as_str() == "sapling" { reg.biome(w.biome(b.at.x, b.at.z)).and_then(|bd| bd.trees.first()).and_then(|(k, _)| reg.tree(*k)).map(|td| td.sapling).filter(|k| reg.block_ix.contains_key(k)).unwrap_or(sym!("paleleaf_sapling")) } else { *block };
                if reg.block_ix.contains_key(&key) {
                    let mut rng = Rng::new(seed, tick, ENTITY, inst.id as u64 ^ 0x5CA7); let r = (*r).max(1) as i32;
                    for _ in 0..*count { let (x, z) = (b.at.x + rng.range(-r, r), b.at.z + rng.range(-r, r)); if let Some(y) = w.surface_y(x, z) { let p = BlockPos::new(x, y, z); if rails::in_base(w.bases(), p, 0).is_none() { ops.push(Op::SetBlock { at: p, to: key, soft: true }); } } }
                }
            }
            EffectDef::Clear(tag) => self.deeds.marks.retain(|m| m.tag != *tag),
            EffectDef::Mark(tag) => { let what = if inst.made.is_some() { inst.made } else { b.species }; self.deeds.mark(*tag, what, b.at, 1, tick).entry = inst.main; }
            EffectDef::Exodus { pct } => {
                if w.loaded(b.at) && let Some(camp) = self.find_site(w, b.at, 0, &[72, 96], inst.id) {
                    self.scratch.clear(); w.near(b.at.center(), 64.0, 32, &mut self.scratch); let pct = (*pct).min(100) as u32;
                    for (k, v) in self.scratch.iter().filter(|v| v.kind == Kinds::VILLAGER).enumerate() {
                        let k = k as u32; if k * pct / 100 == (k + 1) * pct / 100 { continue; }
                        ops.push(Op::Goal { who: v.id, goal: GoalKind::Seek, target: EntityId::NONE, at: camp, ticks: t.active_ticks().min(60_000) as u16, speed_pct: 80 }); ops.push(Op::SetMood { who: v.id, mood: Mood::Sorrow, strength: 60 });
                    }
                    inst.site = camp;
                }
            }
            EffectDef::BaseDamage { to } => {
                if !reg.block_ix.contains_key(to) { return true; } let ctx = self.inst_ctx(w, inst, t);
                for (bi, base) in w.bases().iter().enumerate() {
                    if flat2(base.0, b.at) > 96 * 96 { continue; }
                    let Verdict::Cap(cap) = allow(&Intent::BaseHarm { base: bi }, &ctx) else { continue };
                    let n = (cap * inst.scale as u32 / 100).max(1); let r = (base.1 as i32).clamp(2, 48); let mut rng = Rng::new(seed, tick, ENTITY, bi as u64 ^ 0xBA5E); let mut done = 0;
                    for _ in 0..n * 12 {
                        if done >= n { break; } let p = base.0.offset(rng.range(-r, r), rng.range(-2, 8), rng.range(-r, r)); let cell = w.cell(p); if cell.is_air() { continue; }
                        // Never a container, bed, station or anything with a job; never plain ground.
                        let d = reg.block(cell.block());
                        let built = d.tags.contains(&sym!("built")); let ground = [sym!("natural"), sym!("soil"), sym!("liquid"), sym!("plant")].iter().any(|g| d.tags.contains(g));
                        if d.role != BlockRole::None || d.station != StationKind::Hand || d.key == *to || d.tags.contains(&sym!("station")) || (ground && !built) { continue; }
                        ops.push(Op::SetBlock { at: p, to: *to, soft: false }); done += 1;
                    }
                }
            }
            EffectDef::InvertLaw { ticks } => {
                let ctx = self.inst_ctx(w, inst, t);
                if let Some(src) = w.laws().iter().find(|l| Some(l.id) == b.law && l.status == LawStatus::Active) && let Some(mut l) = compose::invert_law(src) && allow(&Intent::TempLaw, &ctx).ok() && let Some((center, r)) = harm_sphere(allow(&Intent::Harm { at: b.at, r: 64 }, &ctx), b.at, 64) {
                    let slots = self.slots(w, &b, &inst.name, "");
                    l.name = clip(self.say(w, "law.storm.name", inst, t, &slots), limits::NAME_LEN); l.text = self.say(w, "law.storm.text", inst, t, &slots);
                    l.scope = LawScope::Sphere { center, r }; l.born = tick; l.expires = Some(tick + (*ticks).min(rails::TEMP_TICKS) as u64); l.strength = strength(inst.scale); l.cause = inst.cause.clone();
                    if validate::law(&mut l, reg).is_ok() { inst.law_key = l.key; self.proposed_now += 1; ops.push(Op::ProposeLaw(Box::new(l))); }
                }
            }
            EffectDef::Gift { item, count } => { let thing = if reg.block_ix.contains_key(item) { Thing::block(*item) } else { Thing::item(*item) }; if reg.exists(thing) { ops.push(Op::GiveItem { to: EntityId::PLAYER, thing, count: *count as u16 }); if inst.name.is_empty() { inst.name = reg.name(thing).to_lowercase(); } } }
            EffectDef::Stranger { role, job } => {
                // Someone walks in from outside and stays. Named from the world's own syllables, housed beside whoever the player knows.
                if self.strangers >= super::MAX_STRANGERS || self.arrivals.is_full() { return false; }
                let near = self.deeds.people.iter().min_by_key(|p| (flat2(p.at, self.probe.pos), p.id)).map(|p| p.at).unwrap_or(self.probe.pos);
                let Some(site) = self.find_site(w, near, 3, &[4, 8, 14, 22], inst.id) else { return false };
                let mut rng = Rng::new(seed, tick, ENTITY, inst.id as u64 ^ 0x57A6);
                let name = grammar::person_name(lib, seed, rng::hash2(inst.id as u64, tick)); inst.name = name.clone();
                let slots = self.slots(w, &inst.bind, &inst.name, "");
                const SKIN: [u32; 5] = [0xC98E68, 0xA8704C, 0xE0B090, 0x8A5A3C, 0xB98464]; const HAIR: [u32; 5] = [0x3A2A22, 0x6B4A2E, 0xD8D4CC, 0x1F1A18, 0x9A5A32]; const CLOTH: [u32; 6] = [0x54718A, 0x7A6A42, 0x6B4F6E, 0x4E6B4A, 0x8A4A3A, 0x5A5650];
                let look = Appearance { height_pct: 92 + rng.below(18) as u8, build_pct: 90 + rng.below(25) as u8, skin: SKIN[rng.below(5) as usize], hair: HAIR[rng.below(5) as usize], top: CLOTH[rng.below(6) as usize], bottom: CLOTH[rng.below(6) as usize], face: rng.below(4) as u8, hair_style: rng.below(5) as u8, beard: rng.below(3) as u8, hat: rng.below(3) as u8, cloak: 1, ..Default::default() };
                let v = AuthoredVillager { key: Sym::slug(&format!("stranger {role} {}", inst.id)), name, age: 19 + rng.below(50) as u8, job: if job.is_some() { *job } else { sym!("villager") }, traits: [30 + rng.below(50) as u8, 30 + rng.below(50) as u8, 40 + rng.below(50) as u8, 20 + rng.below(60) as u8, 20 + rng.below(60) as u8, 40 + rng.below(50) as u8], look,
                    home: (site.x, site.y, site.z), work: (site.x, site.y, site.z), bio: self.say(w, &format!("stranger.{role}.bio"), inst, t, &slots), ..Default::default() };
                ops.push(Op::SpawnVillager(Box::new(v))); ops.push(Op::Forming { at: site, kind: ThingKind::Creature, ticks: 40, color: 0xF0C674 });
                self.strangers += 1; self.arrivals.push(inst.name.clone()); inst.site = site;
            }
            EffectDef::Warn { ticks } => { if let Some(x) = self.instances.iter_mut().find(|x| x.id == b.past && x.id != 0) { x.warned_ticks = x.warned_ticks.saturating_add(*ticks as u32); x.prophesied = true; x.words += 1; x.last_near = tick; } }
        }
        true
    }

    // ---------- every tick, only while something can be countered ----------
    pub(super) fn observe_counter(&mut self, w: &dyn WorldRead, ev: &Event) {
        use EventKind::*;
        let lib = library(); let reg = w.registry(); let me = ev.actor == EntityId::PLAYER;
        for inst in &mut self.instances {
            if inst.stage != Stage::Omen { continue; }
            let Some(Avert::Deed(kind, word, _, slot)) = lib.template(inst.template).and_then(|t| t.avert.as_ref()) else { continue };
            let (add, bits) = deed_progress(*kind, *word, *slot, &inst.bind, ev, reg);
            if bits & 128 != 0 { inst.quiet_from = ev.tick; }
            inst.avert_bits |= bits & 3;
            inst.avert = if pair(*kind, &inst.bind) { (inst.avert_bits & 3).count_ones() } else { inst.avert.saturating_add(add) };
        }
        for f in &mut self.feuds {
            // Without levers of its own a quarrel ends the common way: a gift to each side, feeding both kinds, or an honest word.
            match &ev.kind {
                Gave { to, .. } if me => f.bits |= (*to == f.a) as u8 | ((*to == f.b) as u8) << 1,
                Said { to, words } if me && (*to == f.a || *to == f.b) && confesses(words) => f.bits |= 4,
                Fed { species, .. } if me && f.sa.is_some() => f.bits |= (*species == f.sa) as u8 | ((*species == f.sb) as u8) << 1,
                _ => {}
            }
            let Some(def) = lib.template(f.template).and_then(|t| t.feud.as_ref()) else { continue };
            let b = feud_bind(f);
            for (lever, n, bits) in [(&def.mend, &mut f.mend, &mut f.mend_bits), (&def.worsen, &mut f.worsen, &mut f.worsen_bits), (&def.profit, &mut f.profit, &mut f.profit_bits)] {
                let Some(Avert::Deed(kind, word, _, slot)) = lever else { continue };
                let (add, bt) = deed_progress(*kind, *word, *slot, &b, ev, reg);
                *bits |= bt & 3; *n = if pair(*kind, &b) { (*bits & 3).count_ones() } else { n.saturating_add(add) };
            }
        }
    }

    // ---------- beat 80: feuds step one stage per 3600 ticks unaddressed ----------
    pub(super) fn beat_feuds(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let tick = w.tick(); let lib = library();
        // News of something that faded far away.
        if self.probe.near_n > 0 && let Some(i) = self.past.iter().position(|p| p.missed) {
            self.past[i].missed = false; let b = self.past[i].bind; let mut s = self.slots(w, &b, "", ""); s.event = self.past[i].title.clone();
            ops.push(Op::Speech { who: self.probe.near_v[0], text: grammar::render(lib, "x.missed", w.seed(), self.past[i].id, Tone::Any, &s), mood: Mood::Sorrow, reply: false });
        }
        let mut i = 0;
        while i < self.feuds.len() {
            let mut f = std::mem::take(&mut self.feuds[i]);
            if self.feud_step(&mut f, w, ops, tick) { self.feuds[i] = f; i += 1; } else { self.feuds.remove(i); }
        }
    }
    /// Write a stage of a quarrel into the book (its own words when the template has them) and return the line somebody says.
    fn feud_entry(&mut self, f: &Feud, w: &dyn WorldRead, ops: &mut Vec<Op>, tick: u64, stage: &str, weight: u8, text_from: &str) -> String {
        let lib = library(); let mut s = self.slots(w, &feud_bind(f), "", ""); s.count = f.cause.counts.first().map(|c| c.1).unwrap_or(0);
        let title = clip(grammar::render(lib, &feud_sym(f, stage, "t"), w.seed(), f.id, Tone::Any, &s), TITLE); let text = grammar::render(lib, &feud_sym(f, text_from, "x"), w.seed(), f.id, Tone::Any, &s);
        let mut cause = f.cause.clone();
        if let Some(e) = f.entry && !cause.from.contains(&e) { cause.from.push(e); }
        // A coldness is felt in the lane, not written in the book; the book keeps the open quarrel and its end.
        if weight > 20 { self.record(ops, f.id, false, HistoryEntry { tick, kind: EntryKind::Feud, title, text, cause, weight, ..Default::default() }); self.last_entry_tick = tick; }
        grammar::render(lib, &feud_sym(f, stage, "say"), w.seed(), f.id, Tone::Any, &s)
    }
    fn feud_step(&mut self, f: &mut Feud, w: &dyn WorldRead, ops: &mut Vec<Op>, tick: u64) -> bool {
        if f.stage == FeudStage::Settled { return false; }
        let lib = library(); let people = f.sa.is_none(); let t = lib.template(f.template); let def = t.and_then(|t| t.feud.as_ref());
        let done = |a: &Option<Avert>, n: u32| matches!(a, Some(Avert::Deed(_, _, need, _)) if n >= *need);
        // The player made peace: this quarrel's own way if it has one, else a gift to each side, feeding both kinds, or an honest word.
        let mended = match def { Some(d) if d.mend.is_some() => done(&d.mend, f.mend), _ => f.bits & 3 == 3 || f.bits & 4 != 0 };
        if mended {
            f.by_player = true; f.stage = FeudStage::Settled; self.feud_entry(f, w, ops, tick, "mended", 45, "mended");
            self.deeds.mark(sym!("feud_settled"), Sym::NONE, f.at, 1, tick).entry = f.entry;
            if people { for who in [f.a, f.b] { ops.push(Op::SetMood { who, mood: Mood::Joy, strength: 50 }); } }
            ops.push(Op::Emit(Box::new(Event { tick, pos: f.at, actor: EntityId::PLAYER, kind: EventKind::SignalFired { signal: sym!("feud_settled") } })));
            return false;
        }
        // The player made something out of it: once, and the village notices.
        if let (Some(d), Some(t)) = (def, t) && !f.profited && done(&d.profit, f.profit) {
            f.profited = true;
            let mut tmp = EventInstance { id: f.id, template: f.template, stage: Stage::Active, bind: feud_bind(f), cause: f.cause.clone(), scale: 100, persona: self.personality, ..Default::default() };
            for e in &d.reward { self.effect(&mut tmp, t, e, w, ops, tick); }
            self.feud_entry(f, w, ops, tick, "profit", 35, "profit");
            self.deeds.mark(sym!("profiteer"), Sym::NONE, f.at, 1, tick);
        }
        // The player fed it: the next stage comes now.
        let mut worse = def.is_some_and(|d| done(&d.worsen, f.worsen));
        if worse { f.worsen = 0; f.worsen_bits = 0; }
        // At its height it cannot get worse, only last longer.
        if worse && f.stage == FeudStage::Reckoning { f.last_step = tick; worse = false; }
        if !worse && (tick.saturating_sub(f.last_step) < FEUD_STEP || self.phase == DPhase::Release) { return true; }
        let next = match f.stage { FeudStage::Slight => FeudStage::Cold, FeudStage::Cold => { if w.settings().mode == GameMode::Peaceful { return true; } FeudStage::Open } FeudStage::Open => FeudStage::Reckoning, _ => FeudStage::Settled };
        f.stage = next; f.last_step = tick;
        let ctx = self.ctx(w, EvKind::Feud, EvTier::S, true, 0, false, false);
        let stage = match next { FeudStage::Cold => "cold", FeudStage::Open => "open", FeudStage::Reckoning => "reckoning", _ => "settled" };
        // Its own "you made it worse" is said once; after that the stages speak for themselves.
        let own_worse = worse && !f.worse_told && lib.has(&format!("{}.worse.x", f.template)); if own_worse { f.worse_told = true; }
        let line = self.feud_entry(f, w, ops, tick, stage, match next { FeudStage::Cold => if own_worse { 30 } else { 20 }, FeudStage::Open => 40, FeudStage::Reckoning => 55, _ => 25 }, if own_worse { "worse" } else { stage });
        match next {
            FeudStage::Cold => {
                if people { ops.push(Op::SetMood { who: f.a, mood: Mood::Sorrow, strength: 40 }); ops.push(Op::SetMood { who: f.b, mood: Mood::Anger, strength: 50 }); ops.push(Op::Goal { who: f.b, goal: GoalKind::Flee, target: f.a, at: f.at, ticks: 600, speed_pct: 100 }); ops.push(Op::Speech { who: f.b, text: line, mood: Mood::Anger, reply: false }); }
            }
            FeudStage::Open => {
                if people {
                    for who in [f.a, f.b] { ops.push(Op::SetMood { who, mood: Mood::Anger, strength: 70 }); }
                    ops.push(Op::Speech { who: f.b, text: line, mood: Mood::Anger, reply: false });
                    // Petty sabotage: something dumped where the other works. Soft placement, never inside a base.
                    let spot = self.deeds.people.iter().find(|p| p.id == f.a).map(|p| p.at.offset(1, 0, 0)).unwrap_or(f.at);
                    if !rails::grace(&ctx) && allow(&Intent::Litter { at: spot }, &ctx).ok() && w.registry().block_ix.contains_key(&sym!("rubble")) && let Some(y) = w.surface_y(spot.x, spot.z) { ops.push(Op::SetBlock { at: BlockPos::new(spot.x, y, spot.z), to: sym!("rubble"), soft: true }); }
                } else { self.war_law(f, w, ops, tick, 60); }
                ops.push(Op::Emit(Box::new(Event { tick, pos: f.at, actor: f.b, kind: EventKind::SignalFired { signal: sym!("feud_open") } })));
            }
            FeudStage::Reckoning => {
                if people { for who in [f.a, f.b] { ops.push(Op::SetMood { who, mood: Mood::Anger, strength: 90 }); } ops.push(Op::Goal { who: f.b, goal: GoalKind::Follow, target: f.a, at: f.at, ticks: 300, speed_pct: 110 }); ops.push(Op::Speech { who: f.b, text: line, mood: Mood::Anger, reply: false }); ops.push(Op::Fx { at: f.at.up(), fx: sym!("anger"), color: 0xC9553D, sound: sym!("voice_low") }); }
                else { self.war_law(f, w, ops, tick, 100); }
                ops.push(Op::Emit(Box::new(Event { tick, pos: f.at, actor: f.b, kind: EventKind::SignalFired { signal: sym!("feud_reckoning") } })));
            }
            _ => { if people { for who in [f.a, f.b] { ops.push(Op::SetMood { who, mood: Mood::Content, strength: 30 }); } } return false; }
        }
        true
    }
    /// Two kinds at war: a passing law that sets them on each other, away from any base.
    fn war_law(&mut self, f: &Feud, w: &dyn WorldRead, ops: &mut Vec<Op>, tick: u64, strength: u8) {
        let lib = library(); let ctx = self.ctx(w, EvKind::Feud, EvTier::T, true, 0, false, false);
        let Some(src) = lib.law(sym!("species_war")) else { return };
        if !allow(&Intent::TempLaw, &ctx).ok() { return; }
        let Some((center, r)) = harm_sphere(allow(&Intent::Harm { at: f.at, r: 48 }, &ctx), f.at, 48) else { return };
        let mut l = src.clone(); compose::bind_law(&mut l, f.sa, f.sb);
        let s = self.slots(w, &feud_bind(f), "", "");
        l.name = clip(grammar::cap(&grammar::fill_text(lib, &l.name, w.seed(), f.id, Tone::Wild, &s)), limits::NAME_LEN); l.text = grammar::cap(&grammar::fill_text(lib, &l.text, w.seed(), f.id, Tone::Wild, &s));
        l.scope = LawScope::Sphere { center, r }; l.born = tick; l.expires = Some(tick + 2400); l.strength = self::strength(strength); l.cause = f.cause.clone();
        for tag in [sym!("director"), sym!("temp")] { if !l.tags.contains(&tag) { l.tags.push(tag); } }
        if validate::law(&mut l, w.registry()).is_ok() { self.proposed_now += 1; ops.push(Op::ProposeLaw(Box::new(l))); }
    }
}

/// The sphere a harmful area effect may use after the base rail, if any.
fn harm_sphere(v: Verdict, at: BlockPos, r: u16) -> Option<(BlockPos, u16)> { match v { Verdict::Clip { center, r } => Some((center, r)), Verdict::Allow => Some((at, r)), _ => None } }
fn feud_bind(f: &Feud) -> Bindings { Bindings { a: f.a, b: f.b, species: f.sa, other: f.sb, at: f.at, place: RegionId::of(f.at), has_place: true, thing: f.thing, ..Default::default() } }
/// A quarrel speaks in its own words where its template wrote them, else in the common ones.
fn feud_sym(f: &Feud, stage: &str, part: &str) -> String { let own = format!("{}.{stage}.{part}", f.template); if library().has(&own) { own } else { format!("{}.{stage}.{part}", if f.sa.is_some() { "war" } else { "feud" }) } }
/// Deeds that need both sides touched once each.
fn pair(kind: AvertKind, b: &Bindings) -> bool { matches!(kind, AvertKind::GiftBoth | AvertKind::TradeBoth) || (kind == AvertKind::Feed && b.other.is_some()) }
/// How far one event carries a counter-deed: (amount, sides touched: 1 = victim or first kind, 2 = actor or second kind, 128 = a quiet was broken).
fn deed_progress(kind: AvertKind, word: Sym, slot: Sym, b: &Bindings, ev: &Event, reg: &Registry) -> (u32, u8) {
    use EventKind::*;
    let me = ev.actor == EntityId::PLAYER; let here = slot.as_str() != "place" || !b.has_place || RegionId::of(ev.pos) == b.place;
    let tagged = |k: Sym, tag: Sym| reg.block_by_key(k).is_some_and(|d| d.tags.contains(&tag));
    let side = |to: EntityId| (to == b.a && !to.is_none()) as u8 | ((to == b.b && !to.is_none()) as u8) << 1;
    let whom = |to: EntityId| match slot.as_str() { "victim" => to == b.a, "actor" => to == b.b, _ => true };
    match (kind, &ev.kind) {
        (AvertKind::PlaceTagged, BlockPlaced { block }) if me && here => ((word.is_none() || *block == word || tagged(*block, word)) as u32, 0),
        (AvertKind::Plant, Planted { crop }) if me && here => ((*crop != b.thing.key && (word.is_none() || *crop == word || tagged(*crop, word))) as u32, 0),
        (AvertKind::Plant, BlockPlaced { block }) if me && here => ((*block != b.thing.key && if word.is_none() { tagged(*block, sym!("sapling")) || tagged(*block, sym!("crop")) } else { tagged(*block, word) }) as u32, 0),
        (AvertKind::Gift, Gave { to, thing, count }) if me => (if !whom(*to) { 0 } else if word.is_none() { 1 } else if reg.tags(*thing).contains(&word) { *count as u32 } else { 0 }, side(*to)),
        (AvertKind::GiftBoth, Gave { to, .. }) | (AvertKind::TradeBoth, Traded { with: to, .. }) if me => (0, side(*to)),
        (AvertKind::Trade, Traded { with, .. }) if me => (whom(*with) as u32, side(*with)),
        (AvertKind::Steal, Stole { from, .. }) if me => (whom(*from) as u32, side(*from)),
        (AvertKind::Kill, Killed { species, .. }) if me => ((b.species.is_none() || *species == b.species || *species == b.other) as u32, (*species == b.species) as u8 | ((*species == b.other) as u8) << 1),
        (AvertKind::Feed, Fed { species, .. }) if me => if b.other.is_some() { (0, (*species == b.species) as u8 | ((*species == b.other) as u8) << 1) } else { ((b.species.is_none() || *species == b.species) as u32, 0) },
        (AvertKind::Dig, BlockBroken { .. }) if me && here => (1, 0),
        (AvertKind::Lock, LawChanged { law, status: LawStatus::Locked }) => (if Some(*law) == b.law { 1_000_000 } else { 0 }, 0),
        (AvertKind::Say, Said { to, .. }) if me => ((b.a.is_none() || *to == b.a || *to == b.b) as u32, side(*to)),
        (AvertKind::Say, ClaimMade { .. }) if me => (1, 0),
        (AvertKind::Tame, Tamed { species, .. } | Fed { species, .. }) if me => ((*species == b.thing.key || *species == b.species) as u32, 0),
        (AvertKind::Quiet, k) => {
            let broke = match word.as_str() { "kill" => me && matches!(k, Killed { .. }), "loud" => matches!(k, Exploded { .. } | BellRung) || (me && matches!(k, TreeFelled { .. })), "cast" => me && matches!(k, Cast { .. } | Miscast { .. }), "dig" => me && here && matches!(k, BlockBroken { .. }), _ => false };
            (0, if broke { 128 } else { 0 })
        }
        _ => (0, 0),
    }
}
