//! One automatic fix per failed check (docs/PEAK.md 5.6): add the missing rule, move it to a moment the world
//! really raises, clamp, recolour, add a door. Pure; the Proving Ground proves the result again.
//! Tweaks in words ("bigger", "less angry", "make it follow me") are in `promise_tweak.rs`, buildings in `promise_build.rs`.
use crate::{acts::{self, Act, Clause, Host, Target, When}, color, look_check, make, promise::{self, carried, Check, Deed, Facet, Fault, Risk, Verdict, Want, Whom}};
use ws_types::*;
use Prop as P;

#[path = "promise_build.rs"] pub mod build;
#[path = "promise_tweak.rs"] pub mod tweak;

/// Why a deed was not seen in the pocket world.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Miss { /** nothing in it could do this */ NoRule, /** a rule is there, its moment never came or nothing showed */ Silent, /** it happened although it was told never to */ Forbidden }

pub fn host<'a>(c: &Creation, reg: &'a Registry) -> Host<'a> {
    match c { Creation::Item(d) => Host { kind: ThingKind::Item, role: d.role, slot: d.slot, form: SpellForm::Touch, radius: 0, reg }, Creation::Spell(d) => Host { kind: ThingKind::Spell, role: ItemRole::Material, slot: ArmorSlot::None, form: d.form, radius: d.radius, reg }, c => Host { kind: c.thing().kind, role: ItemRole::Material, slot: ArmorSlot::None, form: SpellForm::Touch, radius: 0, reg } }
}
fn set_prop(c: &mut Creation, k: Prop, v: u8) -> bool { match make::props_mut(c) { Some(p) => { p.set(k, v); true } None => false } }
fn get(c: &Creation, k: Prop) -> u8 { make::props(c).get(k) }
/// Rules of the creation that amount to this deed (by any of its readings).
pub fn rules_for(c: &Creation, d: &Deed) -> Vec<usize> {
    make::rules(c).iter().enumerate().filter(|(_, r)| promise::deed_of(r).is_some_and(|x| same_act(x.act, d.act) || d.alt.iter().any(|a| same_act(x.act, *a)))).map(|x| x.0).collect()
}
pub fn same_act(a: Act, b: Act) -> bool { match (a, b) { (Act::Mod(p, x), Act::Mod(q, y)) => p == q && (x >= 0) == (y >= 0), _ => a == b } }

/// The same thing with every rule made eager: full chance, short periods, short cooldowns. The behaviour arena
/// proves that a thing *can* do what it promises; how often is judged from the real numbers (`rarity`).
pub fn eager(c: &Creation) -> Creation {
    let mut c = c.clone();
    if let Some(rules) = make::rules_mut(&mut c) { for r in rules { r.chance = 10_000; r.cooldown = r.cooldown.min(20); if let Trigger::Every { ticks } = &mut r.on { *ticks = (*ticks).min(40); } r.budget = Budget { cap: 64, regen: 60 }; } }
    c
}
/// The same thing living four times as fast, with its real budgets: what the wild run lets loose for a while.
pub fn brisk(c: &Creation) -> Creation {
    let mut c = c.clone();
    if let Some(rules) = make::rules_mut(&mut c) { for r in rules { let slow = matches!(r.on, Trigger::Every { .. } | Trigger::RandomTick | Trigger::DayPhase(_)); if slow { r.chance = (r.chance as u32 * 4).min(10_000) as u16; if let Trigger::Every { ticks } = &mut r.on { *ticks = (*ticks / 2).max((*ticks).min(40)); } } r.cooldown = (r.cooldown / 4).max(r.cooldown.min(20)); } }
    c
}
/// Ticks between two showings of a rule left to itself, as an order of magnitude. None = it waits for someone.
pub fn rarity(r: &Rule, block: bool) -> Option<u32> {
    let per = match r.on { Trigger::Every { ticks } => ticks as u32, Trigger::RandomTick => if block { 2048 } else { 64 }, Trigger::DayPhase(_) => 24_000, _ => return None };
    Some((per as u64 * 10_000 / r.chance.max(1) as u64).min(u32::MAX as u64) as u32)
}

// ---------------------------------------------------------------- properties, colours, parts

