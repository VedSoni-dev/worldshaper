//! Glyph tables: what every Form, Verb and Subject costs and what it compiles to. Pure functions, no state.
//! A spell is only ever a `Rule` (instant forms) or a `Law` of `LawRule`s (lasting forms), built from the ordinary Effects.
use ws_types::*;

#[derive(Clone, Copy, Debug)]
pub struct FormInfo { pub cost: u16, pub rank: u8, /** makes a Bend (a scoped law that fades) */ pub persistent: bool, pub range: u8, pub radius: u8, /** ticks */ pub dur: u16, /** most things one cast can hit */ pub cap: u8 }
pub const fn form_info(f: SpellForm) -> FormInfo {
    use SpellForm::*;
    let (cost, rank, persistent, range, radius, dur, cap) = match f {
        Touch => (1, 0, false, 4, 0, 600, 1), Self_ => (1, 0, false, 0, 0, 600, 1), Bolt => (2, 1, false, 24, 0, 600, 1), Burst => (4, 1, false, 0, 3, 600, 12),
        Wall => (3, 2, true, 8, 4, 1200, 12), Aura => (6, 2, true, 8, 5, 2400, 16), Rain => (8, 3, true, 16, 8, 1200, 16), Kind => (12, 4, true, 16, 16, 1200, 16),
    };
    FormInfo { cost, rank, persistent, range, radius, dur, cap }
}
#[derive(Clone, Copy, Debug)]
pub struct VerbInfo { pub cost: u16, pub rank: u8, /** what a Flip miscast turns it into */ pub inverse: SpellVerb, /** true = the subject goes up */ pub up: bool }
pub const fn verb_info(v: SpellVerb) -> VerbInfo {
    use SpellVerb::*;
    let (cost, rank, inverse, up) = match v {
        Raise => (2, 0, Lower, true), Lower => (2, 0, Raise, false), Give => (3, 0, Steal, true), Steal => (3, 0, Give, false), Swap => (4, 0, Swap, false), Fix => (3, 0, Unbind, true),
        Call => (3, 0, Send, true), Send => (3, 0, Call, false), Turn => (6, 2, Turn, true), Reveal => (1, 0, Reveal, true), Bind => (5, 2, Unbind, true), Unbind => (3, 0, Bind, false),
    };
    VerbInfo { cost, rank, inverse, up }
}

/// Modifiers are tags on the spell: `long`, `wide`, `deep`, `quiet`, `slow`.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Mods { pub long: bool, pub wide: bool, pub deep: bool, pub quiet: bool, pub slow: bool }
impl Mods {
    pub fn of(tags: &[Sym]) -> Mods { Mods { long: tags.contains(&sym!("long")), wide: tags.contains(&sym!("wide")), deep: tags.contains(&sym!("deep")), quiet: tags.contains(&sym!("quiet")), slow: tags.contains(&sym!("slow")) } }
    pub fn count(self) -> u32 { self.long as u32 + self.wide as u32 + self.deep as u32 + self.quiet as u32 + self.slow as u32 }
    fn bits(self) -> u64 { self.long as u64 | (self.wide as u64) << 1 | (self.deep as u64) << 2 | (self.quiet as u64) << 3 | (self.slow as u64) << 4 }
}

