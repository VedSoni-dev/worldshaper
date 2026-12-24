//! OWNER: creatures agent. Natural spawning, despawning, abstract populations.
use crate::world::World;
use glam::Vec3;
use ws_types::*;
/// Called by the lead: tick phase "spawn/despawn" (after ops were applied, before dead entities are swept).
pub fn step(_w: &mut World) {}
/// Called by the lead (Op::Spawn, Effect::Spawn, creative): make one creature. None at a cap or unknown species.
pub fn spawn_creature(_w: &mut World, _species: Sym, _at: Vec3) -> Option<EntityId> { None }
/// Called by the lead: a column became active (`loaded`) or is about to be dropped (fold its entities away).
pub fn on_column(_w: &mut World, _c: ColumnPos, _loaded: bool) {}