pub fn fix_static(c: &mut Creation, check: &Check, reg: &Registry) -> Option<String> {
    let kind = c.thing().kind;
    match check {
        Check::Prop(k, want) => {
            let k2 = if make::legal(kind, *k) { *k } else { carried(kind, *k)? };
            let k2 = if *k == P::Size && kind != ThingKind::Creature { P::Mass } else { k2 };
            if !make::legal(kind, k2) { return None; }
            let cur = get(c, k2);
            let to = match want { Want::AtLeast(n) => cur.max(n.saturating_add(8)).min(100), Want::AtMost(n) => cur.min(n / 2), Want::About(n) => *n };
            if to == cur && k2 == *k && k2 != P::Flying { return None; }
            set_prop(c, k2, to);
            // wings are no use to a stone
            if k2 == P::Flying && kind == ThingKind::Creature && matches!(want, Want::AtLeast(_)) { set_prop(c, P::Flying, to.max(65)); set_prop(c, P::Mass, get(c, P::Mass).min(45)); set_prop(c, P::Alive, get(c, P::Alive).max(15)); if let Creation::Species(d) = c { d.body.wings = true; } }
            if let Want::AtMost(_) = want && let Some(o) = carried(kind, *k) { set_prop(c, o, get(c, o).min(to)); }
            if k2 == P::Size && let Creation::Species(d) = c && d.hp > 0 { d.hp = d.hp.clamp(1, 600); }
            Some(format!("{} set to {to}", k2.name()))
        }
        Check::Colour(col) => { if matches!(c, Creation::Building(_)) { return None; } let mut l = make::look(c); l.base = color::mix(l.base, *col, 0.8); if color::dist(l.base, l.accent) < 0.06 { l.accent = color::lighten(l.base, if color::lightness(l.base) > 0.55 { -0.16 } else { 0.16 }); } make::set_look(c, l); Some("recoloured to the colour you named".into()) }
        Check::Part(part, wanted, n) => match c {
            Creation::Species(d) => { let cnt = if !*wanted { 0 } else if *n > 0 { *n as i16 } else if matches!(part, promise_part::EYES | promise_part::HORNS) { 2 } else { 4 }; make::apply_part(&mut d.body, *part, cnt, 1.0); Some(if *wanted { "the missing part grew".into() } else { "the part was taken off".into() }) }
            Creation::Building(d) => build::fix_part(d, *part, *wanted, reg),
            _ => None,
        },
        Check::Stuff { props, colour, .. } => {
            if matches!(c, Creation::Building(_)) { return None; }
            let mut any = false;
            for (k, v) in props { let k2 = if make::legal(kind, *k) { *k } else if let Some(o) = carried(kind, *k) { o } else { continue }; let want = (*v as u32 * 55 / 100) as u8; if get(c, k2) < want { set_prop(c, k2, want); any = true; } }
            let mut l = make::look(c); l.accent = color::mix(l.accent, *colour, 0.7); if props.is_empty() || !any { l.base = color::mix(l.base, *colour, 0.45); } make::set_look(c, l);
            Some("more of the stuff was worked in".into())
        }
        _ => None,
    }
}
mod promise_part { pub use crate::lexicon::PartKind::{Eyes as EYES, Horns as HORNS}; }

// ---------------------------------------------------------------- looks