/// The spell as the caster means it. Everything else about a `SpellDef` is derived from this.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Glyphs { pub form: SpellForm, pub verb: SpellVerb, pub subject: Prop, /** 25, 50, 75 or 100 */ pub power: u8, pub mods: Mods }
impl Glyphs {
    pub fn of(d: &SpellDef) -> Glyphs { Glyphs { form: d.form, verb: d.verb, subject: d.subject.unwrap_or(Prop::Heat), power: snap(d.power), mods: Mods::of(&d.tags) } }
    /// Glyph count: three plus modifiers.
    pub fn count(&self) -> u32 { 3 + self.mods.count() }
    pub fn cost(&self) -> u16 {
        let base = form_info(self.form).cost as u32 + verb_info(self.verb).cost as u32 * (self.power as u32 / 25);
        let num = base * if self.mods.long { 2 } else { 1 } * if self.mods.wide { 2 } else { 1 } * if self.mods.deep { 3 } else { 1 };
        num.div_ceil(if self.mods.deep { 2 } else { 1 }).min(250) as u16
    }
    /// Rank needed: the form, the verb, power above 50 (10 per rank) and modifiers (one at rank 2, two at rank 4).
    pub fn rank(&self) -> u8 {
        let power = (self.power.saturating_sub(50) as u32).div_ceil(10).min(5) as u8;
        let mods = match self.mods.count() { 0 => 0, 1 => 2, _ => 4 };
        form_info(self.form).rank.max(verb_info(self.verb).rank).max(power).max(mods)
    }
    /// Identity of a spell for practice and rituals. The name is not part of it.
    pub fn hash(&self) -> u64 { rng::hash2(0x5350_454C, self.form as u64 | (self.verb as u64) << 8 | (self.subject as u64) << 16 | (self.power as u64) << 24 | self.mods.bits() << 32) }
    pub fn dur(&self) -> u16 { form_info(self.form).dur * if self.mods.long { 3 } else { 1 } }
    pub fn radius(&self) -> u16 { form_info(self.form).radius as u16 * if self.mods.wide { 2 } else { 1 } }
    pub fn cap(&self) -> usize { form_info(self.form).cap as usize * if self.mods.wide { 2 } else { 1 } }
    pub fn persistent(&self) -> bool { form_info(self.form).persistent || self.verb == SpellVerb::Bind }
    pub fn up(&self) -> bool { verb_info(self.verb).up }
    /// Call, Send and Reveal only reach things that already have the subject.
    pub fn picky(&self) -> bool { matches!(self.verb, SpellVerb::Call | SpellVerb::Send | SpellVerb::Reveal) }
}
pub fn snap(power: u8) -> u8 { (power.max(1).div_ceil(25) * 25).min(100) }
/// How much of the subject something needs before Call, Send or Reveal notices it.
pub const NOTICE: u8 = 40;

