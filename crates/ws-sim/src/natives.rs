//! OWNER: rule engine agent. Native behaviour of properties (falling, heat, cold, corrosion, explosions...).
use crate::world::World;
use ws_types::*;
/// Called by the lead: tick phase "falling" and other per-tick natives, after fluids and fire.
pub fn step(_w: &mut World) {}
/// Called by the lead (Op::Ignite, strikers): set a cell burning if it can burn. True when it caught.
pub fn ignite(_w: &mut World, _at: BlockPos, _by: EntityId) -> bool { false }
/// Called by the lead (Op::Explode): budgeted explosion.
pub fn explode(_w: &mut World, _at: BlockPos, _r: u8, _power: u8, _by: EntityId) {}