pub fn fix_look(c: &mut Creation, fault: Fault, colours: &[u32], reg: &Registry) -> Option<String> {
    let mut l = make::look(c);
    let keeps = |x: u32| colours.is_empty() || colours.iter().any(|col| color::dist(x, *col) < 0.2);
    let away = |l: Look, ground: u32| -> Option<Look> {
        // lightness first (keeps the hue the words asked for), then the hue
        let cands = [color::lighten(l.base, -0.16), color::lighten(l.base, 0.16), color::lighten(l.base, -0.28), color::rotate(l.base, 40.0), color::rotate(l.base, -40.0), color::lighten(color::rotate(l.base, 70.0), -0.1)];
        let ok = |b: u32| look_check::gap(Look { base: b, ..l }, ground) >= look_check::GROUND_GAP + 0.01;
        cands.iter().copied().find(|b| ok(*b) && keeps(*b)).or_else(|| cands.iter().copied().find(|b| ok(*b))).map(|b| Look { base: b, ..l })
    };
    let note = match fault {
        Fault::Silhouette => {
            if let Creation::Species(d) = c { let b = &mut d.body; let legless = matches!(b.plan, BodyPlan::Fish | BodyPlan::Serpent | BodyPlan::Blob | BodyPlan::Wisp | BodyPlan::Ray); b.neck_pct = b.neck_pct.clamp(30, 220); b.head_pct = b.head_pct.clamp(40, 200); b.girth_pct = b.girth_pct.clamp(40, 210); if !legless { b.leg_pct = b.leg_pct.clamp(30, 220); } }
            if color::dist(l.base, l.accent) < 0.07 { l.accent = color::lighten(l.base, if color::lightness(l.base) > 0.5 { -0.2 } else { 0.2 }); }
            l.contrast = l.contrast.max(35);
            "its markings were made to show"
        }
        Fault::Grass => { l = away(l, look_check::grass(reg))?; "shifted away from grass green" }
        Fault::Snow => { l = away(l, look_check::snow(reg))?; "darkened so it shows on snow" }
        Fault::Night => {
            // a dark thing stays dark: it gets pale markings instead, and eyes that catch the light
            if color::lightness(l.base) < 0.2 || !colours.is_empty() { l.accent = color::lighten(l.accent, (0.46 - color::lightness(l.accent)).max(0.1)); l.contrast = l.contrast.max(45); if let Creation::Species(d) = c { d.body.glow_eyes = true; } }
            else { l.base = color::lighten(l.base, look_check::NIGHT_L + 0.04 - color::lightness(l.base)); }
            "given pale markings so it shows at night"
        }
        Fault::Twin => {
            let mut done = false;
            for step in 1..=6 { let mut t = l; t.accent = color::rotate(l.accent, 28.0 * step as f32); t.base = color::lighten(color::rotate(l.base, if keeps(l.base) && !colours.is_empty() { 4.0 } else { 9.0 } * step as f32), if step % 2 == 0 { 0.035 } else { -0.035 } * step as f32); let mut c2 = c.clone(); make::set_look(&mut c2, t); if look_check::twin(&c2, reg).is_none_or(|x| x.1 >= look_check::TWIN_GAP + 0.01) { l = t; done = true; break; } }
            if !done { l.pattern = match l.pattern { Pattern::Speckle => Pattern::Veins, Pattern::Veins => Pattern::Dots, _ => Pattern::Speckle }; l.accent = color::rotate(l.accent, 90.0); }
            "given its own colours"
        }
        Fault::Words => { let mut any = false; for col in colours { if promise::holds(&Check::Colour(*col), c, reg) != Some(Verdict::Kept) { if !any { l.base = color::mix(l.base, *col, 0.8); } else { l.accent = *col; l.contrast = l.contrast.max(40); } any = true; } } if !any { return None; } "recoloured to the colours you named" }
        Fault::Size => match c {
            Creation::Species(d) => { let s = d.props.get(P::Size); d.props.set(P::Size, s.clamp(3, 96)); return Some("brought to a size the valley can hold".into()); }
            Creation::Item(d) => { d.reach_dm = d.reach_dm.clamp(10, 60); return Some("its reach was set right".into()); }
            _ => return None,
        },
    };
    make::set_look(c, l);
    Some(note.to_string())
}

// ---------------------------------------------------------------- deeds

fn target_for(w: Whom) -> Option<Target> {
    match w {
        Whom::You => Some(Target { sel: Sel::kind(Kinds::LIVING), thing: None, label: "you".into(), who: Some(Who::Owner), living: true, block: false }),
        Whom::Folk => Some(Target { sel: Sel::kind(Kinds::VILLAGER), thing: None, label: "villagers".into(), who: None, living: true, block: false }),
        Whom::Beasts => Some(Target { sel: Sel::kind(Kinds::CREATURE), thing: None, label: "creatures".into(), who: None, living: true, block: false }),
        _ => None,
    }
}
/// The moments the world really raises for a kind of host, most telling first. Measured in the pocket world
/// (docs/build/proving.md "Moments that fire"): a rule waiting on anything else never runs.
pub fn live_triggers(kind: ThingKind, when: Option<When>) -> Vec<Trigger> {
    let living = acts::living(); let any = Sel::default();
    match (kind, when) {
        (ThingKind::Creature, Some(When::Touched)) => vec![Trigger::Used, Trigger::Sees { what: Sel::kind(Kinds::PLAYER) }, Trigger::Hurt],
        (ThingKind::Creature, Some(When::Hit | When::Hurt | When::Weak)) => vec![Trigger::Hurt, Trigger::Hit { by: any }],
        (ThingKind::Creature, Some(When::Sees | When::Near)) => vec![Trigger::Sees { what: living }, Trigger::Every { ticks: 40 }],
        (ThingKind::Creature, Some(When::Dies)) => vec![Trigger::Died { by: any }, Trigger::Hurt],
        (ThingKind::Creature, Some(When::Used)) => vec![Trigger::Used],
        (ThingKind::Creature, _) => vec![Trigger::Every { ticks: 40 }, Trigger::Sees { what: living }, Trigger::Hurt],
        (ThingKind::Block, Some(When::Touched)) => vec![Trigger::Touched { by: living }],
        (ThingKind::Block, Some(When::Hit | When::Hurt)) => vec![Trigger::Hit { by: any }, Trigger::Broken { by: Sel::default() }],
        (ThingKind::Block, Some(When::Dies)) => vec![Trigger::Broken { by: any }, Trigger::Hit { by: Sel::default() }],
        (ThingKind::Block, Some(When::Used)) => vec![Trigger::Used, Trigger::Hit { by: any }],
        (ThingKind::Block, Some(When::Made)) => vec![Trigger::Placed, Trigger::Every { ticks: 40 }],
        (ThingKind::Block, _) => vec![Trigger::Every { ticks: 100 }, Trigger::Touched { by: living }, Trigger::Hit { by: any }],
        (ThingKind::Item, Some(When::Hit)) => vec![Trigger::Strikes { what: any }, Trigger::Used],
        (ThingKind::Item, Some(When::Eaten)) => vec![Trigger::Eaten],
        (ThingKind::Item, _) => vec![Trigger::Used, Trigger::Every { ticks: 40 }, Trigger::Strikes { what: any }],
        (ThingKind::Spell, _) => vec![Trigger::Used],
        _ => vec![],
    }
}
/// Conditions that say when ("at night", "in the rain") for a rule moved to another trigger.
fn when_conds(whens: &[When], h: &Host) -> Vec<Cond> { whens.iter().filter_map(|w| acts::when_parts(*w, None, h).1).take(3).collect() }

