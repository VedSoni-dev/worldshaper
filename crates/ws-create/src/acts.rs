//! Behaviour atoms. Every verb in the lexicon, every reaction and every "makes X happy" becomes rules here,
//! so one table decides what a behaviour looks like on a block, a creature, an item or a spell.
use serde::Deserialize;
use ws_types::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Deserialize)]
pub enum Act {
    Explode, Ignite, Freeze, Shock, Poison, Heal, Harm, Push, Launch, Pull, Teleport, Sing, Howl, Fertilize, Spread, Spawn, Drop, Eat, Steal,
    Follow, Flee, Hunt, Guard, Melt, Corrode, Soak, Douse, Cheer, Scare, Anger, Sadden, Awe, Sleep, Transform, Break, Rain, Storm, Snow, Fog, Clear,
    Wither, Trail, Vanish, Worship, Split, Hop, Sparkle, Smoke, Steam, Thump, Chime, Bloom, Ooze, Pack, Haunt, Halo, Thorn, Squeak, Befriend, Die, Absorb,
    /// Raise or lower one property of someone else for a while ("makes you fast").
    Mod(Prop, i8),
}

/// A trigger phrase: "when touched", "at night", "in the rain".
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Deserialize)]
pub enum When { Touched, Hit, Used, Eaten, Dies, Hurt, Made, Kills, Sees, Near, Hears, Night, Day, Dawn, Dusk, Noon, Midnight, Moonrise, Rain, Storm, Snow, Fog, Clear, Dark, Lit, Wet, Burning, Charged, Deep, High, Alone, Weak, Always }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style { /** needs someone to act on */ Directed, /** creatures reacting to what they see */ Seeker, /** happens around it */ Ambient, /** happens once at a moment */ OneShot }

#[derive(Clone, Debug, Default)]
pub struct Target { pub sel: Sel, /** an existing thing to spawn, drop or turn into */ pub thing: Option<Thing>, pub label: String, pub who: Option<Who>, /** beings (true) or blocks and items (false) */ pub living: bool, /** blocks: creatures cannot see them, only be near them */ pub block: bool }

#[derive(Clone, Debug)]
pub struct Clause { pub act: Act, pub whens: Vec<(When, Option<Target>)>, pub target: Option<Target>, pub into: Option<Target>, /** 0..=100, 50 = plain */ pub power: u8, /** per 10_000, 0 = the act's own */ pub chance: u16, /** "exploding chicken": fires at the end of its life */ pub participle: bool, /** happens around it now and then instead of to a victim */ pub ambient: bool, /** the verb as typed, for the notes */ pub said: String }
impl Clause { pub fn of(act: Act, power: u8) -> Self { Clause { act, whens: vec![], target: None, into: None, power, chance: 0, participle: false, ambient: false, said: String::new() } } pub fn when(mut self, w: When) -> Self { self.whens.push((w, None)); self } pub fn at(mut self, t: Target) -> Self { self.target = Some(t); self } }

pub struct Host<'a> { pub kind: ThingKind, pub role: ItemRole, pub slot: ArmorSlot, pub form: SpellForm, pub radius: u8, pub reg: &'a Registry }

#[derive(Default, Debug)]
pub struct Out { pub rules: Vec<Rule>, pub props: Vec<(Prop, i16)>, pub drops: Vec<DropDef>, /** "explodes when touched" */ pub say: String, /** why nothing was made */ pub fail: String }

#[derive(Clone, Copy, PartialEq, Eq, Debug)] enum Ctr { Other, Target, Owner, Me, None }
#[derive(Clone, Copy, PartialEq, Eq, Debug)] enum Mode { Direct(Who), Area }

/// What "makes them X" does: the doing is theirs, the cause is ours ("makes animals follow me").
pub fn caused(a: Act) -> Act { match a { Act::Follow => Act::Befriend, Act::Flee => Act::Scare, Act::Hunt => Act::Anger, Act::Worship => Act::Awe, a => a } }
pub fn living() -> Sel { Sel::kind(Kinds::LIVING) }
pub fn beings() -> Sel { Sel::kind(Kinds(6)) }
pub fn blocks() -> Sel { Sel::kind(Kinds::BLOCK) }
fn fx(f: &str, s: &str) -> Effect { Effect::Fx { fx: Sym::new(f), sound: Sym::new(s) } }
fn at_of(w: Who) -> Where { match w { Who::Other => Where::Other, Who::Target => Where::Target, _ => Where::Here } }
fn ring(r: u8, sel: Sel, max: u8) -> Where { Where::Ring { r, sel, max } }

