//! OWNER: creatures agent. Villager bodies (minds live in ws-mind).
use crate::world::World;
use ws_types::*;
/// Called by the lead (world start, Op::SpawnVillager): make the body. The lead then calls `mind.add(id, v)`
/// and stores the appearance row. Set `Entity::look` from `look_row`.
pub fn spawn_villager(_w: &mut World, _v: &AuthoredVillager, _look_row: u16) -> Option<EntityId> { None }
