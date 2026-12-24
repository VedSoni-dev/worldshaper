//! Fairness and safety rails. Every effect the Director wants passes through `allow` first.
use super::defs::{EvKind, EvTier};
use ws_types::*;

/// Radius around a base centre that events must respect.
pub const BASE_GUARD: i64 = 24;
pub const GRACE_START: u64 = 6000;
pub const GRACE_DEATH: u64 = 1200;
pub const GRACE_HP: u8 = 30;
pub const BASE_WARNED: u32 = 4800;
pub const BASE_BLOCKS: u32 = 64;
pub const SPECIES_MAX: u8 = 24;
pub const SPECIES_GAP: u64 = 12_000;
pub const TEMP_LAWS: u8 = 3;
pub const TEMP_TICKS: u32 = 6000;
pub const SPAWN_FAR: i64 = 48;
pub const STAMP_MAX: u8 = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Intent {
    /// The event itself going Active (or being seeded, for harmful Stirs).
    Activate,
    /// Destructive area effect around a point.
    Harm { at: BlockPos, r: u16 },
    /// Damage inside base number `base` of `Ctx::bases`.
    BaseHarm { base: usize },
    TempLaw, Law,
    /// A new species.
    Species,
    Spawn { at: BlockPos, have: u32, n: u8 },
    Stamp { at: BlockPos, size: (u8, u8, u8) },
    /// A villager dying from the event.
    Kill { relationship: u8, omens: u8, avertable: bool },
    /// A single nuisance block placed in the world.
    Litter { at: BlockPos },
}
#[derive(Clone, Copy, Debug)]
pub struct Ctx<'a> {
    pub tick: u64, pub mode: GameMode, pub disasters: bool, pub laws: bool, pub kind: EvKind, pub tier: EvTier, pub harmful: bool, pub warned: u32, /** A warning in words named the base. */ pub base_named: bool, pub faded: bool,
    pub player: BlockPos, pub hp: u8, pub last_death: Option<u64>, pub bases: &'a [(BlockPos, u16, u32)], pub base_cap_pct: u8, pub species_made: u8, pub last_species: Option<u64>, pub live_temp: u8,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict { Allow, /** Allowed inside this sphere only. */ Clip { center: BlockPos, r: u16 }, /** Allowed for at most this many blocks. */ Cap(u32), Deny(&'static str) }
impl Verdict { pub fn ok(self) -> bool { !matches!(self, Verdict::Deny(_)) } }

fn flat2(a: BlockPos, b: BlockPos) -> i64 { let (x, z) = ((a.x - b.x) as i64, (a.z - b.z) as i64); x * x + z * z }
pub fn guard(b: &(BlockPos, u16, u32)) -> i64 { (b.1 as i64).max(BASE_GUARD) }
/// Index of the base whose protected zone holds `p`.
pub fn in_base(bases: &[(BlockPos, u16, u32)], p: BlockPos, margin: i64) -> Option<usize> { bases.iter().position(|b| { let g = guard(b) + margin; flat2(b.0, p) <= g * g }) }
fn isqrt(v: i64) -> i64 { if v <= 0 { return 0; } let mut x = (v as f64).sqrt() as i64; while x * x > v { x -= 1; } while (x + 1) * (x + 1) <= v { x += 1; } x }
/// Player is recovering: early game, just died, or badly hurt.
pub fn grace(c: &Ctx) -> bool { c.tick < GRACE_START || c.last_death.is_some_and(|d| c.tick.saturating_sub(d) < GRACE_DEATH) || c.hp < GRACE_HP }