impl Act {
    pub fn style(self) -> Style {
        use Act::*;
        match self {
            Ignite | Freeze | Shock | Poison | Heal | Harm | Push | Launch | Pull | Sleep | Thump | Thorn | Befriend | Mod(..) => Style::Directed,
            Follow | Flee | Hunt | Guard | Steal | Worship => Style::Seeker,
            Explode | Vanish | Split | Teleport | Die => Style::OneShot,
            _ => Style::Ambient,
        }
    }
    /// Can work on the surroundings without a single victim.
    fn has_area(self) -> bool { use Act::*; matches!(self, Ignite | Freeze | Shock | Thump | Flee | Worship | Guard) || self.style() == Style::Ambient || self.style() == Style::OneShot }
    fn harmful(self) -> bool { use Act::*; matches!(self, Ignite | Freeze | Shock | Poison | Harm | Push | Launch | Thump | Thorn | Explode | Scare | Anger | Sadden | Wither | Corrode | Haunt) || matches!(self, Mod(p, v) if (v < 0) != matches!(p, Prop::Aggressive | Prop::Fearful | Prop::Hunger | Prop::Mass | Prop::Toxic | Prop::Dread)) }
    /// Good for whoever receives it, so a tool or charm gives it to its owner rather than its victim.
    fn benign(self) -> bool { matches!(self, Act::Heal) || (matches!(self, Act::Mod(..)) && !self.harmful()) }
    /// What the host itself gains.
    fn own_props(self, kind: ThingKind) -> &'static [(Prop, i16)] {
        use {Act::*, Prop as P};
        if kind == ThingKind::Spell { return &[(P::Magic, 10)]; }
        let being = kind == ThingKind::Creature;
        match self {
            Explode => &[(P::Explosive, 25)], Ignite if kind != ThingKind::Item => &[(P::Heat, 30)], Freeze if kind != ThingKind::Item => &[(P::Cold, 30)], Shock => &[(P::Conductive, 30)], Poison if being => &[(P::Toxic, 20)],
            Heal if kind != ThingKind::Item => &[(P::Healing, 20)], Sing => &[(P::Loud, 25), (P::Charm, 15)], Howl => &[(P::Loud, 40)], Cheer => &[(P::Charm, 30)], Scare | Haunt => &[(P::Dread, 30)], Awe | Halo => &[(P::Sacred, 30)],
            Hunt => &[(P::Aggressive, 30), (P::Senses, 15)], Flee => &[(P::Fearful, 35)], Eat => &[(P::Hunger, 25)], Steal => &[(P::Curious, 35), (P::Smart, 25), (P::Stealth, 15)], Follow => &[(P::Social, 20), (P::Curious, 20)], Guard => &[(P::Social, 25), (P::Strength, 10)], Worship => &[(P::Smart, 15)],
            Melt => &[(P::Heat, 40)], Absorb if kind == ThingKind::Block => &[(P::Porous, 40)], Corrode => &[(P::Corrosive, 30)], Soak => &[(P::Wet, 40)], Douse => &[(P::Wet, 30)], Wither => &[(P::Dread, 10)], Fertilize => &[(P::Fertile, 30)], Spread => &[(P::Alive, 20), (P::Spread, 25)],
            Teleport | Transform | Rain | Storm | Snow | Fog | Clear => &[(P::Magic, 20)], Vanish => &[(P::Stealth, 20)], Hop => &[(P::Bouncy, 30), (P::Jump, 20)], Sparkle => &[(P::Charm, 15)], Befriend => &[(P::Tameable, 30), (P::Social, 20)], Thorn => &[(P::Sharp, 20)],
            _ => &[],
        }
    }
    pub fn verb(self) -> &'static str {
        use Act::*;
        match self {
            Explode => "explodes", Ignite => "sets fire to", Freeze => "freezes", Shock => "shocks", Poison => "poisons", Heal => "heals", Harm => "hurts", Push => "knocks back", Launch => "throws into the air", Pull => "pulls in", Teleport => "teleports",
            Sing => "sings", Howl => "howls", Fertilize => "makes things grow", Spread => "spreads over", Spawn => "brings forth", Drop => "drops", Eat => "eats", Steal => "steals", Follow => "follows", Flee => "runs from", Hunt => "hunts", Guard => "guards",
            Melt => "melts", Corrode => "eats away", Soak => "soaks", Douse => "puts out fires", Cheer => "cheers up", Scare => "frightens", Anger => "angers", Sadden => "saddens", Awe => "fills with awe", Sleep => "puts to sleep", Transform => "turns", Break => "breaks",
            Rain => "calls rain", Storm => "calls a storm", Snow => "calls snow", Fog => "calls fog", Clear => "clears the sky", Wither => "withers", Trail => "leaves a trail of", Vanish => "vanishes", Worship => "worships", Split => "splits in two", Hop => "hops", Sparkle => "sparkles",
            Smoke => "smoulders", Steam => "steams", Thump => "bounces away", Chime => "rings", Bloom => "blooms", Ooze => "leaves a wet trail", Pack => "calls its kin", Haunt => "haunts", Halo => "blesses", Thorn => "pricks", Squeak => "squeaks", Befriend => "befriends", Die => "dies", Absorb => "soaks up",
            Mod(p, v) => mod_verb(p, v),
        }
    }
}
fn mod_verb(p: Prop, v: i8) -> &'static str {
    use Prop as P;
    match (p, v > 0) {
        (P::Speed, true) => "quickens", (P::Speed, false) => "slows", (P::Size, true) => "enlarges", (P::Size, false) => "shrinks", (P::Levity, true) => "lifts", (P::Levity, false) => "burdens", (P::Flying, true) => "gives flight to",
        (P::Strength, true) => "strengthens", (P::Strength, false) => "weakens", (P::Armor, true) => "shields", (P::Armor, false) => "softens", (P::Stealth, true) => "hides", (P::Glow, true) => "brightens", (P::Glow, false) => "dims",
        (P::Aggressive, false) => "calms", (P::Aggressive, true) => "enrages", (P::Fearful, false) => "emboldens", (P::Fearful, true) => "unnerves", (P::Jump, true) => "gives a spring to", (P::Bouncy, true) => "puts a bounce in", (P::Swimming, true) => "gives gills to",
        (P::Senses, true) => "sharpens the senses of", (P::Senses, false) => "blinds", (P::Smart, true) => "sharpens the wits of", (P::Smart, false) => "befuddles", (P::Hunger, true) => "starves", (P::Hunger, false) => "feeds", (P::Mass, true) => "burdens", (P::Mass, false) => "lightens",
        (_, true) => "changes", (_, false) => "drains",
    }
}

impl When {
    pub fn label(self, t: &str, kind: ThingKind) -> String {
        use When::*;
        let t = if t.is_empty() { "something" } else { t };
        match self {
            Touched => "when touched".into(), Hit => if kind == ThingKind::Item { "when it strikes".into() } else { "when struck".into() }, Used => "when used".into(), Eaten => "when eaten".into(),
            Dies => if kind == ThingKind::Creature { "when it dies".into() } else { "when broken".into() }, Hurt => "when hurt".into(), Made => if kind == ThingKind::Creature { "when born".into() } else { "when placed".into() }, Kills => "when it kills".into(),
            Sees => format!("when it sees {t}"), Near => format!("near {t}"), Hears => "when it hears a noise".into(), Night => "at night".into(), Day => "by day".into(), Dawn => "at dawn".into(), Dusk => "at dusk".into(), Noon => "at noon".into(), Midnight => "at midnight".into(), Moonrise => "at moonrise".into(),
            Rain => "in the rain".into(), Storm => "in storms".into(), Snow => "in the snow".into(), Fog => "in fog".into(), Clear => "under clear skies".into(), Dark => "in the dark".into(), Lit => "in the light".into(), Wet => "when wet".into(), Burning => "when on fire".into(), Charged => "when charged".into(),
            Deep => "deep underground".into(), High => "up high".into(), Alone => "when alone".into(), Weak => "when badly hurt".into(), Always => "all the time".into(),
        }
    }
    fn phase(self) -> Option<Phase> { use When::*; Some(match self { Night => Phase::Night, Day => Phase::Day, Dawn => Phase::Dawn, Dusk => Phase::Dusk, Noon => Phase::Noon, Midnight => Phase::Midnight, Moonrise => Phase::Moonrise, _ => return None }) }
    fn weather(self) -> Option<WeatherKind> { use When::*; Some(match self { Rain => WeatherKind::Rain, Storm => WeatherKind::Storm, Snow => WeatherKind::Snow, Fog => WeatherKind::Fog, Clear => WeatherKind::Clear, _ => return None }) }
    fn flag(self) -> Option<Flag> { use When::*; Some(match self { Wet => Flag::Wet, Burning => Flag::Burning, Charged => Flag::Charged, _ => return None }) }
    /// As the moment a rule fires.
    fn event(self, sel: Option<Sel>, kind: ThingKind) -> Option<(Trigger, Ctr)> {
        use {ThingKind as K, When::*};
        let spell = kind == K::Spell; let being = kind == K::Creature; let block = kind == K::Block;
        let s = |d: Sel| sel.clone().unwrap_or(d);
        Some(match self {
            Touched if !spell => (Trigger::Touched { by: s(living()) }, Ctr::Other),
            Hit | Hurt if block => (Trigger::Hit { by: s(Sel::default()) }, Ctr::Other), Hit if being => (Trigger::Hit { by: s(Sel::default()) }, Ctr::Other), Hit if kind == K::Item => (Trigger::Strikes { what: s(Sel::default()) }, Ctr::Other),
            Hurt if being => (Trigger::Hurt, Ctr::Other), Used => (Trigger::Used, Ctr::Target), Eaten if !spell => (Trigger::Eaten, Ctr::Other),
            Dies if being => (Trigger::Died { by: s(Sel::default()) }, Ctr::None), Dies if block => (Trigger::Broken { by: s(Sel::default()) }, Ctr::Other),
            Made if block => (Trigger::Placed, Ctr::None), Made if being => (Trigger::Born, Ctr::None), Kills if being => (Trigger::Killed { what: s(Sel::default()) }, Ctr::None),
            Sees | Near if being => (Trigger::Sees { what: s(living()) }, Ctr::Other), Hears if being => (Trigger::Hears { min_r: 4 }, Ctr::None),
            Weak if being => (Trigger::Hurt, Ctr::Other),
            _ if (block || being) && self.phase().is_some() => (Trigger::DayPhase(self.phase()?), Ctr::None),
            _ if (block || being) && self.weather().is_some() => (Trigger::Weather(self.weather()?), Ctr::None),
            _ if !spell && self.flag().is_some() => (Trigger::FlagSet(self.flag()?), Ctr::None),
            _ => return None,
        })
    }
    /// As a test on some other trigger.
    fn cond(self, sel: Option<Sel>, kind: ThingKind) -> Option<Cond> {
        use When::*;
        if let Some(p) = self.phase() { return Some(Cond::Phase(p)); }
        if let Some(w) = self.weather() { return Some(Cond::Weather(w)); }
        if let Some(f) = self.flag() { return Some(Cond::Flag { who: Who::Me, flag: f }); }
        Some(match self {
            Dark => Cond::Light { cmp: Cmp::Le, v: 5 }, Lit => Cond::Light { cmp: Cmp::Ge, v: 11 }, Deep => Cond::Height { cmp: Cmp::Lt, y: 60 }, High => Cond::Height { cmp: Cmp::Ge, y: 130 },
            Sees | Near | Touched => Cond::Near { what: sel.unwrap_or_else(living), r: 4, cmp: Cmp::Ge, n: 1 },
            Alone => Cond::Near { what: if kind == ThingKind::Creature { Sel::kind(Kinds::CREATURE) } else { living() }, r: 8, cmp: Cmp::Le, n: if kind == ThingKind::Creature { 1 } else { 0 } },
            Weak if kind == ThingKind::Creature => Cond::Health { who: Who::Me, cmp: Cmp::Le, pct: 35 },
            _ => return None,
        })
    }
}

