//! Spells said in plain words (described, fused, written by an AI). They have no three-glyph sentence: what they do is
//! their own rules, which `glyphs::compile` leaves alone. They cost sway, carry a risk and practise a hand like any
//! other spell, but never bend a law, never teach a glyph and never turn into another spell when they go wrong.
use super::*;

/// On every worded spell. (A spell with rules and no subject is one too: that is how they arrive from outside.)
pub fn mark() -> Sym { sym!("worded") }
pub fn is(s: &SpellDef) -> bool { !s.rules.is_empty() && (s.subject.is_none() || s.tags.contains(&mark())) }
/// What `glyphs::compile` does for a worded spell: cost, reach and colour from its form and strength. Idempotent.
pub fn compile(d: &mut SpellDef) {
    let f = glyphs::form_info(d.form);
    if !d.tags.contains(&mark()) { if d.tags.len() >= 8 { d.tags.pop(); } d.tags.push(mark()); }
    if d.name.is_empty() { d.name = "Nameless Spell".into(); }
    if d.key.is_none() { d.key = Sym::slug(&d.name); }
    if d.props == Props::EMPTY { d.props = Props::of(&[(Prop::Magic, 50)]); }
    if d.subject.is_none() { d.subject = Some(d.props.top(4).into_iter().map(|x| x.0).find(|p| *p != Prop::Magic).unwrap_or(Prop::Magic)); }
    d.power = d.power.clamp(10, 100); d.cooldown = d.cooldown.clamp(20, 1200);
    d.range = d.range.max(f.range.min(24)).max(if d.form == SpellForm::Self_ { 0 } else { 4 });
    d.radius = if area(d.form) { d.radius.clamp(3, 8) } else { d.radius };
    d.sway = cost(d) as u8;
    if d.color == 0 { d.color = glyphs::color(d.subject.unwrap_or(Prop::Magic)); }
}
fn area(f: SpellForm) -> bool { matches!(f, SpellForm::Burst | SpellForm::Aura | SpellForm::Rain | SpellForm::Wall | SpellForm::Kind) }
/// 6 to 20 sway: anyone can say a plain one, and a grand one takes everything a beginner has.
fn cost(d: &SpellDef) -> u16 { (2 + d.power as u16 / 12 + if area(d.form) { 4 } else { 0 } + d.rules.len().min(4) as u16).min(20) }
/// Rank it asks for: strength alone.
fn rank(d: &SpellDef) -> u8 { match d.power { 0..=60 => 0, 61..=72 => 1, 73..=84 => 2, _ => 3 } }

/// Does this rule act on whoever the spell lands on? The others happen once per cast, around the caster.
fn aimed(r: &Rule) -> bool {
    let w = |w: &Who| matches!(w, Who::Target | Who::Other); let at = |a: &Where| matches!(a, Where::Target | Where::Other);
    r.effects.iter().any(|e| match e {
        Effect::Damage { who, .. } | Effect::Heal { who, .. } | Effect::ModProp { who, .. } | Effect::Push { who, .. } | Effect::Teleport { who, .. } | Effect::Transform { who, .. } => w(who),
        Effect::Goal { who, toward, .. } => w(who) || w(toward), Effect::SetFlag { at: a, .. } | Effect::SetBlock { at: a, .. } | Effect::Feel { at: a, .. } | Effect::SetLevel { at: a, .. } | Effect::Break { at: a, .. } => at(a), _ => false })
}
fn kind_to(r: &Rule) -> bool { r.effects.iter().any(|e| matches!(e, Effect::Heal { .. } | Effect::ModProp { op: Math::Add | Math::Set | Math::Max, .. })) && !r.effects.iter().any(|e| matches!(e, Effect::Damage { .. } | Effect::Push { .. } | Effect::SetFlag { flag: Flag::Burning | Flag::Charged, on: true, .. })) }

