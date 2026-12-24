//! Villager minds: needs, moods, memories, relations, beliefs, jobs, talk. Bodies live in ws-sim.
use serde::{Deserialize, Serialize}; use ws_types::*;
#[derive(Clone, Default, Serialize, Deserialize)] pub struct MindState {}
impl MindState {
    pub fn new(_s: &WorldSettings) -> Self { Self::default() }
    /// The sim created a villager body for this person.
    pub fn add(&mut self, _id: EntityId, _v: &AuthoredVillager) {}
    /// Make up a person (births, settlers, larger villages). Deterministic.
    pub fn invent(_seed: u64, _n: u32, _home: BlockPos) -> AuthoredVillager { AuthoredVillager::default() }
    /// Once per tick. Hears Event::Said etc., emits goals, speech, trades and belief laws as ops.
    pub fn step(&mut self, _w: &dyn WorldRead, _events: &[Event], _ops: &mut Vec<Op>) {}
    pub fn talk_view(&self, _w: &dyn WorldRead, _id: EntityId) -> Option<TalkView> { None }
    pub fn name(&self, _id: EntityId) -> Option<&str> { None }
    pub fn look(&self, _id: EntityId) -> Option<&Appearance> { None }
    /// Price in value units; None = will not trade.
    pub fn price(&self, _w: &dyn WorldRead, _with: EntityId, _t: Thing) -> Option<u16> { None }
    /// (topic hash, percent of villagers holding it)
    pub fn adoption(&self) -> Vec<(u64, u8)> { vec![] }
    /// AI wrote a nicer line for a reply already given.
    pub fn enrich(&mut self, _id: EntityId, _line: &str) {}
}