/// A trigger phrase split into "the moment it fires" (only moments without a counterpart) and "a test".
pub fn when_parts(w: When, sel: Option<Sel>, h: &Host) -> (Option<Trigger>, Option<Cond>) { (w.event(sel.clone(), h.kind).filter(|x| x.1 == Ctr::None).map(|x| x.0), w.cond(sel, h.kind)) }
pub fn own_props(act: Act, kind: ThingKind) -> &'static [(Prop, i16)] { act.own_props(kind) }

fn default_trigger(c: &Clause, h: &Host, tsel: &Option<Sel>, t_living: Option<bool>, st: Style, has_conds: bool) -> Option<(Trigger, Ctr)> {
    use {Act::*, ThingKind as K};
    let t_block = c.target.as_ref().is_some_and(|t| t.block);
    let s = |d: Sel| tsel.clone().filter(|_| t_living != Some(false)).unwrap_or(d);
    let area_spell = matches!(h.form, SpellForm::Burst | SpellForm::Aura | SpellForm::Rain | SpellForm::Wall);
    let own = c.target.as_ref().is_some_and(|t| t.who == Some(Who::Owner)) || (c.target.is_none() && c.act.benign());
    let item_use = || match h.role {
        ItemRole::Weapon | ItemRole::Tool | ItemRole::Ammo | ItemRole::Bow => if own && st == Style::Directed { (Trigger::Every { ticks: 40 }, Ctr::Owner) } else { (Trigger::Strikes { what: s(Sel::default()) }, Ctr::Other) },
        ItemRole::Food => (Trigger::Eaten, Ctr::Other),
        ItemRole::Armor | ItemRole::Shield if own || !c.act.harmful() => (Trigger::Every { ticks: 40 }, Ctr::Owner),
        _ => (Trigger::Used, if own { Ctr::Owner } else { Ctr::Target }),
    };
    if h.kind == K::Spell { return Some((Trigger::Used, if st == Style::Ambient || (area_spell && c.act.has_area()) { Ctr::None } else if h.form == SpellForm::Self_ { Ctr::Owner } else { Ctr::Target })); }
    Some(match st {
        Style::Directed => match h.kind {
            K::Block => (Trigger::Touched { by: s(living()) }, Ctr::Other),
            K::Creature => if c.act.harmful() { (Trigger::Strikes { what: s(Sel::default()) }, Ctr::Other) } else { (Trigger::Touched { by: s(living()) }, Ctr::Other) },
            _ => item_use(),
        },
        Style::Seeker => match (h.kind, c.act) {
            (K::Creature, Flee | Worship) if t_block || (c.target.is_none() && has_conds) => (Trigger::Every { ticks: 40 }, Ctr::None),
            (K::Creature, Guard) if t_block => (Trigger::Sees { what: Sel::kind(Kinds::CREATURE) }, Ctr::Other),
            (K::Creature, Steal) => (Trigger::Sees { what: s(Sel::kind(Kinds::ITEM).needs(Prop::Value, Cmp::Ge, 30)) }, Ctr::Other),
            (K::Creature, Hunt) => (Trigger::Sees { what: s(Sel::kind(Kinds::LIVING).needs(Prop::Edible, Cmp::Ge, 10)) }, Ctr::Other),
            (K::Creature, Flee) => (Trigger::Sees { what: s(living().needs(Prop::Aggressive, Cmp::Ge, 30)) }, Ctr::Other),
            (K::Creature, Follow | Guard | Worship) => (Trigger::Sees { what: s(Sel::kind(Kinds::PLAYER)) }, Ctr::Other),
            (K::Block, Hunt) => (Trigger::Touched { by: s(living()) }, Ctr::Other),
            (K::Item, Hunt | Steal) => (Trigger::Strikes { what: s(Sel::default()) }, Ctr::Other),
            _ => return None,
        },
        Style::Ambient => match (h.kind, c.act) {
            (K::Block, Sing | Howl | Sparkle | Cheer | Scare | Anger | Sadden | Awe | Douse | Hop | Haunt) => (Trigger::Every { ticks: 200 }, Ctr::None),
            (K::Block, Steam | Smoke | Absorb) => (Trigger::Every { ticks: 100 }, Ctr::None),
            (K::Block, Chime | Squeak) => (Trigger::Hit { by: Sel::default() }, Ctr::Other),
            (K::Block, Rain | Storm | Snow | Fog | Clear) => (Trigger::Hit { by: Sel::default() }, Ctr::Other),
            (K::Block, Bloom) => (Trigger::Weather(WeatherKind::Rain), Ctr::None), (K::Block | K::Creature, Halo) => (Trigger::DayPhase(Phase::Dawn), Ctr::None),
            (K::Block, _) => (Trigger::RandomTick, Ctr::None),
            (K::Creature, Chime) => (Trigger::Hurt, Ctr::Other), (K::Creature, Squeak) => (Trigger::Touched { by: living() }, Ctr::Other), (K::Creature, Pack) => (Trigger::Hurt, Ctr::Other), (K::Creature, Bloom) => (Trigger::Weather(WeatherKind::Rain), Ctr::None),
            (K::Creature, Haunt) => (Trigger::DayPhase(Phase::Night), Ctr::None),
            (K::Creature, Trail | Ooze) => (Trigger::Every { ticks: 20 }, Ctr::None), (K::Creature, Eat | Break | Sparkle | Steam | Smoke | Absorb) => (Trigger::Every { ticks: 60 }, Ctr::None),
            (K::Creature, Drop | Spawn) => (Trigger::Every { ticks: 2400 }, Ctr::None), (K::Creature, Rain | Storm | Snow | Fog | Clear) => (Trigger::Every { ticks: 6000 }, Ctr::None),
            (K::Creature, _) => (Trigger::Every { ticks: 200 }, Ctr::None),
            (K::Item, Chime | Squeak) => (Trigger::Strikes { what: Sel::default() }, Ctr::Other),
            (K::Item, Cheer | Scare | Anger | Sadden | Awe) if matches!(h.role, ItemRole::Weapon | ItemRole::Tool | ItemRole::Ammo | ItemRole::Bow) => (Trigger::Strikes { what: Sel::default() }, Ctr::Other),
            (K::Item, _) => match h.role { ItemRole::Weapon | ItemRole::Tool | ItemRole::Ammo | ItemRole::Bow => (Trigger::Strikes { what: Sel::default() }, Ctr::None), ItemRole::Food => (Trigger::Eaten, Ctr::None), ItemRole::Armor | ItemRole::Shield => (Trigger::Every { ticks: 200 }, Ctr::None), _ => (Trigger::Used, Ctr::None) },
            _ => return None,
        },
        Style::OneShot => match (h.kind, c.act) {
            (K::Block, Explode) => if c.participle { (Trigger::Broken { by: Sel::default() }, Ctr::None) } else { (Trigger::Hit { by: Sel::default() }, Ctr::None) },
            (K::Block, Teleport) => (Trigger::Touched { by: s(living()) }, Ctr::Other), (K::Block, Vanish) => (Trigger::Touched { by: living() }, Ctr::None),
            (K::Creature, Explode | Die) => (Trigger::Died { by: Sel::default() }, Ctr::None), (K::Creature, Vanish) => (Trigger::DayPhase(Phase::Dawn), Ctr::None),
            (K::Creature, Teleport) => if c.target.is_some() { (Trigger::Strikes { what: s(Sel::default()) }, Ctr::Other) } else { (Trigger::Hurt, Ctr::Me) }, (K::Creature, Split) => (Trigger::Hurt, Ctr::None),
            (K::Item, Explode | Vanish) => { let (t, _) = item_use(); (t, Ctr::None) }
            (K::Item, Teleport) => { let (t, c2) = item_use(); (t, if c.target.is_none() && c2 != Ctr::Other { Ctr::Owner } else { c2 }) }
            _ => return None,
        },
    })
}