impl MagicState {
    pub(crate) fn resolve_words(&mut self, w: &dyn WorldRead, caster: EntityId, spell: &SpellDef, at: BlockPos, target: EntityId) -> CastPlan {
        let mut def = spell.clone(); compile(&mut def); let spell = &def;
        let (tick, set) = (w.tick(), w.settings()); let npc = caster != EntityId::PLAYER; let free = !npc && set.mode == GameMode::Creative;
        let me = w.entity(caster); let cpos = me.map_or(at.center(), |e| e.pos); let pos = BlockPos::from_vec(cpos);
        let at = if spell.form == SpellForm::Self_ { pos } else { at };
        self.enroll(w, caster);
        let who = self.name_of(w, caster); let sname = text::clean(&spell.name, 32);
        let (magic, wild) = (magic_pct(w), wild_pct(w)); let hash = rng::hash_str(spell.key.as_str());
        let Some(c) = self.casters.get(&caster.0) else { return self.refuse(w, &who, &sname, false, "nobody is casting.".into()) };
        let (have, sway, focus, ready, practised) = (c.rank, c.sway, c.focus, c.ready, c.practised.binary_search(&hash).is_ok());
        if magic == 0 { return self.refuse(w, &who, &sname, !npc, "there is no magic in this world.".into()); }
        if tick < ready { return self.refuse(w, &who, &sname, false, "not yet.".into()); }
        if !free && rank(spell) > have { return self.refuse(w, &who, &sname, !npc, format!("it needs rank {}, and this is rank {have}.", rank(spell))); }
        let cost = cost(spell); let deficit = if free { 0 } else { cost.saturating_sub(sway) };
        if deficit > tune::MAX_DEFICIT { return self.refuse(w, &who, &sname, !npc, format!("it costs {cost} sway and there is only {sway}.")); }
        let tinfo = if target.is_none() || spell.form == SpellForm::Self_ { None } else { w.entity(target) };

        let base = 8 + spell.power as i32 / 10 + self.strain(at) as i32 / 2 + 2 * deficit as i32 + if practised { 0 } else { tune::UNPRACTISED } - 6 * have as i32 - focus.min(15) as i32;
        let miss = (base.clamp(1, 90) as u32 * wild / 100).min(100);
        let mut rng = Rng::new(w.seed(), tick, caster.0 as u64, 0x4D01); let roll = rng.below(100); let miscast = roll < miss;
        let null = Self::null_pct(w, at, tinfo.as_ref());
        let mut power = (100 * magic * (100 - null.min(100)) / 10_000).min(100) as u8;
        // it goes wrong in three plain ways: nothing, half of it, or on you
        let how = if miscast { rng.below(3) } else { 9 };
        if how == 0 { power = 0; } else if how == 1 { power /= 2; }
        let mut plan = CastPlan { rules: vec![], once: vec![], sway: if free { 0 } else { cost.min(sway) }, clean: !miscast, ops: vec![], hits: vec![], power, miss: miss as u8, outcome: if miscast { Outcome::Miscast { kind: [MiscastKind::Fizzle, MiscastKind::Sputter, MiscastKind::Backwash][how as usize], severity: 5 + how as u8 * 10 } } else { Outcome::Clean }, line: String::new() };
        if power > 0 {
            for r in &spell.rules { if aimed(r) { plan.rules.push(r.clone()); } else { plan.once.push(r.clone()); } }
            if how == 2 || spell.form == SpellForm::Self_ { plan.hits.push(Hit { who: caster, at: pos }); }
            else if area(spell.form) {
                let around = if matches!(spell.form, SpellForm::Burst | SpellForm::Aura) { cpos } else { tinfo.map_or(at.center(), |e| e.pos) };
                let r = if spell.form == SpellForm::Kind { 16.0 } else { spell.radius as f32 + 1.0 }; let mine = plan.rules.iter().all(kind_to);
                let mut v = std::mem::take(&mut self.scratch); v.clear(); w.near(around, r, 24, &mut v);
                for e in v.iter().filter(|e| super::is(e, Kinds::LIVING) && (e.id != caster || mine) && (spell.form != SpellForm::Kind || tinfo.is_none_or(|t| t.species == e.species && t.kind == e.kind))).take(12) { plan.hits.push(Hit { who: e.id, at: BlockPos::from_vec(e.pos) }); }
                self.scratch = v;
            } else { plan.hits.push(Hit { who: tinfo.map_or(EntityId::NONE, |e| e.id), at: tinfo.map_or(at, |e| BlockPos::from_vec(e.pos)) }); }
            // what it does to a place still needs a place
            if plan.hits.is_empty() && !plan.rules.is_empty() { plan.hits.push(Hit { who: EntityId::NONE, at }); }
        }
        let region = cell_of(at); let s = self.cells.entry(region).or_default(); s.strain = (s.strain as u16 + cost.div_ceil(2) + if miscast { 5 } else { 0 }).min(100) as u8;
        if deficit > 0 { plan.ops.push(Op::Hurt { who: caster, amount: deficit, kind: DamageKind::Magic, by: caster }); }
        let mut ranked = None;
        if let Some(c) = self.casters.get_mut(&caster.0) {
            if !free { c.sway = c.sway.saturating_sub(cost); }
            c.ready = tick + tune::COOLDOWN; c.casts += 1; c.idle_since = tick;
            if miscast { c.miscasts += 1; } else {
                if let Err(i) = c.practised.binary_search(&hash) && c.practised.len() < 64 { c.practised.insert(i, hash); }
                let r = tune::RANKS.iter().filter(|n| c.practised.len() >= **n).count() as u8; if r > c.rank { c.rank = r; ranked = Some(r); }
            }
        }
        self.stats.casts += 1; if miscast { self.stats.miscasts += 1; } else { self.stats.clean += 1; }
        plan.ops.push(Op::Fx { at, fx: if power == 0 { sym!("fizzle") } else { glyphs::fx(spell.subject.unwrap_or(Prop::Magic)) }, color: spell.color, sound: if miscast { sym!("miscast") } else { sym!("cast") } });
        plan.ops.push(Op::Emit(Box::new(Event { tick, pos: at, actor: caster, kind: EventKind::Cast { spell: spell.key, clean: !miscast } })));
        if miscast { plan.ops.push(Op::Emit(Box::new(Event { tick, pos: at, actor: caster, kind: EventKind::Miscast { spell: spell.key, severity: 5 + how as u8 * 10 } }))); }
        let end = match how { 0 => " The words came out in the wrong order and nothing happened.", 1 => " Half the words worked, so half of it did.", 2 => " It turned round in the air and found its owner.", _ if null >= 100 => " Nothing happens. This ground does not take magic.", _ => "" };
        plan.line = format!("{who} cast {sname}. Risk was {miss}%{}.{end}{}", if miscast { format!(", rolled {roll}") } else { String::new() }, if deficit > 0 { format!(" It cost {deficit} health as well as the last of the sway.") } else { String::new() });
        self.note(w, plan.line.clone());
        if !npc && let Some(r) = ranked { plan.ops.push(Op::Toast { title: format!("Rank {r}"), text: format!("{} sway. {}", 20 + 10 * r as u16, npc::rank_unlocks(r)), icon: sym!("rune") }); }
        plan
    }
}
