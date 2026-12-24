//! OWNER: creatures agent. Creature behaviour. Contract: docs/build/sim-internals.md.
use crate::world::World;
use serde::{Deserialize, Serialize};
use ws_types::*;
/// Global saved state of creatures (region populations, budgets...). Vec/BTreeMap only.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct CreatureState {}
/// Called by the lead: tick phase "creatures / villager bodies" (all EntKind::Creature, Villager, Projectile).
pub fn step(_w: &mut World) {}
/// Called by the lead: registry changed or world loaded. Refresh instance props and caches.
pub fn rebuild(_w: &mut World) {}
/// Called by the lead for Op::Goal and by the rule engine for Effect::Goal.
pub fn set_goal(_w: &mut World, _who: EntityId, _goal: GoalKind, _target: EntityId, _at: BlockPos, _ticks: u16, _speed_pct: u8) {}
/// Called by the lead: the player used hotbar slot `slot` on a creature (feed, tame, shear, mount). True = handled.
pub fn use_on(_w: &mut World, _who: EntityId, _slot: u8) -> bool { false }
