//! The 63 composable properties. Meaning and native behaviour of each: docs/design/properties.md section 2.
use serde::{de::{MapAccess, SeqAccess, Visitor}, Deserialize, Deserializer, Serialize, Serializer};

macro_rules! props { ($($n:ident),+ $(,)?) => {
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord, Serialize, Deserialize)]
    #[repr(u8)] pub enum Prop { $($n),+ }
    impl Prop {
        pub const ALL: &'static [Prop] = &[$(Prop::$n),+];
        pub const fn name(self) -> &'static str { match self { $(Prop::$n => stringify!($n)),+ } }
    }
}; }
props!(
    Solid, Hard, Mass, Fluid, Loose, Opaque, Glow, Slick, Bouncy, Sticky, Climbable, Brittle, Buoyant, Porous,
    Heat, Cold, Flammable, Fuel, Meltable, Freezable, Wet, Conductive, Charged, Explosive, Corrosive, Toxic,
    Alive, Growth, Spread, Fertile, Edible, Healing, Hunger, Sunfed, Thirsty, Decay, Breeds, Aging,
    Speed, Jump, Flying, Swimming, Burrow, Strength, Armor, Sharp, Size, Aggressive, Fearful, Social, Curious, Tameable, Smart, Senses, Nocturnal, Stealth,
    Magic, Sacred, Dread, Value, Charm, Loud, Levity,
);
pub const PROP_COUNT: usize = 63;

impl Prop {
    pub fn from_index(i: u8) -> Option<Prop> { Prop::ALL.get(i as usize).copied() }
    pub fn from_name(s: &str) -> Option<Prop> { Prop::ALL.iter().copied().find(|p| p.name().eq_ignore_ascii_case(s)) }
}

/// Values are 0..=100, 0 = absent. Slot 63 is reserved and always 0.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Props(pub [u8; 64]);
impl Default for Props { fn default() -> Self { Props([0; 64]) } }
impl std::ops::Index<Prop> for Props { type Output = u8; #[inline] fn index(&self, p: Prop) -> &u8 { &self.0[p as usize] } }

impl Props {
    pub const EMPTY: Props = Props([0; 64]);
    #[inline] pub fn get(&self, p: Prop) -> u8 { self.0[p as usize] }
    #[inline] pub fn set(&mut self, p: Prop, v: u8) { self.0[p as usize] = v.min(100); }
    #[inline] pub fn has(&self, p: Prop) -> bool { self.0[p as usize] != 0 }
    pub fn with(mut self, p: Prop, v: u8) -> Self { self.set(p, v); self }
    pub fn of(list: &[(Prop, u8)]) -> Self { let mut s = Self::default(); for &(p, v) in list { s.set(p, v); } s }
    pub fn apply(&mut self, p: Prop, op: crate::rules::Math, v: u8) {
        use crate::rules::Math::*;
        let c = self.get(p);
        self.set(p, match op { Add => c.saturating_add(v), Sub => c.saturating_sub(v), Set => v, Min => c.min(v), Max => c.max(v) });
    }
    pub fn iter(&self) -> impl Iterator<Item = (Prop, u8)> + '_ { Prop::ALL.iter().map(|&p| (p, self.get(p))).filter(|x| x.1 != 0) }
    /// Clamp to 0..=100 and clear the reserved slot.
    pub fn sanitize(&mut self) { for v in &mut self.0 { *v = (*v).min(100); } self.0[63] = 0; }
    /// Strongest properties first.
    pub fn top(&self, n: usize) -> Vec<(Prop, u8)> { let mut v: Vec<_> = self.iter().collect(); v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0))); v.truncate(n); v }
    /// Sum of absolute differences.
    pub fn distance(&self, o: &Props) -> u32 { self.0.iter().zip(&o.0).map(|(a, b)| a.abs_diff(*b) as u32).sum() }
}
impl std::fmt::Debug for Props { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.debug_map().entries(self.iter()).finish() } }
// Human formats: {Solid: 100, Hard: 12}. Binary: list of (index, value).
impl Serialize for Props {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if s.is_human_readable() { s.collect_map(self.iter()) } else { s.collect_seq(self.iter().map(|(p, v)| (p as u8, v)).collect::<Vec<_>>()) }
    }
}
impl<'de> Deserialize<'de> for Props {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Props;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("properties") }
            fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Props, A::Error> { let mut p = Props::default(); while let Some((k, v)) = m.next_entry::<Prop, u8>()? { p.set(k, v); } Ok(p) }
            fn visit_seq<A: SeqAccess<'de>>(self, mut m: A) -> Result<Props, A::Error> { let mut p = Props::default(); while let Some((k, v)) = m.next_element::<(u8, u8)>()? { if let Some(k) = Prop::from_index(k) { p.set(k, v); } } Ok(p) }
        }
        if d.is_human_readable() { d.deserialize_map(V) } else { d.deserialize_seq(V) }
    }
}
