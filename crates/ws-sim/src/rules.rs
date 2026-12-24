//! OWNER: rule engine agent. The lead created this skeleton only so the crate compiles; everything in here is yours.
//! Keep the signatures marked "called by the lead". Contract: docs/build/sim-internals.md.
use crate::world::World;
use serde::{Deserialize, Serialize};
use ws_types::*;

/// All saved state of the rule engine (budgets, cooldowns, counters, active cells...). Saved with postcard:
/// use Vec/BTreeMap, never HashMap (the bytes feed `state_hash`).
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct RuleState {}

/// What hosts a rule that the lead raises a trigger on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Host { Cell(BlockPos), Entity(EntityId), /** item held (or dropped) by `holder` */ Item { holder: EntityId, item: Sym }, Spell { caster: EntityId, spell: Sym } }
/// One trigger raised from outside the rule engine. `trig` = `Trigger::index()` of the trigger kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fire { pub trig: u8, pub host: Host, /** trigger counterpart (Who::Other) */ pub other: EntityId, pub at: BlockPos, /** what the player or spell aims at (Who::Target / Where::Target) */ pub target: EntityId, pub target_at: BlockPos, pub flag: u8 }
impl Fire {
    pub fn new(trig: &Trigger, host: Host, at: BlockPos) -> Fire { Fire { trig: trig.index() as u8, host, other: EntityId::NONE, at, target: EntityId::NONE, target_at: at, flag: 0 } }
    pub fn by(mut self, other: EntityId) -> Fire { self.other = other; self }
    pub fn aim(mut self, target: EntityId, at: BlockPos) -> Fire { self.target = target; self.target_at = at; self }
}

/// Called by the lead: the registry or the law set changed (also once after new/load). Recompile indices.
pub fn rebuild(_w: &mut World) {}
/// Called by the lead: tick phase "rule engine" (events of last tick via `w.last_events()`, timers, active cells, random ticks).
pub fn step(_w: &mut World) {}
/// Called by the lead: a trigger happened on a host (Used, Eaten, Placed, Broken, Hit, Strikes, Touched...). Run or queue its rules.
pub fn fire(_w: &mut World, _f: Fire) {}
/// Called by the lead: run these ad-hoc rules now as if their trigger fired (spell casts). `power` 0..=100 scales amounts.
pub fn run(_w: &mut World, _rules: &[Rule], _f: Fire, _power: u8) {}
/// Called by the lead: a column became active (`loaded`) or is about to be dropped. Catch-up ticks, active cells, census.
pub fn on_column(_w: &mut World, _c: ColumnPos, _loaded: bool) {}