/// Effects of one act. `p` 0..=100. `near` is what an area effect looks for.
fn effects(c: &Clause, mode: Mode, h: &Host, near: Option<Sel>) -> Option<Vec<Effect>> {
    use {Act::*, Effect as E, Prop as P};
    let p = c.power.min(100); let r = (2 + p / 25).min(6); let r = if h.kind == ThingKind::Spell && h.radius > 0 { h.radius.min(8) } else { r };
    let being = h.kind == ThingKind::Creature;
    let n = |d: Sel| near.clone().unwrap_or(d);
    let thing = c.target.as_ref().and_then(|t| t.thing); let into = c.into.as_ref().and_then(|t| t.thing);
    Some(match (c.act, mode) {
        (Explode, _) => vec![E::Explode { r: (1 + p / 25).min(5), power: 30 + p / 2 }, fx("flame", "explode")],
        (Ignite, Mode::Direct(w)) => vec![E::SetFlag { at: at_of(w), flag: Flag::Burning, on: true }, E::Damage { who: w, amount: 2 + p / 10, kind: DamageKind::Fire }, fx("flame", "fire")],
        (Ignite, Mode::Area) => vec![E::SetFlag { at: ring(r, n(blocks().needs(P::Flammable, Cmp::Ge, 20)), 2 + p / 12), flag: Flag::Burning, on: true }, fx("flame", "fire")],
        (Freeze, Mode::Direct(w)) => vec![E::Damage { who: w, amount: 1 + p / 12, kind: DamageKind::Cold }, E::ModProp { who: w, prop: P::Speed, op: Math::Sub, v: 20 + p / 2, dur: 200 }, E::SetFlag { at: at_of(w), flag: Flag::Burning, on: false }, fx("frost", "shiver")],
        (Freeze, Mode::Area) => vec![E::SetBlock { at: ring(r, n(blocks().needs(P::Freezable, Cmp::Ge, 1)), 4 + p / 10), to: BlockRef::Form(Form::Frozen) }, E::SetFlag { at: ring(r, Sel::default(), 8), flag: Flag::Burning, on: false }, fx("frost", "shiver")],
        (Shock, Mode::Direct(w)) => vec![E::Damage { who: w, amount: 2 + p / 8, kind: DamageKind::Shock }, E::SetFlag { at: at_of(w), flag: Flag::Charged, on: true }, E::Push { who: w, dir: PushDir::Away, force: 30 }, fx("shock", "thunder")],
        (Shock, Mode::Area) => vec![E::SetFlag { at: ring(r, n(Sel::default().needs(P::Conductive, Cmp::Ge, 20)), 8), flag: Flag::Charged, on: true }, fx("shock", "thunder")],
        (Poison, Mode::Direct(w)) => vec![E::Damage { who: w, amount: 2 + p / 10, kind: DamageKind::Poison }, E::ModProp { who: w, prop: P::Speed, op: Math::Sub, v: 15, dur: 300 }, fx("poison", "hurt")],
        (Heal, Mode::Direct(w)) => vec![E::Heal { who: w, amount: 4 + p / 4 }, fx("heal", "levelup")],
        (Harm, Mode::Direct(w)) => vec![E::Damage { who: w, amount: (4 + p / 2).min(60), kind: if p >= 90 { DamageKind::Magic } else { DamageKind::Pierce } }, fx("crumble", "hit")],
        (Push, Mode::Direct(w)) => vec![E::Push { who: w, dir: PushDir::Away, force: (50 + p / 2).min(100) }, fx("dust", "hit")],
        (Launch | Thump, Mode::Direct(w)) => vec![E::Push { who: w, dir: PushDir::Up, force: if c.act == Launch { (75 + p / 3).min(100) } else { 40 + p / 2 } }, fx("dust", "flap")],
        (Thump, Mode::Area) => vec![E::Push { who: Who::Me, dir: PushDir::Up, force: 40 }, fx("dust", "hit")],
        (Pull, Mode::Direct(w)) => vec![E::Push { who: w, dir: PushDir::Toward, force: (45 + p / 2).min(100) }, E::Goal { who: w, goal: GoalKind::Follow, toward: Who::Me, dur: 200 }, fx("ripple", "hum")],
        (Teleport, Mode::Direct(w)) => vec![fx("stars", "ripple"), E::Teleport { who: w, r: 4 + p / 5 }],
        (Teleport, Mode::Area) => vec![fx("stars", "ripple"), E::Teleport { who: Who::Me, r: 4 + p / 5 }],
        (Sleep, Mode::Direct(w)) => vec![E::Goal { who: w, goal: GoalKind::Sleep, toward: w, dur: 200 + p as u16 * 4 }, E::ModProp { who: w, prop: P::Speed, op: Math::Sub, v: 35, dur: 200 }, fx("stars", "hum")],
        (Befriend, Mode::Direct(w)) => vec![E::Goal { who: w, goal: GoalKind::Follow, toward: Who::Me, dur: 600 }, E::Feel { at: at_of(w), mood: Mood::Joy, delta: 10 }, fx("hearts", "chirp")],
        (Thorn, Mode::Direct(w)) => vec![E::Damage { who: w, amount: 1 + p / 12, kind: DamageKind::Pierce }, fx("leaves", "hit")],
        (Mod(prop, v), Mode::Direct(w)) => vec![E::ModProp { who: w, prop, op: if v >= 0 { Math::Add } else { Math::Sub }, v: ((v.unsigned_abs() as u16 * (50 + p as u16) / 100) as u8).clamp(5, 100), dur: if h.role == ItemRole::Armor || h.role == ItemRole::Shield { 60 } else { 600 } }, fx(if c.act.harmful() { "fizzle" } else { "glow_motes" }, "ripple")],

        (Follow, Mode::Direct(w)) => vec![E::Goal { who: Who::Me, goal: GoalKind::Follow, toward: w, dur: 400 }],
        (Flee, Mode::Direct(w)) => vec![E::Goal { who: Who::Me, goal: GoalKind::Flee, toward: w, dur: 200 }, fx("tears", "squeak")],
        (Hunt, Mode::Direct(w)) => if being { vec![E::Goal { who: Who::Me, goal: GoalKind::Attack, toward: w, dur: 300 }] } else { vec![E::Damage { who: w, amount: 3 + p / 5, kind: DamageKind::Pierce }, fx("anger", "hit")] },
        (Guard, Mode::Direct(w)) => if c.target.as_ref().is_some_and(|t| t.block) { vec![E::Goal { who: Who::Me, goal: GoalKind::Attack, toward: w, dur: 200 }, fx("anger", "growl")] } else { vec![E::Goal { who: Who::Me, goal: GoalKind::Guard, toward: w, dur: 600 }] },
        (Flee, Mode::Area) => vec![E::Goal { who: Who::Me, goal: GoalKind::Flee, toward: Who::Me, dur: 100 }, fx("tears", "squeak")],
        (Absorb, _) => if tlabel_fire(c) { vec![E::SetFlag { at: ring(r + 1, Sel::default(), 16), flag: Flag::Burning, on: false }, fx("steam", "fizzle")] } else { vec![E::SetBlock { at: ring(r, n(blocks().needs(P::Fluid, Cmp::Ge, 1)), 6), to: BlockRef::Air }, fx("splash", "splash")] },
        // a weapon that steals takes life: what it cuts out of them mends you
        (Steal, Mode::Direct(w)) if h.kind == ThingKind::Item => vec![E::Damage { who: w, amount: 1 + p / 25, kind: DamageKind::Magic }, E::Heal { who: Who::Owner, amount: 2 + p / 20 }, fx("heal", "hurt")],
        (Steal, Mode::Direct(w)) => vec![E::Goal { who: Who::Me, goal: GoalKind::Take, toward: w, dur: 200 }],
        (Worship, Mode::Direct(w)) => vec![E::Goal { who: Who::Me, goal: GoalKind::Worship, toward: w, dur: 600 }, fx("glow_motes", "hum")],
        (Worship, Mode::Area) => vec![E::Goal { who: Who::Me, goal: GoalKind::Worship, toward: Who::Me, dur: 600 }, fx("glow_motes", "hum")],

        (Sing, _) => vec![fx("glow_motes", if being { "bird" } else { "bell" }), E::Feel { at: ring(6, Sel::kind(Kinds::VILLAGER), 8), mood: Mood::Joy, delta: 4 }],
        (Howl, _) => vec![fx("ripple", "howl"), E::Feel { at: ring(8, Sel::kind(Kinds::VILLAGER), 8), mood: Mood::Fear, delta: 3 }],
        (Cheer | Scare | Anger | Sadden | Awe, m) => {
            let (mood, f, s) = match c.act { Cheer => (Mood::Joy, "hearts", "chirp"), Scare => (Mood::Fear, "smoke", "voice_low"), Anger => (Mood::Anger, "anger", "growl"), Sadden => (Mood::Sorrow, "tears", "wind"), _ => (Mood::Awe, "stars", "bell") };
            let delta = (5 + p / 5) as i8;
            match m {
                Mode::Direct(w) if c.act == Scare => vec![E::Feel { at: at_of(w), mood, delta }, E::Goal { who: w, goal: GoalKind::Flee, toward: Who::Me, dur: 200 }, fx(f, s)],
                Mode::Direct(w) => vec![E::Feel { at: at_of(w), mood, delta }, fx(f, s)],
                Mode::Area => vec![E::Feel { at: ring((4 + p / 25).min(8), n(beings()), 8), mood, delta }, fx(f, s)],
            }
        }
        (Haunt, _) => vec![E::Feel { at: ring(8, beings(), 8), mood: Mood::Fear, delta: 15 }, fx("smoke", "voice_low")],
        (Halo, _) => vec![E::Feel { at: ring(6, Sel::kind(Kinds::VILLAGER), 8), mood: Mood::Awe, delta: 10 }, fx("glow_motes", "bell")],
        (Fertilize, _) => vec![E::SetLevel { at: ring(r, n(blocks().needs(P::Growth, Cmp::Ge, 1)), 6 + p / 10), delta: (1 + p / 34) as i8 }, fx("petals", "ripple")],
        (Spread, _) => vec![E::Spread { to: BlockRef::Me, into: n(blocks().needs(P::Fertile, Cmp::Ge, 20)), dirs: 0x3F, count: 1 }],
        (Bloom, _) => if h.kind == ThingKind::Block { vec![E::Spread { to: BlockRef::Me, into: blocks().needs(P::Fertile, Cmp::Ge, 20), dirs: 0x33, count: 2 }, fx("petals", "ripple")] } else { vec![E::Heal { who: Who::Me, amount: 10 }, fx("petals", "ripple")] },
        (Spawn, _) => vec![E::Spawn { what: SpawnRef::Species(thing.filter(|t| t.kind == ThingKind::Creature)?.key), count: 1, r: 3, inherit: false }, fx("stars", "ripple")],
        (Drop, _) => vec![E::Drop { item: thing.filter(|t| matches!(t.kind, ThingKind::Item | ThingKind::Block))?.key, count: 1 }, fx("dust", "pickup")],
        (Eat, _) => vec![E::Break { at: Where::RandomNear { r: 2, sel: n(blocks().needs(P::Edible, Cmp::Ge, 1)) }, drop: false }, E::Heal { who: Who::Me, amount: 2 }, fx("crumble", "eat")],
        (Break, _) => vec![E::Break { at: Where::RandomNear { r: (1 + p / 50).min(3), sel: n(blocks().needs(P::Hard, Cmp::Le, 20 + p / 2).needs(P::Solid, Cmp::Ge, 50)) }, drop: true }, fx("crumble", "break_stone")],
        (Melt, _) => vec![E::SetBlock { at: ring(r, n(blocks().needs(P::Meltable, Cmp::Ge, 1)), 4 + p / 10), to: BlockRef::Form(Form::Melted) }, fx("steam", "fire")],
        (Corrode, _) => vec![E::Break { at: Where::RandomNear { r: 1, sel: n(blocks().needs(P::Hard, Cmp::Le, 30 + p / 2).needs(P::Solid, Cmp::Ge, 50)) }, drop: false }, fx("smoke", "fizzle")],
        (Soak, Mode::Direct(w)) => vec![E::SetFlag { at: at_of(w), flag: Flag::Wet, on: true }, E::SetFlag { at: at_of(w), flag: Flag::Burning, on: false }, fx("splash", "splash")],
        (Soak, Mode::Area) => vec![E::SetFlag { at: ring(r, n(Sel::default()), 8 + p / 12), flag: Flag::Wet, on: true }, fx("splash", "splash")],
        (Douse, _) => vec![E::SetFlag { at: ring(r + 1, Sel::default(), 16), flag: Flag::Burning, on: false }, fx("steam", "splash")],
        (Wither, _) => vec![E::SetBlock { at: ring(r, n(blocks().needs(P::Alive, Cmp::Ge, 1)), 3 + p / 16), to: BlockRef::Form(Form::Withered) }, fx("smoke", "wind")],
        (Transform, m) => { let to = into?; match (to.kind, m) {
            (ThingKind::Block, _) if being && c.target.is_none() => vec![E::SetBlock { at: Where::Here, to: BlockRef::Id(to.key) }, fx("stars", "ripple"), E::Consume],
            (ThingKind::Block, _) => vec![E::SetBlock { at: if c.target.is_some() { Where::RandomNear { r: 2, sel: n(blocks()) } } else { Where::Here }, to: BlockRef::Id(to.key) }, fx("stars", "ripple")],
            (_, Mode::Direct(w)) if c.target.is_some() => vec![fx("stars", "ripple"), E::Transform { who: w, into: to.key }],
            _ => vec![fx("stars", "ripple"), E::Transform { who: Who::Me, into: to.key }] } }
        (Rain | Storm | Snow | Fog | Clear, _) => { let (k, s) = match c.act { Rain => (WeatherKind::Rain, "rain"), Storm => (WeatherKind::Storm, "thunder"), Snow => (WeatherKind::Snow, "wind"), Fog => (WeatherKind::Fog, "wind"), _ => (WeatherKind::Clear, "bird") }; vec![E::Weather { kind: k, dur: 2400 + p as u16 * 40 }, fx("ripple", s)] }
        // a thrown or swung thing leaves it where it lands
        (Trail, _) if matches!(h.kind, ThingKind::Item | ThingKind::Spell) && let Some(t) = thing.filter(|t| t.kind == ThingKind::Block) => vec![E::SetBlock { at: if h.kind == ThingKind::Spell || !matches!(h.role, ItemRole::Weapon | ItemRole::Tool | ItemRole::Ammo | ItemRole::Bow) { Where::Target } else { Where::Other }, to: BlockRef::Id(t.key) }, fx("petals", "place_plant")],
        (Trail, _) => match thing { Some(t) if t.kind == ThingKind::Block => vec![E::SetBlock { at: Where::Here, to: BlockRef::Id(t.key) }], _ => match c.target.as_ref().map(|t| t.label.as_str()) { Some(l) if l.contains("fire") || l.contains("flame") => vec![E::SetFlag { at: Where::Below, flag: Flag::Burning, on: true }, fx("flame", "fire")], Some(l) if l.contains("ice") || l.contains("frost") || l.contains("snow") => vec![E::SetBlock { at: Where::Below, to: BlockRef::Form(Form::Frozen) }, fx("frost", "")], _ => return None } },
        (Ooze, _) => vec![E::SetFlag { at: Where::Below, flag: Flag::Wet, on: true }, fx("splash", "")],
        (Vanish, _) => vec![fx("fizzle", "fizzle"), E::Consume],
        (Die, _) => vec![fx("fizzle", "fizzle")],
        (Split, _) => vec![E::ModProp { who: Who::Me, prop: P::Size, op: Math::Sub, v: 15, dur: 0 }, E::Spawn { what: SpawnRef::Same, count: 1, r: 2, inherit: true }, fx("splash", "squeak")],
        (Hop, _) => vec![E::Push { who: Who::Me, dir: PushDir::Up, force: 45 }, fx("dust", "squeak")],
        (Sparkle, _) => vec![fx("stars", "")], (Smoke, _) => vec![fx("smoke", "")], (Steam, _) => vec![fx("steam", "")],
        (Chime, _) => vec![fx("stars", "bell"), E::Feel { at: ring(6, Sel::kind(Kinds::CREATURE).needs(P::Fearful, Cmp::Ge, 40), 8), mood: Mood::Fear, delta: 10 }],
        (Squeak, _) => vec![fx("dust", "squeak")],
        (Pack, _) => vec![E::Emit { signal: Sym::new("pack_call"), r: 8 }, fx("anger", "howl")],
        _ => return None,
    })
}