/// The property a "wrong noun" miscast slides to, and what Swap trades the subject for.
pub fn kin(p: Prop) -> Prop {
    use Prop::*;
    match p {
        Heat => Wet, Wet => Cold, Cold => Brittle, Glow => Loud, Loud => Glow, Growth => Decay, Decay => Growth, Mass => Levity, Levity => Mass, Size => Speed, Speed => Size,
        Fearful => Hunger, Hunger => Fearful, Hard => Sticky, Sticky => Slick, Slick => Bouncy, Healing => Toxic, Toxic => Healing, Aggressive => Tameable, Tameable => Aggressive,
        Charm => Dread, Dread => Charm, Magic => Charged, Charged => Magic, Sacred => Value, Alive => Aging, Curious => Stealth, Social => Loud,
        _ => Prop::from_index(p as u8 ^ 1).filter(|k| *k != p).unwrap_or(Heat),
    }
}
/// 0xRRGGBB. Scars, motes and the spell icon use it.
pub fn color(p: Prop) -> u32 {
    use Prop::*;
    match p {
        Heat | Flammable | Fuel | Explosive => 0xE8703A, Cold | Freezable => 0x9FD4E8, Wet | Fluid | Thirsty => 0x4F93C9, Glow | Sunfed => 0xF3D98B, Growth | Fertile | Spread | Alive => 0x7FB069, Healing | Edible => 0xF2A7B5,
        Decay | Toxic | Corrosive | Aging => 0x8A7F4B, Charged | Conductive => 0xC9B8F5, Hard | Solid | Armor | Mass => 0x9A9488, Levity | Flying | Jump | Buoyant => 0xCFE8F2, Fearful | Dread | Nocturnal | Stealth => 0x5B4B7A,
        Aggressive | Strength | Sharp => 0xC2452D, Hunger => 0xD9A066, Charm | Tameable | Social | Sacred => 0xF0B45C, Magic => 0x6FC7B5, Loud => 0xE3C16F, Sticky | Slick => 0xB88A5A, Speed | Swimming => 0x7FD1C7,
        _ => { let h = rng::hash2(0xC010, p as u64); 0x808080 | (h as u32 & 0x7F7F7F) }
    }
}
/// Key of the particle effect a subject shows.
pub fn fx(p: Prop) -> Sym {
    use Prop::*;
    match p {
        Heat | Flammable | Fuel | Explosive => sym!("spark"), Cold | Freezable => sym!("frost"), Wet | Fluid | Thirsty => sym!("splash"), Growth | Fertile | Spread | Alive | Sunfed => sym!("petals"), Healing => sym!("heal"),
        Decay | Toxic | Corrosive | Aging => sym!("poison"), Charged | Conductive => sym!("shock"), Hard | Solid | Armor | Brittle | Loose => sym!("crumble"), Fearful | Dread => sym!("tears"), Aggressive => sym!("anger"),
        Charm | Tameable | Social => sym!("hearts"), Glow | Magic | Sacred => sym!("glow_motes"), Levity | Mass | Flying => sym!("dust"), Loud => sym!("stars"), _ => sym!("ripple"),
    }
}
/// Words a village belief may use for a subject ("the moon is a god" strengthens Glow).
pub fn concepts(p: Prop) -> &'static [&'static str] {
    use Prop::*;
    match p {
        Glow => &["moon", "sun", "star", "light", "glow", "lumen", "lantern"], Wet => &["rain", "water", "river", "sea", "wet"], Heat => &["fire", "sun", "ember", "heat", "hearth"], Cold => &["snow", "ice", "winter", "frost", "cold"],
        Growth | Fertile | Spread => &["harvest", "tree", "green", "crop", "growth", "seed"], Alive | Healing => &["life", "heal", "birth"], Decay | Toxic | Aging => &["death", "rot", "decay", "grave"],
        Fearful | Dread => &["dark", "night", "fear", "dread"], Sacred => &["god", "sacred", "shrine"], Charged => &["storm", "lightning"], Levity | Flying => &["sky", "wind", "bird"], Hard | Solid => &["stone", "mountain"],
        Magic => &["magic", "spell"], Loud => &["bell", "song"], Aggressive => &["wolf", "war"], Charm | Tameable | Social => &["love", "friend"], _ => &[],
    }
}
/// Weather a Rain cast calls, by what it does to which subject.
pub fn weather(g: &Glyphs) -> Option<WeatherKind> {
    use Prop::*;
    if g.form != SpellForm::Rain { return None; }
    match (g.subject, g.up()) { (Wet, true) => Some(WeatherKind::Rain), (Wet, false) | (Heat, true) | (Cold, false) => Some(WeatherKind::Clear), (Cold, true) | (Heat, false) => Some(WeatherKind::Snow), (Charged, true) => Some(WeatherKind::Storm), (Glow, false) | (Stealth, true) => Some(WeatherKind::Fog), (Decay, true) => Some(WeatherKind::Ash), _ => None }
}

