//! The one rule engine's data language. Semantics: docs/design/properties.md sections 3-6.
use crate::{props::Prop, sym::Sym};
use arrayvec::ArrayVec;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)] pub enum Cmp { Lt, Le, Eq, Ge, Gt }
impl Cmp { #[inline] pub fn test<T: PartialOrd>(self, a: T, b: T) -> bool { match self { Cmp::Lt => a < b, Cmp::Le => a <= b, Cmp::Eq => a == b, Cmp::Ge => a >= b, Cmp::Gt => a > b } } }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)] pub enum Math { Add, Sub, Set, Min, Max }
/// Bits 4..=7 of a cell state; entities carry the same flags.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)] #[repr(u8)] pub enum Flag { Burning = 1, Wet = 2, Charged = 4, Hexed = 8 }
/// Me = rule host, Other = trigger counterpart, Target = what the player or spell aims at.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)] pub enum Who { Me, Other, Owner, Target }

/// Bitmask of host kinds.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize, Default)] #[serde(transparent)] pub struct Kinds(pub u8);
impl Kinds {
    pub const ANY: Kinds = Kinds(0); // 0 matches every kind
    pub const BLOCK: Kinds = Kinds(1); pub const CREATURE: Kinds = Kinds(2); pub const VILLAGER: Kinds = Kinds(4); pub const PLAYER: Kinds = Kinds(8);
    pub const ITEM: Kinds = Kinds(16); pub const SPELL: Kinds = Kinds(32);
    pub const LIVING: Kinds = Kinds(14);
    #[inline] pub fn matches(self, k: Kinds) -> bool { self.0 == 0 || self.0 & k.0 != 0 }
    pub const fn or(self, o: Kinds) -> Kinds { Kinds(self.0 | o.0) }
}

/// Selects things by kind, exact key, tag and up to three property tests. Empty = everything.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sel { pub kinds: Kinds, pub id: Sym, pub tag: Sym, pub need: ArrayVec<(Prop, Cmp, u8), 3> }
impl Sel {
    pub fn kind(kinds: Kinds) -> Self { Sel { kinds, ..Default::default() } }
    pub fn key(id: Sym) -> Self { Sel { id, ..Default::default() } }
    pub fn tagged(kinds: Kinds, tag: Sym) -> Self { Sel { kinds, tag, ..Default::default() } }
    pub fn needs(mut self, p: Prop, c: Cmp, v: u8) -> Self { let _ = self.need.try_push((p, c, v)); self }
    #[inline] pub fn matches(&self, kind: Kinds, key: Sym, tags: &[Sym], props: &crate::Props) -> bool {
        self.kinds.matches(kind) && (self.id.is_none() || self.id == key) && (self.tag.is_none() || tags.contains(&self.tag))
            && self.need.iter().all(|&(p, c, v)| c.test(props.get(p), v))
    }
}