/// Mend a deed that did not show. `attempt` walks the ladder: 0 write the rule as said, 1.. move it to moments the
/// world really raises (keeping "at night" and the like as conditions), last: say it cannot be done.
pub fn fix_deed(c: &mut Creation, d: &Deed, miss: Miss, attempt: u8, reg: &Registry) -> Option<String> {
    let kind = c.thing().kind;
    if kind == ThingKind::Building { return None; }
    if miss == Miss::Forbidden {
        let mine = rules_for(c, d); if mine.is_empty() { for (k, _) in acts::own_props(d.act, kind) { set_prop(c, *k, 0); } if attempt > 0 { return None; } return Some("the cause was taken out".into()); }
        let rules = make::rules_mut(c)?; let mut i = 0; rules.retain(|_| { i += 1; !mine.contains(&(i - 1)) });
        return Some("the rule that did it was struck out".into());
    }
    let h = host(c, reg);
    let whens: Vec<(When, Option<Target>)> = d.whens.iter().map(|w| (*w, None)).collect();
    let mine = rules_for(c, d);
    // a property change on itself has no rule to write when nothing conditions it
    if let (Act::Mod(k, dv), Whom::Itself, true) = (d.act, d.whom, d.whens.is_empty()) { let cur = get(c, k); return if make::legal(kind, k) && set_prop(c, k, if dv > 0 { cur.max(30) } else { cur.min(10) }) { Some(format!("{} set", k.name())) } else { None }; }
    if mine.is_empty() || attempt == 0 {
        if attempt > 0 && mine.is_empty() && miss == Miss::Silent { return None; }
        // write it as said, trying each reading
        for act in std::iter::once(d.act).chain(d.alt.iter().copied()) {
            if d.act == Act::Trail && act == Act::Ooze && kind != ThingKind::Creature { continue; } // a wet patch is not a tree
            if let (Act::Mod(k, dv), Whom::Itself) = (act, d.whom) {
                let mut made = false;
                for w in &d.whens { if let Some(r) = crate::describe::self_mod(*w, None, k, dv as i16, kind, reg) { push_rule(c, r); made = true; } }
                if made { return Some("the change was tied to its moment".into()); }
                continue;
            }
            let mut cl = Clause::of(act, 55); cl.whens = whens.clone(); cl.target = target_for(d.whom); cl.ambient = d.whom == Whom::Blocks;
            let out = acts::compile(&cl, &h);
            if out.rules.is_empty() && out.drops.is_empty() { continue; }
            let n = out.rules.len();
            drop_rules(c, &mine);
            for r in out.rules { push_rule(c, r); }
            for (k, dv) in out.props { if make::legal(kind, k) { let v = (get(c, k) as i16 + dv).clamp(0, 100) as u8; set_prop(c, k, v); } }
            match c { Creation::Block(b) => b.drops.extend(out.drops), Creation::Species(s) => s.drops.extend(out.drops), _ => {} }
            return Some(if n > 0 { format!("the rule for \"{}\" was written in", act.verb()) } else { "it now drops that".into() });
        }
        if mine.is_empty() { return None; }
    }
    // something that should shine at night and does not is simply given light
    if attempt >= 2 && let Act::Mod(P::Glow, 1..) = d.act && d.whom == Whom::Itself { let cur = get(c, P::Glow); return if cur < 45 && set_prop(c, P::Glow, 45) { Some("it was given a light of its own".into()) } else { None }; }
    // the rule is there but its moment never comes: move it to one the world raises
    let ladder = live_triggers(kind, d.whens.first().copied());
    let step = (attempt as usize).saturating_sub(1);
    let trig = ladder.get(step)?.clone();
    let conds = when_conds(&d.whens, &h);
    let rules = make::rules_mut(c)?;
    let mut moved = false;
    for i in &mine {
        let Some(r) = rules.get_mut(*i) else { continue };
        let mut r2 = r.clone(); r2.on = trig.clone(); r2.chance = 10_000;
        // a rule that needs a counterpart keeps one: timers act on what is near instead
        let needs_other = r2.effects.iter().any(|e| effect_who(e) == Some(Who::Other)) || r2.conds.iter().any(|c| matches!(&c.c, Cond::Is { who: Who::Other, .. } | Cond::Prop { who: Who::Other, .. }));
        let has_other = !matches!(trig, Trigger::Every { .. } | Trigger::RandomTick | Trigger::Placed | Trigger::Born | Trigger::DayPhase(_) | Trigger::Weather(_));
        if needs_other && !has_other { continue; }
        r2.conds.retain(|c| !matches!(c.c, Cond::Is { .. }));
        for cd in &conds { if !r2.conds.iter().any(|x| x.c == *cd) { let _ = r2.conds.try_push(Condition::from(cd.clone())); } }
        if matches!(trig, Trigger::Sees { .. }) && d.whens.first() == Some(&When::Touched) { let _ = r2.conds.try_push(Condition::from(Cond::Near { what: Sel::kind(Kinds::PLAYER), r: 2, cmp: Cmp::Ge, n: 1 })); }
        if validate::rule(&mut r2, kind, reg).is_ok() { *r = r2; moved = true; }
    }
    if moved { Some(format!("moved to a moment the world really raises ({})", trigger_word(&trig))) } else if step + 1 < ladder.len() { Some(String::new()) } else { None }
}
fn effect_who(e: &Effect) -> Option<Who> { match e { Effect::Damage { who, .. } | Effect::Heal { who, .. } | Effect::ModProp { who, .. } | Effect::Push { who, .. } | Effect::Teleport { who, .. } | Effect::Transform { who, .. } | Effect::Goal { who, .. } => Some(*who), Effect::SetFlag { at: Where::Other, .. } | Effect::Feel { at: Where::Other, .. } => Some(Who::Other), _ => None } }
fn trigger_word(t: &Trigger) -> &'static str { match t { Trigger::Used => "when used", Trigger::Sees { .. } => "when you come close", Trigger::Hurt => "when hurt", Trigger::Hit { .. } => "when struck", Trigger::Every { .. } => "now and then", Trigger::Touched { .. } => "on touch", Trigger::Died { .. } => "when it dies", Trigger::Broken { .. } => "when broken", Trigger::Strikes { .. } => "with a strike", Trigger::Placed => "when placed", Trigger::Eaten => "when eaten", _ => "another moment" } }
fn push_rule(c: &mut Creation, r: Rule) { if let Some(rules) = make::rules_mut(c) { if rules.contains(&r) { return; } if rules.len() >= limits::RULES_PER_DEF { rules.pop(); } rules.insert(0, r); } }
fn drop_rules(c: &mut Creation, ix: &[usize]) { if let Some(rules) = make::rules_mut(c) { let mut i = 0; rules.retain(|_| { i += 1; !ix.contains(&(i - 1)) }); } }