type Guard = Option<(Prop, Cmp, u8)>;
/// What moving a subject does to a block (blocks have no per-cell properties: they change flag, level or form).
/// In priority order; the guard says which blocks it can work on. `at` is filled in by the caller.
fn block_effects(p: Prop, up: bool, power: u8) -> ArrayVec<(Effect, Guard), 2> {
    use Prop::*;
    let at = Where::Target; let mut v = ArrayVec::new();
    let form = |f: Form| Effect::SetBlock { at: Where::Target, to: BlockRef::Form(f) };
    let flag = |flag: Flag, on: bool| Effect::SetFlag { at: Where::Target, flag, on };
    match (p, up) {
        (Heat, true) | (Cold, false) => { v.push((form(Form::Melted), Some((Meltable, Cmp::Ge, 1)))); if p == Heat && power >= 50 { v.push((flag(Flag::Burning, true), Some((Flammable, Cmp::Ge, 1)))); } }
        (Heat, false) | (Cold, true) => { v.push((flag(Flag::Burning, false), None)); if power >= 50 { v.insert(0, (form(Form::Frozen), Some((Freezable, Cmp::Ge, 1)))); } }
        (Wet, true) => { if power >= 50 { v.push((form(Form::Soaked), Some((Porous, Cmp::Ge, 1)))); } v.push((flag(Flag::Wet, true), None)); }
        (Wet, false) => { v.push((flag(Flag::Wet, false), None)); }
        (Growth | Fertile | Alive | Healing | Spread | Sunfed, true) => v.push((Effect::SetLevel { at, delta: (power / 12).clamp(1, 8) as i8 }, Some((Growth, Cmp::Ge, 1)))),
        (Growth | Fertile | Alive | Healing | Spread | Sunfed, false) => v.push((form(Form::Withered), Some((Alive, Cmp::Ge, 1)))),
        (Decay | Toxic | Aging, true) => v.push((form(Form::Rotted), Some((Decay, Cmp::Ge, 1)))),
        (Charged | Conductive, _) => v.push((flag(Flag::Charged, up), None)),
        (Flammable | Fuel | Explosive, true) if power >= 75 => v.push((flag(Flag::Burning, true), Some((Flammable, Cmp::Ge, 1)))),
        (Flammable | Fuel | Explosive, false) => v.push((flag(Flag::Burning, false), None)),
        (Hard | Solid | Armor, false) | (Brittle | Loose, true) if power >= 75 => v.push((Effect::Break { at, drop: true }, Some((Hard, Cmp::Lt, 90)))),
        (Magic | Sacred | Dread | Charm, _) => v.push((flag(Flag::Hexed, up), None)),
        _ => {}
    }
    v
}
/// What Turn makes of a block.
fn turn_form(p: Prop, inverse: bool) -> Option<(Form, Guard)> {
    use Prop::*;
    Some(match (p, inverse) {
        (Heat, false) | (Cold, true) => (Form::Melted, Some((Meltable, Cmp::Ge, 1))), (Cold, false) | (Heat, true) => (Form::Frozen, Some((Freezable, Cmp::Ge, 1))),
        (Wet, false) => (Form::Soaked, Some((Porous, Cmp::Ge, 1))), (Wet, true) => (Form::Dried, None),
        (Growth | Alive | Fertile, false) | (Decay, true) => (Form::Grown, Some((Alive, Cmp::Ge, 1))), (Decay, false) => (Form::Rotted, Some((Decay, Cmp::Ge, 1))), (Growth | Alive | Fertile, true) => (Form::Withered, Some((Alive, Cmp::Ge, 1))),
        (Flammable | Fuel, false) => (Form::Burnt, Some((Flammable, Cmp::Ge, 1))),
        _ => return None,
    })
}
fn blockwise(g: &Glyphs, power: u8) -> ArrayVec<(Effect, Guard), 2> {
    use SpellVerb::*;
    let mut v = ArrayVec::new();
    match g.verb {
        Raise | Give | Bind => v = block_effects(g.subject, true, power), Lower | Steal | Swap => v = block_effects(g.subject, false, power),
        Turn => if let Some((f, guard)) = turn_form(g.subject, false) { v.push((Effect::SetBlock { at: Where::Target, to: BlockRef::Form(f) }, guard)); },
        Fix => v.push((Effect::SetFlag { at: Where::Target, flag: Flag::Hexed, on: true }, None)), Unbind => v.push((Effect::SetFlag { at: Where::Target, flag: Flag::Hexed, on: false }, None)),
        Call | Send | Reveal => {}
    }
    v
}
fn rehost(e: Effect) -> Effect {
    match e { Effect::SetBlock { to, .. } => Effect::SetBlock { at: Where::Here, to }, Effect::SetFlag { flag, on, .. } => Effect::SetFlag { at: Where::Here, flag, on }, Effect::SetLevel { delta, .. } => Effect::SetLevel { at: Where::Here, delta }, Effect::Break { drop, .. } => Effect::Break { at: Where::Here, drop }, e => e }
}

/// What a cast is aimed at when its rule is built.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Aim { /** not known yet (the stored definition, or a mixed burst): one rule per kind of target */ Any, /** `cur` = the subject's present value on it, when known */ Living { cur: Option<u8> }, Block(Props), /** Self casts and backwash */ Caster { cur: Option<u8> } }