fn t_living_other(c: &Clause) -> bool { c.target.as_ref().is_some_and(|t| t.living && t.who != Some(Who::Owner)) }
fn tlabel_fire(c: &Clause) -> bool { c.target.as_ref().is_some_and(|t| ["fire", "flame", "heat", "blaze", "ember"].iter().any(|k| t.label.contains(k))) }
/// (chance per 10_000, cooldown ticks, budget cap, regen per minute)
fn tuning(act: Act, on: &Trigger) -> (u16, u16, u8, u8) {
    use Act::*;
    let slow = matches!(on, Trigger::RandomTick);
    // done on purpose, or once in a life: then it happens
    let sure = matches!(on, Trigger::Used | Trigger::Eaten | Trigger::Died { .. } | Trigger::Broken { .. } | Trigger::Placed | Trigger::Born);
    match act {
        Explode => (10_000, 200, 2, 1), Spawn => (if slow { 500 } else if sure { 10_000 } else { 2000 }, 400, 2, 1), Drop => (if slow { 1500 } else if sure { 10_000 } else { 3000 }, if matches!(on, Trigger::Used) { 200 } else { 0 }, 4, 1), Split => (10_000, 200, 4, 1), Spread | Bloom => (if slow { 1500 } else { 10_000 }, 40, 4, 2),
        Rain | Storm | Snow | Fog | Clear => (if matches!(on, Trigger::Every { .. }) { 2000 } else { 10_000 }, 6000, 64, 10), Trail | Ooze => (5000, 0, 6, 6), Eat | Break | Corrode | Absorb => (if slow { 2500 } else if sure { 10_000 } else { 5000 }, 40, 6, 3),
        Ignite => (if slow { 1000 } else if matches!(on, Trigger::Every { .. }) { 3000 } else { 10_000 }, 20, 6, 3), Melt | Freeze | Wither | Fertilize | Soak | Transform => (if slow { 2500 } else { 10_000 }, 40, 8, 4),
        Sing | Howl => (if sure { 10_000 } else { 5000 }, 100, 8, 4), Cheer | Scare | Anger | Sadden | Awe | Haunt | Halo => (10_000, 200, 8, 4), Heal | Befriend => (10_000, 100, 8, 4), Teleport => (10_000, 60, 8, 4), Sleep => (10_000, 400, 8, 4),
        Sparkle | Smoke | Steam => (4000, 0, 8, 4), Hop => (3000, 0, 8, 4), Mod(..) => (10_000, 40, 8, 6), Vanish | Die => (10_000, 0, 8, 4), Pack => (10_000, 200, 4, 2),
        _ => (10_000, 20, 8, 4),
    }
}

