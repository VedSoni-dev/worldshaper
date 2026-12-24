//! OWNER: creatures agent. Damage to creatures and villagers, deaths, drops, projectiles.
use crate::world::World;
use ws_types::*;
/// Called by the lead and the rule engine for anything that is not the player (the lead routes `World::hurt`).
/// Applies armour, flinch, events (Hurt/Killed), death and drops. Returns damage dealt.
pub fn hurt(_w: &mut World, _who: EntityId, _amount: u16, _kind: DamageKind, _by: EntityId) -> u16 { 0 }
/// Called by the lead (Op::Kill): die now, with drops and events.
pub fn kill(_w: &mut World, _who: EntityId, _by: EntityId) {}