// ---------------------------------------------------------------- what any thing must manage

pub fn fix_facet(c: &mut Creation, f: Facet, reg: &Registry) -> Option<String> {
    match (c, f) {
        (Creation::Species(d), Facet::Lives) => { d.props.set(P::Alive, d.props.get(P::Alive).max(35)); if d.hp > 0 && d.hp < 6 { d.hp = 6; } d.props.set(P::Aging, d.props.get(P::Aging).min(60)); d.rules.retain(|r| !r.effects.iter().any(|e| matches!(e, Effect::Damage { who: Who::Me, .. } | Effect::Consume)) || !matches!(r.on, Trigger::Every { .. } | Trigger::RandomTick | Trigger::Born)); Some("it was given the strength to live".into()) }
        (Creation::Species(d), Facet::Moves) => { let fish = d.body.plan == BodyPlan::Fish || d.habitat.in_water; if fish { d.props.set(P::Swimming, d.props.get(P::Swimming).max(60)); } d.props.set(P::Speed, d.props.get(P::Speed).max(28)); d.props.set(P::Mass, d.props.get(P::Mass).min(80)); if d.body.leg_pct < 30 && matches!(d.body.plan, BodyPlan::Quadruped | BodyPlan::Biped | BodyPlan::Bug | BodyPlan::Crab | BodyPlan::Giant | BodyPlan::Person) { d.body.leg_pct = 60; } Some("it was given legs that carry it".into()) }
        (Creation::Species(d), Facet::Fights) => { d.props.set(P::Armor, d.props.get(P::Armor).min(85)); d.hp = d.hp.min(400); d.rules.retain(|r| !(matches!(r.on, Trigger::Hurt) && r.effects.iter().any(|e| matches!(e, Effect::Heal { who: Who::Me, amount } if *amount >= 40)) && r.cooldown < 100)); Some("it can now be hurt like anything else".into()) }
        (Creation::Item(d), Facet::Hits) => { d.damage_pct = d.damage_pct.max(70); d.props.set(P::Sharp, d.props.get(P::Sharp).max(25)); d.props.set(P::Hard, d.props.get(P::Hard).max(20)); d.props.set(P::Mass, d.props.get(P::Mass).max(15)); if !matches!(d.role, ItemRole::Weapon | ItemRole::Ammo | ItemRole::Bow) { d.role = ItemRole::Weapon; } Some("it was given an edge".into()) }
        (Creation::Item(d), Facet::Digs) => { if d.tool == ToolClass::None { d.tool = ToolClass::Mine; } d.props.set(P::Hard, d.props.get(P::Hard).max(25)); d.props.set(P::Sharp, d.props.get(P::Sharp).max(25)); d.props.set(P::Mass, d.props.get(P::Mass).max(15)); Some("it was made hard enough to dig".into()) }
        (Creation::Item(d), Facet::Feeds) => { d.props.set(P::Edible, d.props.get(P::Edible).max(20)); d.props.set(P::Toxic, d.props.get(P::Toxic).min(60)); Some("it was made fit to eat".into()) }
        (Creation::Item(d), Facet::Shields) => { if d.slot == ArmorSlot::None && d.role == ItemRole::Armor { d.slot = ArmorSlot::Chest; } d.props.set(P::Armor, d.props.get(P::Armor).max(20)); d.props.set(P::Hard, d.props.get(P::Hard).max(15)); Some("it was made to turn a blow".into()) }
        (Creation::Block(d), Facet::Places) => { if d.props.get(P::Solid) < 50 && d.props.get(P::Fluid) == 0 && matches!(d.shape, Shape::Cube) { d.props.set(P::Solid, 100); } d.props.set(P::Loose, d.props.get(P::Loose).min(60)); d.props.set(P::Decay, d.props.get(P::Decay).min(70)); Some("it was made to stay where it is put".into()) }
        (c @ Creation::Spell(_), Facet::Casts) => {
            // let loose what it is made of; failing that, a light of its own
            let p = make::props(c); let h = host(c, reg);
            let act = make::payload(&p, make::Via::Spell).first().map(|x| x.0).unwrap_or(Act::Mod(P::Glow, 60));
            let out = acts::compile(&Clause::of(act, 60), &h);
            let rules = if out.rules.is_empty() { acts::compile(&Clause::of(Act::Sparkle, 60), &h).rules } else { out.rules };
            if rules.is_empty() { return None; }
            for r in rules { push_rule(c, r); }
            if let Creation::Spell(d) = c { d.power = d.power.max(30); d.range = d.range.max(6); }
            Some("it was given something to do".into())
        }
        (Creation::Building(d), f) => build::fix_facet(d, f, reg),
        _ => None,
    }
}