pub fn allow(e: &Intent, c: &Ctx) -> Verdict {
    use Verdict::*;
    let no_disaster = c.kind == EvKind::Disaster && (c.mode == GameMode::Peaceful || !c.disasters);
    match *e {
        Intent::Activate => { if no_disaster { Deny("disasters are off") } else if c.harmful && grace(c) { Deny("grace") } else { Allow } }
        Intent::Harm { at, r } => {
            if no_disaster { return Deny("disasters are off"); }
            if grace(c) { return Deny("grace"); }
            // Clipped at every base edge. Damage inside a base only ever comes through BaseHarm.
            let mut r = r as i64;
            for b in c.bases { let d = isqrt(flat2(b.0, at)) - guard(b); if d < r { r = d; } }
            if r < 8 { Deny("too close to a base") } else if r < 65_535 { Clip { center: at, r: r as u16 } } else { Allow }
        }
        Intent::BaseHarm { base } => {
            let Some(b) = c.bases.get(base) else { return Deny("no such base") };
            if no_disaster || grace(c) || c.faded || c.mode == GameMode::Creative || c.base_cap_pct == 0 { return Deny("bases are safe"); }
            if c.tier != EvTier::U || c.warned < BASE_WARNED || !c.base_named { return Deny("not warned enough"); }
            if RegionId::of(c.player) != RegionId::of(b.0) { return Deny("nobody home"); }
            let cap = (b.2 * c.base_cap_pct as u32 / 100).min(BASE_BLOCKS);
            if cap == 0 { Deny("bases are safe") } else { Cap(cap) }
        }
        Intent::TempLaw => { if !c.laws { Deny("laws are off") } else if c.live_temp >= TEMP_LAWS { Deny("too many passing laws") } else if no_disaster { Deny("disasters are off") } else if c.harmful && grace(c) { Deny("grace") } else { Allow } }
        Intent::Law => { if !c.laws { Deny("laws are off") } else if c.harmful && c.faded { Deny("faded events leave nothing lasting") } else if c.harmful && grace(c) { Deny("grace") } else { Allow } }
        Intent::Species => { if c.species_made >= SPECIES_MAX { Deny("species cap") } else if c.last_species.is_some_and(|t| c.tick.saturating_sub(t) < SPECIES_GAP) { Deny("species gap") } else { Allow } }
        Intent::Spawn { at, have, n } => {
            if flat2(at, c.player) < SPAWN_FAR * SPAWN_FAR { Deny("too close to the player") } else if in_base(c.bases, at, 0).is_some() { Deny("inside a base") }
            else if have + n as u32 > limits::PER_SPECIES as u32 { Deny("species is full") } else { Allow }
        }
        Intent::Stamp { at, size } => {
            if size.0 > STAMP_MAX || size.1 > STAMP_MAX || size.2 > STAMP_MAX { Deny("stamp too large") } else if in_base(c.bases, at, STAMP_MAX as i64).is_some() { Deny("inside a base") } else { Allow }
        }
        Intent::Kill { relationship, omens, avertable } => { if c.faded { Deny("faded") } else if grace(c) { Deny("grace") } else if relationship >= 60 && (omens < 2 || !avertable) { Deny("a friend") } else { Allow } }
        Intent::Litter { at } => { if in_base(c.bases, at, 0).is_some() { Deny("inside a base") } else if c.harmful && grace(c) { Deny("grace") } else { Allow } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ctx(bases: &[(BlockPos, u16, u32)]) -> Ctx<'_> { Ctx { tick: 50_000, mode: GameMode::Survival, disasters: true, laws: true, kind: EvKind::Disaster, tier: EvTier::U, harmful: true, warned: 6000, base_named: true, faded: false, player: BlockPos::new(10, 64, 10), hp: 100, last_death: None, bases, base_cap_pct: 3, species_made: 0, last_species: None, live_temp: 0 } }
    #[test] fn bases_clip_and_cap() {
        let bases = [(BlockPos::new(0, 64, 0), 16, 400)];
        assert_eq!(allow(&Intent::Harm { at: BlockPos::new(60, 64, 0), r: 64 }, &ctx(&bases)), Verdict::Clip { center: BlockPos::new(60, 64, 0), r: 36 });
        assert!(!allow(&Intent::Harm { at: BlockPos::new(20, 64, 0), r: 64 }, &ctx(&bases)).ok());
        assert_eq!(allow(&Intent::BaseHarm { base: 0 }, &ctx(&bases)), Verdict::Cap(12));
        let mut c = ctx(&bases); c.warned = 4700; assert!(!allow(&Intent::BaseHarm { base: 0 }, &c).ok());
        let mut c = ctx(&bases); c.base_named = false; assert!(!allow(&Intent::BaseHarm { base: 0 }, &c).ok());
        let mut c = ctx(&bases); c.player = BlockPos::new(900, 64, 0); assert!(!allow(&Intent::BaseHarm { base: 0 }, &c).ok());
        let mut c = ctx(&bases); c.base_cap_pct = 0; assert!(!allow(&Intent::BaseHarm { base: 0 }, &c).ok());
        let mut c = ctx(&bases); c.mode = GameMode::Creative; assert!(!allow(&Intent::BaseHarm { base: 0 }, &c).ok());
        let big = [(BlockPos::new(0, 64, 0), 16, 9000)]; assert_eq!(allow(&Intent::BaseHarm { base: 0 }, &ctx(&big)), Verdict::Cap(64));
    }
    #[test] fn grace_modes_and_budgets() {
        let mut c = ctx(&[]); c.tick = 5999; assert!(!allow(&Intent::Activate, &c).ok());
        let mut c = ctx(&[]); c.last_death = Some(49_000); assert!(!allow(&Intent::Activate, &c).ok()); c.last_death = Some(48_000); assert!(allow(&Intent::Activate, &c).ok());
        let mut c = ctx(&[]); c.hp = 29; assert!(!allow(&Intent::Harm { at: BlockPos::new(500, 0, 0), r: 32 }, &c).ok());
        let mut c = ctx(&[]); c.mode = GameMode::Peaceful; assert!(!allow(&Intent::Activate, &c).ok()); c.kind = EvKind::Miracle; c.harmful = false; assert!(allow(&Intent::Activate, &c).ok());
        let mut c = ctx(&[]); c.species_made = 24; assert!(!allow(&Intent::Species, &c).ok());
        let mut c = ctx(&[]); c.last_species = Some(40_000); assert!(!allow(&Intent::Species, &c).ok()); c.last_species = Some(38_000); assert!(allow(&Intent::Species, &c).ok());
        let mut c = ctx(&[]); c.live_temp = 3; assert!(!allow(&Intent::TempLaw, &c).ok());
        let mut c = ctx(&[]); c.faded = true; assert!(!allow(&Intent::Law, &c).ok());
        let c = ctx(&[]); assert!(!allow(&Intent::Spawn { at: BlockPos::new(30, 64, 10), have: 0, n: 4 }, &c).ok()); assert!(allow(&Intent::Spawn { at: BlockPos::new(80, 64, 10), have: 0, n: 4 }, &c).ok()); assert!(!allow(&Intent::Spawn { at: BlockPos::new(80, 64, 10), have: 46, n: 4 }, &c).ok());
        assert!(!allow(&Intent::Stamp { at: BlockPos::new(80, 64, 10), size: (6, 3, 3) }, &c).ok());
        assert!(!allow(&Intent::Kill { relationship: 70, omens: 1, avertable: true }, &c).ok()); assert!(allow(&Intent::Kill { relationship: 70, omens: 2, avertable: true }, &c).ok());
    }
}