fn trigger_say(t: &Trigger, kind: ThingKind) -> &'static str {
    match t {
        Trigger::Touched { .. } => "on touch", Trigger::Strikes { .. } => "with every strike", Trigger::Hit { .. } => "when struck", Trigger::Used => "when used", Trigger::Eaten => "when eaten", Trigger::Died { .. } => "when it dies", Trigger::Broken { .. } => "when broken",
        Trigger::Hurt => "when hurt", Trigger::Sees { .. } => "on sight", Trigger::RandomTick => "now and then", Trigger::Every { ticks } if *ticks >= 1200 => "now and then", Trigger::Every { .. } if kind == ThingKind::Item => "while you have it",
        Trigger::DayPhase(Phase::Dawn) => "at dawn", Trigger::DayPhase(Phase::Night) => "at nightfall", Trigger::Weather(WeatherKind::Rain) => "when rain starts", _ => "",
    }
}
/// Who is on the receiving end, in words that already say when.
fn victim_say(t: &Trigger) -> Option<&'static str> {
    Some(match t { Trigger::Touched { .. } => "whoever touches it", Trigger::Strikes { .. } => "whatever it strikes", Trigger::Hit { .. } => "whoever strikes it", Trigger::Eaten => "whoever eats it", Trigger::Sees { .. } => "whatever it sees", Trigger::Hurt => "whoever hurt it", Trigger::Broken { .. } => "whoever breaks it", _ => return None })
}