/// Mark on blocks people build with; rules that break things are taught to leave them be.
fn near_built() -> Cond { Cond::Near { what: Sel::tagged(Kinds::BLOCK, sym!("built")), r: 6, cmp: Cmp::Le, n: 0 } }
fn harms_blocks(e: &Effect) -> bool { matches!(e, Effect::Explode { .. } | Effect::Break { .. } | Effect::SetBlock { .. } | Effect::Spread { .. } | Effect::SetFlag { flag: Flag::Burning, on: true, .. }) }

/// A rule that hurts, burns, blows up or multiplies.
fn dangerous(r: &Rule) -> bool { r.effects.iter().any(|e| harms_blocks(e) || matches!(e, Effect::Damage { .. } | Effect::Spawn { .. })) }
/// From the second try on, a dangerous thing answers to people only: animals brushing past do not set it off.
fn people_only(r: &mut Rule) -> bool {
    let mut hit = false;
    if let Trigger::Touched { by: s } | Trigger::Hit { by: s } | Trigger::Broken { by: s } | Trigger::Sees { what: s } = &mut r.on && s.id.is_none() && (s.kinds == Kinds::LIVING || s.kinds == Kinds(0)) { *s = Sel::kind(Kinds::PLAYER); hit = true; }
    hit
}
pub fn fix_risk(c: &mut Creation, risk: Risk, pass: u8, reg: &Registry) -> Option<String> {
    let kind = c.thing().kind;
    // an explosive block is used up by its own blast, and small enough to live beside
    if matches!(risk, Risk::FoodWeb | Risk::Houses | Risk::Budget) && let Some(rules) = make::rules_mut(c) {
        for r in rules.iter_mut().filter(|r| r.effects.iter().any(|e| matches!(e, Effect::Explode { .. }))) {
            for e in r.effects.iter_mut() { if let Effect::Explode { r, power } = e { *r = (*r).min(if pass == 0 { 2 } else { 1 }); *power = (*power).min(if pass == 0 { 45 } else { 30 }); } }
            if kind == ThingKind::Block && !r.effects.iter().any(|e| matches!(e, Effect::Consume)) { let _ = r.effects.try_push(Effect::Consume); }
        }
        if pass >= 1 && matches!(kind, ThingKind::Block | ThingKind::Creature) { for r in rules.iter_mut().filter(|r| dangerous(r)) { if people_only(r) { let _ = validate::rule(r, kind, reg); } } }
    }
    match risk {
        Risk::Budget => {
            let rules = make::rules_mut(c)?; if rules.is_empty() { return None; }
            for r in rules.iter_mut() { r.cooldown = (r.cooldown.max(20) as u32 * 2).min(2400) as u16; r.chance = (r.chance / 2).max(200); if let Trigger::Every { ticks } = &mut r.on { *ticks = (*ticks).max(40).saturating_mul(2).min(2400); } for e in r.effects.iter_mut() { match e { Effect::Spread { count, .. } | Effect::Spawn { count, .. } => *count = 1, Effect::Explode { r, .. } => *r = (*r).min(3), Effect::SetBlock { at: Where::Ring { max, .. }, .. } | Effect::SetFlag { at: Where::Ring { max, .. }, .. } | Effect::Break { at: Where::Ring { max, .. }, .. } => *max = (*max).min(4), _ => {} } } r.budget = Budget { cap: r.budget.cap.min(8), regen: r.budget.regen.min(4) }; }
            Some("its rules were slowed to fit the world's budget".into())
        }
        Risk::Stops => {
            let me = c.thing().key;
            if let Some(p) = make::props_mut(c) { p.set(P::Spread, p.get(P::Spread).min(if pass == 0 { 25 } else { 8 })); p.set(P::Breeds, p.get(P::Breeds).min(if pass == 0 { 30 } else { 10 })); }
            if let Some(rules) = make::rules_mut(c) { for r in rules.iter_mut() { if r.effects.iter().any(|e| matches!(e, Effect::Spread { .. } | Effect::Spawn { .. })) {
                r.chance = r.chance.min(if pass == 0 { 1500 } else { 400 }); r.cooldown = r.cooldown.max(if pass == 0 { 400 } else { 1200 });
                for e in r.effects.iter_mut() { if let Effect::Spread { count, .. } | Effect::Spawn { count, .. } = e { *count = 1; } }
                let crowd = Cond::Near { what: Sel::key(me), r: 6, cmp: Cmp::Le, n: if kind == ThingKind::Creature { 5 } else { 12 } };
                if !r.conds.iter().any(|x| x.c == crowd) { if r.conds.is_full() { r.conds.pop(); } let _ = r.conds.try_push(Condition::from(crowd)); }
                let _ = validate::rule(r, kind, reg);
            } } }
            Some("it now stops when there is enough of it".into())
        }
        Risk::FoodWeb => {
            match c {
                Creation::Species(d) => { let p = &mut d.props; p.set(P::Aggressive, p.get(P::Aggressive).saturating_sub(if pass == 0 { 25 } else { 50 }).min(45)); p.set(P::Hunger, p.get(P::Hunger).min(40)); p.set(P::Breeds, p.get(P::Breeds).min(25)); p.set(P::Toxic, p.get(P::Toxic).min(30)); d.damage = d.damage.min(if pass == 0 { 12 } else { 6 }); p.set(P::Strength, p.get(P::Strength).min(60));
                    for r in d.rules.iter_mut() { for e in r.effects.iter_mut() { if let Effect::Damage { who, amount, .. } = e && *who != Who::Me { *amount = (*amount).min(6); } } if r.effects.iter().any(|e| matches!(e, Effect::Goal { who: Who::Me, goal: GoalKind::Attack, .. })) { r.cooldown = r.cooldown.max(400); r.chance = r.chance.min(3000); } } }
                Creation::Block(d) => { let p = &mut d.props; p.set(P::Toxic, p.get(P::Toxic).min(20)); p.set(P::Spread, p.get(P::Spread).min(15)); for r in d.rules.iter_mut() { for e in r.effects.iter_mut() { if let Effect::Damage { amount, .. } = e { *amount = (*amount).min(4); } } r.cooldown = r.cooldown.max(60); } }
                _ => return None,
            }
            Some("it was made gentler on the animals around it".into())
        }
        Risk::Houses => {
            if let Some(p) = make::props_mut(c) { p.set(P::Corrosive, p.get(P::Corrosive).min(20)); p.set(P::Explosive, p.get(P::Explosive).min(if pass == 0 { 25 } else { 0 })); if kind == ThingKind::Block || pass > 0 { p.set(P::Heat, p.get(P::Heat).min(if pass == 0 { 55 } else { 35 })); }
                if kind == ThingKind::Creature { p.set(P::Burrow, p.get(P::Burrow).min(30)); } }
            let cond = near_built();
            if let Some(rules) = make::rules_mut(c) { for r in rules.iter_mut() { if r.effects.iter().any(harms_blocks) {
                if !r.conds.iter().any(|x| x.c == cond) { if r.conds.is_full() { r.conds.pop(); } let _ = r.conds.try_push(Condition::from(cond.clone())); }
                for e in r.effects.iter_mut() { if let Effect::Explode { r: rad, power } = e { *rad = (*rad).min(if pass == 0 { 3 } else { 2 }); *power = (*power).min(if pass == 0 { 55 } else { 35 }); } }
            } } }
            Some("it was taught to leave houses alone".into())
        }
        Risk::Fair => {
            match c {
                Creation::Item(d) => { d.damage_pct = d.damage_pct.min(180); let p = &mut d.props; p.set(P::Healing, p.get(P::Healing).min(60)); p.set(P::Armor, p.get(P::Armor).min(80)); }
                Creation::Spell(d) => { d.power = d.power.min(80); d.cooldown = d.cooldown.max(40); d.sway = d.sway.max(4); }
                _ => {}
            }
            if let Some(rules) = make::rules_mut(c) { for r in rules.iter_mut() { for e in r.effects.iter_mut() { match e { Effect::Heal { amount, .. } => *amount = (*amount).min(25), Effect::Damage { amount, .. } => *amount = (*amount).min(40), Effect::ModProp { v, dur, .. } => { *v = (*v).min(60); if *dur == 0 { *v = (*v).min(15); } } _ => {} } } if r.effects.iter().any(|e| matches!(e, Effect::Heal { .. })) { r.cooldown = r.cooldown.max(100); } } }
            Some("its power was brought down to something fair".into())
        }
    }
}

// ---------------------------------------------------------------- scoring

/// One draft's result: the higher, the better. Asked-for promises count most; a safety failure sinks a draft.
pub fn score(rows: &[(promise::Src, Verdict)], repairs: usize) -> i32 {
    let mut s = 0i32;
    for (src, v) in rows {
        let (kept, broken) = match src { promise::Src::Words | promise::Src::Draft => (30, -30), promise::Src::Implied => (10, -40), promise::Src::Safety => (5, -200), promise::Src::Look => (4, -8) };
        s += match v { Verdict::Kept => kept, Verdict::Broken(_) => broken, Verdict::Untested => 0 };
    }
    s - repairs as i32 * 2
}
/// How a broken promise is told on the page: plain, a little wry, never an excuse.
pub fn leftover(text: &str, why: &str) -> String {
    let why = why.trim_end_matches('.');
    if why.is_empty() { format!("It will not \"{text}\". I tried.") } else { format!("Not kept: \"{text}\" ({why}).") }
}