/// What a block becomes. See `BlockDef::forms`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord, Serialize, Deserialize)] #[repr(u8)]
pub enum Form { Burnt = 0, Melted, Frozen, Soaked, Dried, Grown, Withered, Rotted }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Where { Here, Above, Below, Other, Target, Offset(i8, i8, i8), RandomNear { r: u8, sel: Sel }, Ring { r: u8, sel: Sel, max: u8 } }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)] pub enum BlockRef { Id(Sym), Me, Air, Form(Form) }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)] pub enum SpawnRef { Species(Sym), Same }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)] pub enum Phase { Dawn, Day, Dusk, Night, Noon, Midnight, Moonrise }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize, Default)] pub enum WeatherKind { #[default] Clear, Cloudy, Rain, Storm, Snow, Fog, Ash }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)] pub enum DamageKind { Blunt, Pierce, Fire, Cold, Shock, Poison, Fall, Drown, Hunger, Magic }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)] pub enum PushDir { Away, Toward, Up, Down, Facing }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize, Default)]
pub enum GoalKind { #[default] Idle, Wander, Flee, Attack, Follow, Seek, Take, Guard, Worship, Sleep, Graze, Return, Work, Talk, Gather }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize, Default)]
pub enum Mood { #[default] Content, Joy, Anger, Fear, Sorrow, Awe, Disgust, Curiosity }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord, Serialize, Deserialize)] pub enum Scope { World, Region, Me }
/// Engine-owned counters are listed in docs/SPEC.md; content may only write counters whose id starts with `c_`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord, Serialize, Deserialize)] pub struct CounterKey { pub scope: Scope, pub id: Sym }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Trigger {
    RandomTick, Every { ticks: u16 },
    Placed, Broken { by: Sel }, NeighborChanged, Touched { by: Sel }, Hit { by: Sel }, Strikes { what: Sel },
    Used, Eaten, Ate { what: Sel }, FlagSet(Flag), FlagCleared(Flag), LevelMax,
    Born, Hurt, Died { by: Sel }, Killed { what: Sel }, Sees { what: Sel }, Hears { min_r: u8 },
    DayPhase(Phase), Weather(WeatherKind), Counter { key: CounterKey, cmp: Cmp, v: i32 }, Spoken { topic: Sym }, Signal(Sym),
}
impl Trigger {
    pub const COUNT: usize = 25;
    pub const fn index(&self) -> usize {
        use Trigger::*;
        match self { RandomTick => 0, Every { .. } => 1, Placed => 2, Broken { .. } => 3, NeighborChanged => 4, Touched { .. } => 5, Hit { .. } => 6, Strikes { .. } => 7, Used => 8, Eaten => 9, Ate { .. } => 10, FlagSet(_) => 11, FlagCleared(_) => 12, LevelMax => 13, Born => 14, Hurt => 15, Died { .. } => 16, Killed { .. } => 17, Sees { .. } => 18, Hears { .. } => 19, DayPhase(_) => 20, Weather(_) => 21, Counter { .. } => 22, Spoken { .. } => 23, Signal(_) => 24 }
    }
}

/// All must pass. `not` inverts.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)] pub struct Condition { #[serde(default)] pub not: bool, pub c: Cond }
impl From<Cond> for Condition { fn from(c: Cond) -> Self { Condition { not: false, c } } }
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Cond {
    Prop { who: Who, prop: Prop, cmp: Cmp, v: u8 }, Flag { who: Who, flag: Flag }, Level { who: Who, cmp: Cmp, v: u8 }, Is { who: Who, sel: Sel },
    Near { what: Sel, r: u8, cmp: Cmp, n: u8 }, /// dirs: bit per Face
    Adjacent { what: Sel, dirs: u8 },
    Light { cmp: Cmp, v: u8 }, Phase(Phase), Weather(WeatherKind), Biome(Sym), Height { cmp: Cmp, y: u8 },
    Health { who: Who, cmp: Cmp, pct: u8 }, Holding { who: Who, what: Sel }, Counter { key: CounterKey, cmp: Cmp, v: i32 },
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Effect {
    SetBlock { at: Where, to: BlockRef }, SetFlag { at: Where, flag: Flag, on: bool }, SetLevel { at: Where, delta: i8 },
    Spread { to: BlockRef, into: Sel, dirs: u8, count: u8 }, Break { at: Where, drop: bool }, Explode { r: u8, power: u8 },
    Spawn { what: SpawnRef, count: u8, r: u8, inherit: bool }, Transform { who: Who, into: Sym },
    Damage { who: Who, amount: u8, kind: DamageKind }, Heal { who: Who, amount: u8 },
    /// dur 0 = permanent
    ModProp { who: Who, prop: Prop, op: Math, v: u8, dur: u16 },
    Push { who: Who, dir: PushDir, force: u8 }, Teleport { who: Who, r: u8 }, Drop { item: Sym, count: u8 }, Consume,
    Goal { who: Who, goal: GoalKind, toward: Who, dur: u16 }, Feel { at: Where, mood: Mood, delta: i8 }, Remember { who: Who, fact: Sym, about: Who },
    Teach { whom: Sel, r: u8, rule: Sym }, Count { key: CounterKey, delta: i16 }, Emit { signal: Sym, r: u8 }, Weather { kind: WeatherKind, dur: u16 },
    Fx { fx: Sym, sound: Sym }, Say { line: Sym }, Record { kind: Sym },
}
impl Effect {
    /// Budget units. 0 = free.
    pub fn cost(&self) -> u32 {
        use Effect::*;
        let n = |w: &Where| if let Where::Ring { max, .. } = w { (*max).max(1) as u32 } else { 1 };
        match self {
            SetBlock { at, .. } | SetLevel { at, .. } => n(at), SetFlag { at, flag, .. } => n(at) * if *flag == Flag::Burning { 2 } else { 1 },
            Spread { count, .. } => 2 * *count as u32, Break { at, .. } => 2 * n(at), Explode { r, .. } => (*r as u32).pow(3).max(1), Spawn { count, .. } => 8 * *count as u32,
            Transform { .. } => 4, Drop { count, .. } => *count as u32, Teach { .. } => 16, Emit { .. } => 1, Weather { .. } => 50, _ => 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)] #[serde(default)] pub struct Budget { pub cap: u8, pub regen: u8 }
impl Default for Budget { fn default() -> Self { Budget { cap: 8, regen: 4 } } }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// Name, only needed when another rule teaches it.
    #[serde(default)] pub id: Sym,
    pub on: Trigger,
    #[serde(default, rename = "when")] pub conds: ArrayVec<Condition, 4>,
    #[serde(rename = "do")] pub effects: ArrayVec<Effect, 4>,
    /// Per 10_000.
    #[serde(default = "ten_k")] pub chance: u16,
    /// Ticks.
    #[serde(default)] pub cooldown: u16,
    #[serde(default)] pub budget: Budget,
}
fn ten_k() -> u16 { 10_000 }
impl Rule {
    pub fn new(on: Trigger, conds: &[Cond], effects: &[Effect]) -> Self {
        Rule { id: Sym::NONE, on, conds: conds.iter().take(4).cloned().map(Condition::from).collect(), effects: effects.iter().take(4).cloned().collect(), chance: 10_000, cooldown: 0, budget: Budget::default() }
    }
    pub fn chance_pct(mut self, pct: f32) -> Self { self.chance = (pct * 100.0).clamp(0.0, 10_000.0) as u16; self }
    pub fn cooldown(mut self, t: u16) -> Self { self.cooldown = t; self }
    pub fn budget(mut self, cap: u8, regen: u8) -> Self { self.budget = Budget { cap, regen }; self }
}