/// Turn one clause into rules for this host. Everything returned has already passed `validate::rule`.
pub fn compile(c: &Clause, h: &Host) -> Out {
    let mut out = Out::default();
    if h.kind == ThingKind::Building { out.fail = "Buildings cannot do things themselves".into(); return out; }
    let t_block = c.target.as_ref().is_some_and(|t| t.block);
    // Things that cannot be seen or carried off are broken instead.
    if h.kind == ThingKind::Item && c.act == Act::Steal && c.target.is_some() { let mut c2 = c.clone(); c2.target = None; return compile(&c2, h); }
    // a worn or carried charm that makes people love you works on whoever is around
    if matches!(h.kind, ThingKind::Item | ThingKind::Block) && c.act == Act::Befriend && !matches!(h.role, ItemRole::Weapon | ItemRole::Tool | ItemRole::Ammo | ItemRole::Bow | ItemRole::Food) && t_living_other(c) { let mut c2 = c.clone(); c2.act = Act::Cheer; c2.ambient = true; return compile(&c2, h); }
    // lightning in a storm is lightning, not more storm
    if c.act == Act::Storm && c.whens.iter().any(|w| w.0 == When::Storm) { let mut c2 = c.clone(); c2.act = Act::Shock; c2.target = None; c2.ambient = true; return compile(&c2, h); }
    // healing what cannot bleed is making it grow
    if t_block && c.act == Act::Heal { let mut c2 = c.clone(); c2.act = Act::Fertilize; c2.ambient = true; return compile(&c2, h); }
    // an egg or a seed that turns into a creature lets it out and is used up
    if h.kind == ThingKind::Item && c.act == Act::Transform && let Some(t) = c.into.as_ref().filter(|t| t.thing.is_some_and(|t| t.kind == ThingKind::Creature)) {
        let mut c2 = c.clone(); c2.act = Act::Spawn; c2.target = Some(t.clone()); c2.into = None; c2.chance = 10_000; let mut o = compile(&c2, h);
        for r in &mut o.rules { let _ = r.effects.try_push(Effect::Consume); r.cooldown = 20; let _ = validate::rule(r, h.kind, h.reg); }
        return o;
    }
    if t_block && matches!(c.act, Act::Hunt | Act::Steal) { let mut c2 = c.clone(); c2.act = Act::Break; return compile(&c2, h); }
    let st = if c.ambient && c.act.has_area() { Style::Ambient } else { c.act.style() };
    let tsel = c.target.as_ref().map(|t| t.sel.clone()); let t_living = c.target.as_ref().map(|t| t.living);
    let tlabel = c.target.as_ref().map(|t| t.label.clone()).unwrap_or_default();
    // "drops X when it dies" is a plain drop.
    if c.act == Act::Drop && c.whens.iter().any(|w| w.0 == When::Dies) && h.kind != ThingKind::Item && let Some(t) = c.target.as_ref().and_then(|t| t.thing) {
        out.drops.push(DropDef { item: t, min: 1, max: 1 + c.power / 34, chance_pct: 100 }); out.say = format!("drops {tlabel} {}", When::Dies.label("", h.kind)); return out;
    }
    let mut conds: Vec<Cond> = vec![]; let mut trig: Option<(Trigger, Ctr)> = None; let mut said: Vec<String> = vec![]; let mut explicit = false;
    for (w, wt) in &c.whens {
        if *w == When::Always { continue; }
        let ws = wt.as_ref().map(|t| t.sel.clone());
        let ev = w.event(ws.clone(), h.kind);
        let lasting = matches!(w, When::Night | When::Day | When::Rain | When::Storm | When::Snow | When::Fog | When::Clear | When::Wet | When::Burning | When::Charged);
        let usable = match &ev { None => false, Some((_, Ctr::None)) => (st == Style::OneShot || (st == Style::Ambient && !lasting) || (st == Style::Directed && c.act.has_area() && t_living != Some(true))) && !(c.ambient && lasting), Some(_) => !c.ambient };
        if *w == When::Weak && usable && let Some(cd) = w.cond(None, h.kind) { conds.push(cd); }
        if trig.is_none() && usable { trig = ev; explicit = true; said.push(w.label(wt.as_ref().map(|t| t.label.as_str()).unwrap_or(""), h.kind)); }
        else if let Some(cd) = w.cond(ws, h.kind) { conds.push(cd); said.push(w.label(wt.as_ref().map(|t| t.label.as_str()).unwrap_or(""), h.kind)); }
    }
    let Some((mut trigger, ctr)) = trig.or_else(|| default_trigger(c, h, &tsel, t_living, st, !conds.is_empty())) else {
        out.fail = format!("{} cannot {}", article(&h.kind.label().to_lowercase()), plain(c.act.verb())); return out;
    };
    let mut mode = match ctr { Ctr::Other => Mode::Direct(Who::Other), Ctr::Target => Mode::Direct(Who::Target), Ctr::Owner => Mode::Direct(Who::Owner), Ctr::Me => Mode::Direct(Who::Me), Ctr::None => Mode::Area };
    if matches!(mode, Mode::Direct(_)) && c.target.as_ref().and_then(|t| t.who) == Some(Who::Me) && matches!(h.kind, ThingKind::Creature) { mode = Mode::Direct(Who::Me); }
    if let (Mode::Direct(Who::Target), Some(Who::Owner)) = (mode, c.target.as_ref().and_then(|t| t.who)) { mode = Mode::Direct(Who::Owner); }
    if matches!(mode, Mode::Direct(_)) && t_living == Some(false) && c.act.has_area() && st != Style::Seeker { mode = Mode::Area; }
    if mode == Mode::Area && !c.act.has_area() { out.fail = format!("it needs someone to {}", plain(c.act.verb())); return out; }
    // Put the target where it belongs: in the trigger, in a condition, or in the area effect.
    let mut near = None;
    if let Some(sel) = tsel.clone() {
        if t_block && matches!(c.act, Act::Flee | Act::Worship | Act::Guard) { conds.push(Cond::Near { what: sel, r: 6, cmp: Cmp::Ge, n: 1 }); }
        else { match mode {
            Mode::Area => near = Some(sel),
            Mode::Direct(w) => {
                let slot = match &mut trigger { Trigger::Touched { by: s } | Trigger::Hit { by: s } | Trigger::Strikes { what: s } | Trigger::Sees { what: s } | Trigger::Broken { by: s } => Some(s), _ => None };
                match slot { Some(s) if explicit || *s == Sel::default() || *s == living() => { if *s != sel { if *s == Sel::default() || *s == living() { *s = sel; } else { conds.push(Cond::Is { who: w, sel }); } } } Some(_) => {} None if w != Who::Me && w != Who::Owner && c.target.as_ref().and_then(|t| t.who) != Some(Who::Owner) => conds.push(Cond::Is { who: w, sel }), None => {} }
            }
        } }
    }
    conds.truncate(4);
    let Some(eff) = effects(c, mode, h, near) else {
        out.fail = match c.act { Act::Spawn | Act::Drop | Act::Transform | Act::Trail => format!("nothing like {} exists here yet", if tlabel.is_empty() { "that" } else { &tlabel }), _ => format!("it needs someone to {}", plain(c.act.verb())) }; return out;
    };
    let (chance, cooldown, cap, regen) = tuning(c.act, &trigger);
    let mut rule = Rule::new(trigger, &conds, &eff);
    rule.chance = if c.chance > 0 { c.chance } else { chance }; rule.cooldown = cooldown; rule.budget = Budget { cap, regen };
    // An effect renewed on a timer lasts just past the next renewal.
    if let Trigger::Every { ticks } = rule.on { for e in &mut rule.effects { if let Effect::ModProp { dur, .. } = e { *dur = ticks + 20; } } if matches!(c.act, Act::Mod(..)) { rule.chance = 10_000; rule.cooldown = 0; } }
    if let Err(e) = validate::rule(&mut rule, h.kind, h.reg) { out.fail = e.0; return out; }
    out.say = say(c, &tlabel, &said.join(" "), mode, &rule.on, h.kind);
    out.props.extend_from_slice(c.act.own_props(h.kind));
    // Companion rules that make the behaviour whole.
    match (c.act, h.kind) {
        (Act::Pack, ThingKind::Creature) => { let mut r2 = Rule::new(Trigger::Signal(Sym::new("pack_call")), &[], &[Effect::Goal { who: Who::Me, goal: GoalKind::Attack, toward: Who::Other, dur: 200 }]); r2.cooldown = 100; out.rules.push(rule); out.rules.push(r2); }
        (Act::Steal, ThingKind::Creature) => { let mut r2 = Rule::new(Trigger::Hurt, &[], &[Effect::Goal { who: Who::Me, goal: GoalKind::Flee, toward: Who::Other, dur: 200 }]); r2.cooldown = 40; out.rules.push(rule); out.rules.push(r2); }
        (Act::Eat, ThingKind::Creature) if t_living == Some(true) => { let s = tsel.unwrap_or_else(living); let mut r2 = Rule::new(Trigger::Sees { what: s }, &[], &[Effect::Goal { who: Who::Me, goal: GoalKind::Attack, toward: Who::Other, dur: 300 }]); r2.cooldown = 40; out.rules.clear(); out.rules.push(r2); }
        (Act::Die, _) => {}
        _ => out.rules.push(rule),
    }
    out.rules.retain_mut(|r| validate::rule(r, h.kind, h.reg).is_ok());
    if out.rules.is_empty() && c.act != Act::Die { out.fail = format!("{} cannot {}", article(&h.kind.label().to_lowercase()), plain(c.act.verb())); }
    out
}
pub fn article(s: &str) -> String { if s.starts_with(['a', 'e', 'i', 'o', 'u']) { format!("an {s}") } else { format!("a {s}") } }