fn living(g: &Glyphs, power: u8, who: Who, dur: u16, cur: Option<u8>) -> ArrayVec<Effect, 4> {
    use SpellVerb::*;
    let (s, half, quarter) = (g.subject, (power / 2).max(1), (power / 4).max(1)); let own = who == Who::Me;
    let m = |who: Who, prop: Prop, op: Math, v: u8, dur: u16| Effect::ModProp { who, prop, op, v, dur: dur.max(1) };
    let mut v = ArrayVec::new();
    match g.verb {
        Raise | Bind => { if s == Prop::Healing { v.push(Effect::Heal { who, amount: (power / 5).max(1) }); } v.push(m(who, s, Math::Add, half, if g.verb == Bind { dur.saturating_mul(3) } else { dur })); }
        Lower => { if s == Prop::Alive { v.push(Effect::Damage { who, amount: (power / 10).max(1), kind: DamageKind::Magic }); } v.push(m(who, s, Math::Sub, half, dur)); }
        Give => { if matches!(s, Prop::Alive | Prop::Healing) { v.push(Effect::Heal { who, amount: (power / 5).max(1) }); } v.push(m(who, s, Math::Add, half, dur)); if !own { v.push(m(Who::Me, s, Math::Sub, quarter, dur)); } }
        Steal => { if s == Prop::Alive && !own { v.push(Effect::Damage { who, amount: (power / 10).max(1), kind: DamageKind::Magic }); v.push(Effect::Heal { who: Who::Me, amount: (power / 10).max(1) }); }
            v.push(m(who, s, Math::Sub, half, dur)); if !own { v.push(m(Who::Me, s, Math::Add, quarter, dur)); } }
        Swap => { v.push(m(who, s, Math::Sub, half, dur)); v.push(m(who, kin(s), Math::Add, half, dur)); }
        Fix => v.push(match cur { Some(c) => m(who, s, Math::Set, c, dur.saturating_mul(3)), None => m(who, s, Math::Max, half, dur.saturating_mul(3)) }),
        Call if !own => { v.push(Effect::Push { who, dir: PushDir::Toward, force: half.max(10) }); v.push(Effect::Goal { who, goal: GoalKind::Follow, toward: Who::Me, dur: 200 }); }
        Send if !own => { v.push(Effect::Push { who, dir: PushDir::Away, force: half.max(10) }); v.push(Effect::Goal { who, goal: GoalKind::Flee, toward: Who::Me, dur: 200 }); }
        Turn => v.push(m(who, s, Math::Set, power, dur)),
        Unbind => v.push(Effect::SetFlag { at: if own { Where::Here } else { Where::Target }, flag: Flag::Hexed, on: false }),
        Call | Send | Reveal => {}
    }
    v
}
fn used(conds: &[Cond], mut effects: ArrayVec<Effect, 4>, g: &Glyphs, quiet: bool) -> Rule {
    if !effects.is_full() { effects.push(Effect::Fx { fx: fx(g.subject), sound: if quiet { Sym::NONE } else { sym!("cast") } }); }
    Rule { id: Sym::NONE, on: Trigger::Used, conds: conds.iter().cloned().map(Condition::from).collect(), effects, chance: 10_000, cooldown: 10, budget: Budget { cap: form_info(g.form).cap.max(8), regen: 60 } }
}
/// The rules one cast runs, at effective `power`. `Who::Me` is always the caster, `Who::Target` / `Where::Target` the thing hit.
pub fn rules(g: &Glyphs, power: u8, aim: Aim) -> Vec<Rule> {
    let dur = g.dur(); let mut out = Vec::new(); let quiet = g.mods.quiet;
    let noticed = Cond::Prop { who: Who::Target, prop: g.subject, cmp: Cmp::Ge, v: NOTICE };
    match aim {
        Aim::Caster { cur } => out.push(used(&[], living(g, power, Who::Me, dur, cur), g, quiet)),
        Aim::Living { cur } => out.push(used(if g.picky() { std::slice::from_ref(&noticed) } else { &[] }, living(g, power, Who::Target, dur, cur), g, quiet)),
        Aim::Block(props) => { if let Some((e, _)) = blockwise(g, power).into_iter().find(|(_, guard)| guard.is_none_or(|(p, c, v)| c.test(props.get(p), v))) { let mut fx = ArrayVec::new(); fx.push(e); out.push(used(&[], fx, g, quiet)); } }
        Aim::Any => {
            let is_living = Cond::Is { who: Who::Target, sel: Sel::kind(Kinds::LIVING) };
            if g.picky() { out.push(used(&[is_living, noticed], living(g, power, Who::Target, dur, None), g, quiet)); } else { out.push(used(&[is_living], living(g, power, Who::Target, dur, None), g, quiet)); }
            for (e, guard) in blockwise(g, power) { let mut sel = Sel::kind(Kinds::BLOCK); if let Some((p, c, v)) = guard { sel = sel.needs(p, c, v); } let mut fx = ArrayVec::new(); fx.push(e); out.push(used(&[Cond::Is { who: Who::Target, sel }], fx, g, quiet)); }
        }
    }
    out
}
/// True when this cast can do anything at all to a block with these properties.
pub fn works_on_block(g: &Glyphs, power: u8, props: &Props) -> bool { blockwise(g, power).iter().any(|(_, guard)| guard.is_none_or(|(p, c, v)| c.test(props.get(p), v))) }

