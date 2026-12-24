//! Spells are Form + Verb + Subject compiled to rules. Strain, miscasts, law-bending. Design: docs/design/magic.md.
use serde::{Deserialize, Serialize}; use ws_types::*;
#[derive(Clone, Default, Serialize, Deserialize)] pub struct MagicState {}
/// What the sim should do for one cast: run `rules` (trigger Used) with this power, plus any miscast ops.
pub struct CastPlan { pub rules: Vec<Rule>, pub sway: u16, pub clean: bool, pub ops: Vec<Op> }
impl MagicState {
    pub fn new(_s: &WorldSettings) -> Self { Self::default() }
    pub fn cast(&mut self, _w: &dyn WorldRead, _caster: EntityId, _spell: &SpellDef, _at: BlockPos, _target: EntityId) -> CastPlan { CastPlan { rules: vec![], sway: 0, clean: true, ops: vec![] } }
    /// NPC magicians, strain decay, rituals, bends.
    pub fn step(&mut self, _w: &dyn WorldRead, _events: &[Event], _ops: &mut Vec<Op>) {}
    pub fn strain(&self, _at: BlockPos) -> u8 { 0 }
}
/// Fill in name, rules, sway, cooldown and colour from form, verb, subject, power.
pub fn compile(_d: &mut SpellDef) {}