fn plain(verb: &str) -> String {
    let mut w = verb.split(' '); let first = w.next().unwrap_or("");
    let base = match first { "freezes" => "freeze".into(), "eats" => "eat".into(), "pushes" => "push".into(), "vanishes" => "vanish".into(), "cheers" => "cheer".into(), "leaves" => "leave".into(), "worships" => "worship".into(), f if f.ends_with("ies") => format!("{}y", &f[..f.len() - 3]), f if f.ends_with("shes") || f.ends_with("ches") || f.ends_with("sses") => f[..f.len() - 2].to_string(), f => f.trim_end_matches('s').to_string() };
    std::iter::once(base).chain(w.map(String::from)).collect::<Vec<_>>().join(" ")
}

fn say(c: &Clause, tlabel: &str, when: &str, mode: Mode, on: &Trigger, kind: ThingKind) -> String {
    use Act::*;
    let t = tlabel;
    let who = |d: &str| if t.is_empty() { d.to_string() } else { t.to_string() };
    // With no named target and a default trigger, "whoever touches it" says both who and when.
    let implied = if t.is_empty() && when.is_empty() && matches!(mode, Mode::Direct(Who::Other)) { victim_say(on) } else { None };
    let victim = implied.unwrap_or(match mode { Mode::Direct(Who::Owner) => "you", Mode::Direct(Who::Me) => "itself", Mode::Direct(Who::Target) => "what you aim at", Mode::Direct(_) => "whoever it meets", Mode::Area => "what is near" });
    let typed = |d: &str| if c.said.is_empty() { d.to_string() } else { c.said.clone() };
    let mut quiet = implied.is_some();
    let body = match c.act {
        Sing | Howl | Hop | Sparkle | Chime | Squeak => { quiet = false; typed(c.act.verb()) }
        Explode | Vanish | Split | Smoke | Steam | Bloom | Ooze | Pack | Haunt | Douse | Rain | Storm | Snow | Fog | Clear | Die | Thump => { quiet = false; c.act.verb().to_string() }
        Teleport => if t.is_empty() && matches!(mode, Mode::Direct(Who::Me) | Mode::Area) { "blinks away".into() } else { format!("teleports {}", who(victim)) },
        Launch => format!("throws {} into the air", who(victim)),
        Sleep => format!("puts {} to sleep", who(victim)),
        Transform => { quiet = false; let to = c.into.as_ref().map(|x| x.label.as_str()).unwrap_or("something else"); if t.is_empty() { format!("turns into {to}") } else { format!("turns {t} into {to}") } }
        Fertilize => if t.is_empty() { "makes plants grow".into() } else { format!("makes {t} grow") },
        Spread => if t.is_empty() { "spreads".into() } else { format!("spreads over {t}") },
        Absorb => format!("soaks up {}", who("water")),
        Flee if matches!(mode, Mode::Area) => if t.is_empty() { "panics".into() } else { format!("panics near {t}") },
        Guard if c.target.as_ref().is_some_and(|x| x.block) => { quiet = true; format!("guards {t}, attacking creatures that come close") }
        Eat | Break | Melt | Corrode | Wither | Soak | Steal | Spawn | Drop | Trail | Worship | Follow | Flee | Hunt | Guard => { quiet = false; format!("{} {}", c.act.verb(), who(match c.act { Eat => "plants", Break => "soft blocks", Melt => "what can melt", Corrode => "soft blocks", Wither => "plants", Soak => "what is near", Steal => "valuables", Follow | Guard | Worship => "you", Flee => "danger", Hunt => "prey", _ => "things" })) }
        Cheer | Scare | Anger | Sadden | Awe | Halo => format!("{} {}", c.act.verb(), who(if matches!(mode, Mode::Area) { "those nearby" } else { victim })),
        _ => format!("{} {}", c.act.verb(), who(victim)),
    };
    let when = if !when.is_empty() { when } else if quiet { "" } else { trigger_say(on, kind) };
    if when.is_empty() { body } else { format!("{body} {when}") }
}