/// Who a lasting spell lives on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize, Default)]
pub enum Host { /** every living thing and every block it can work on */ #[default] Any, /** one species or one block */ Key(Kinds, Sym), /** all of a kind: villagers, the player */ Kinds(Kinds) }
/// The rules of a Bend: a spell held in a place. Living things inside get a short timed change every `every` ticks,
/// so it fades as they leave; blocks change on random ticks.
pub fn bend_rules(g: &Glyphs, power: u8, host: Host, every: u16, hold: u16) -> Vec<LawRule> {
    use SpellVerb::*;
    let (s, half) = (g.subject, (power / 2).max(1)); let mut out = Vec::new();
    let m = |prop: Prop, op: Math, v: u8| Effect::ModProp { who: Who::Me, prop, op, v, dur: hold.max(1) };
    let sel = match host { Host::Any => Some(Sel::kind(Kinds::LIVING)), Host::Kinds(k) if k.0 & Kinds::LIVING.0 != 0 => Some(Sel::kind(k)), Host::Key(k, id) if k.0 & Kinds::LIVING.0 != 0 => Some(Sel { kinds: k, id, ..Default::default() }), _ => None };
    if let Some(sel) = sel {
        let mut e: ArrayVec<Effect, 4> = ArrayVec::new();
        match g.verb {
            Raise | Give | Bind => { e.push(m(s, Math::Add, half)); if s == Prop::Healing { e.push(Effect::Heal { who: Who::Me, amount: 1 }); } }
            Lower | Steal => { e.push(m(s, Math::Sub, half)); if s == Prop::Alive { e.push(Effect::Damage { who: Who::Me, amount: 1, kind: DamageKind::Magic }); } }
            Swap => { e.push(m(s, Math::Sub, half)); e.push(m(kin(s), Math::Add, half)); }
            Fix => e.push(m(s, Math::Max, half)), Turn => e.push(m(s, Math::Set, power)),
            Call => { e.push(Effect::Goal { who: Who::Me, goal: GoalKind::Wander, toward: Who::Me, dur: hold.max(40) }); e.push(Effect::Feel { at: Where::Here, mood: Mood::Curiosity, delta: 1 }); }
            Send => e.push(Effect::Goal { who: Who::Me, goal: GoalKind::Flee, toward: Who::Me, dur: hold.max(40) }),
            Reveal => e.push(Effect::Fx { fx: sym!("glow_motes"), sound: Sym::NONE }), Unbind => e.push(m(Prop::Magic, Math::Sub, half)),
        }
        let sel = if g.picky() { sel.needs(s, Cmp::Ge, NOTICE) } else { sel };
        out.push(LawRule { host: sel, rule: Rule { id: Sym::NONE, on: Trigger::Every { ticks: every.max(limits::MIN_EVERY) }, conds: ArrayVec::new(), effects: e, chance: 10_000, cooldown: 0, budget: Budget::default() } });
    }
    let block = match host { Host::Any => Some(Sym::NONE), Host::Key(k, id) if k == Kinds::BLOCK => Some(id), _ => None };
    if let Some(id) = block { for (e, guard) in blockwise(g, power) {
        let mut sel = Sel { kinds: Kinds::BLOCK, id, ..Default::default() }; if let Some((p, c, v)) = guard { sel = sel.needs(p, c, v); }
        let mut fx: ArrayVec<Effect, 4> = ArrayVec::new(); fx.push(rehost(e));
        out.push(LawRule { host: sel, rule: Rule { id: Sym::NONE, on: Trigger::RandomTick, conds: ArrayVec::new(), effects: fx, chance: 2500, cooldown: 0, budget: Budget { cap: 8, regen: 8 } } });
    } }
    if out.is_empty() { // nothing it can change: it still shows where it is
        let mut fx: ArrayVec<Effect, 4> = ArrayVec::new(); fx.push(Effect::Fx { fx: self::fx(s), sound: Sym::NONE });
        out.push(LawRule { host: Sel::kind(Kinds::LIVING), rule: Rule { id: Sym::NONE, on: Trigger::Every { ticks: 100 }, conds: ArrayVec::new(), effects: fx, chance: 10_000, cooldown: 0, budget: Budget::default() } });
    }
    out
}

/// Plain words for what a cast does, with the real numbers: "Heat +12".
pub fn effect_words(g: &Glyphs, power: u8) -> String {
    use SpellVerb::*;
    let (s, half) = (g.subject.name(), (power / 2).max(1));
    match g.verb {
        Raise if g.subject == Prop::Healing => format!("heals {}, {s} +{half}", (power / 5).max(1)), Lower if g.subject == Prop::Alive => format!("hurts {}, {s} -{half}", (power / 10).max(1)),
        Steal if g.subject == Prop::Alive => format!("takes {} health for the caster, {s} -{half}", (power / 10).max(1)),
        Raise => format!("{s} +{half}"), Lower => format!("{s} -{half}"), Give => format!("{s} +{half}, paid for by the caster"), Steal => format!("{s} -{half}, kept by the caster"), Swap => format!("{half} {s} traded for {}", kin(g.subject).name()),
        Fix => format!("{s} held still"), Call => format!("anything with {s} is drawn in"), Send => format!("anything with {s} is driven off"), Turn => format!("{s} set to {power}"), Reveal => format!("everything with {s} shows itself"),
        Bind => format!("{s} +{half}, tied to the place"), Unbind => "the knots of other spells loosen".to_string(),
    }
}
/// What a block effect looks like to someone standing there.
pub fn block_words(e: &Effect) -> String {
    match e {
        Effect::SetBlock { to: BlockRef::Form(f), .. } => match f { Form::Melted => "it melts", Form::Frozen => "it freezes", Form::Soaked => "it soaks through", Form::Dried => "it dries out", Form::Grown => "it grows up all at once", Form::Withered => "it withers", Form::Rotted => "it rots", Form::Burnt => "it burns away" }.to_string(),
        Effect::SetFlag { flag, on, .. } => match (flag, on) { (Flag::Burning, true) => "it catches fire", (Flag::Burning, false) => "the fire goes out", (Flag::Wet, true) => "it is wet through", (Flag::Wet, false) => "it dries", (Flag::Charged, true) => "it hums with charge", (Flag::Charged, false) => "the charge drains away", (Flag::Hexed, true) => "it is marked", (Flag::Hexed, false) => "the mark lifts" }.to_string(),
        Effect::SetLevel { delta, .. } => format!("it grows {delta} stage{}", if *delta == 1 { "" } else { "s" }), Effect::Break { .. } => "it crumbles".to_string(), _ => "it changes".to_string(),
    }
}
/// The three-glyph sentence, used when a spell has no name.
pub fn sentence(g: &Glyphs) -> String { format!("{} {} {}", g.form.label(), g.verb.label(), g.subject.name()) }

/// Fill in everything derived: key, name, cost, reach and the rules, and the subject's colour unless the data gives the spell its own. Idempotent.
pub fn compile(d: &mut SpellDef) {
    if super::words::is(d) { super::words::compile(d); return; }
    let g = Glyphs::of(d); let f = form_info(g.form);
    d.subject = Some(g.subject); d.power = g.power;
    if d.name.is_empty() { d.name = sentence(&g); }
    if d.key.is_none() { d.key = Sym::slug(&d.name); }
    if d.lore.is_empty() { d.lore = format!("{}: {}.", sentence(&g), effect_words(&g, g.power)); }
    d.sway = g.cost().min(255) as u8; d.range = f.range; d.radius = g.radius().min(8) as u8; d.cooldown = 10; if d.color == 0 { d.color = color(g.subject); }
    if d.props == Props::EMPTY { d.props = Props::of(&[(Prop::Magic, 50)]); }
    d.rules = rules(&g, g.power, if g.form == SpellForm::Self_ { Aim::Caster { cur: None } } else { Aim::Any });
}
