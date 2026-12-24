//! Divergence: deeds -> pressure -> omen -> law. Plus the History book and the hidden Director.
pub mod director;
use serde::{Deserialize, Serialize}; use ws_types::*;
/// Complete saved state of the law system. Owned by ws-sim's World.
#[derive(Clone, Default, Serialize, Deserialize)] pub struct LawState { pub laws: Vec<Law>, pub history: Vec<HistoryEntry> }
impl LawState {
    pub fn new(_s: &WorldSettings) -> Self { Self::default() }
    /// Once per tick, after the sim produced its events. Reads the world, requests changes through ops.
    pub fn step(&mut self, _w: &dyn WorldRead, _events: &[Event], _ops: &mut Vec<Op>) {}
    /// The sim calls this when it accepts Op::ProposeLaw. Returns the id, or None when refused (cap, locked conflict).
    pub fn enact(&mut self, _law: Law, _tick: u64) -> Option<LawId> { None }
    /// Player or magic changes a law's status. Writes the history entry.
    pub fn set_status(&mut self, _id: LawId, _st: LawStatus, _by: &str, _tick: u64) -> bool { false }
    pub fn record(&mut self, _e: HistoryEntry) -> EntryId { EntryId(0) }
    /// Laws that currently apply.
    pub fn active(&self) -> impl Iterator<Item = &Law> { self.laws.iter().filter(|l| matches!(l.status, LawStatus::Active | LawStatus::Locked)) }
    /// Product of all active laws for a dial, clamped. 100 = unchanged. Tints: last wins, 0 = none.
    pub fn dial(&self, d: Dial) -> u32 { if matches!(d, Dial::SkyTint | Dial::GrassTint | Dial::WaterTint) { 0 } else { 100 } }
    /// For the book's "Forming" page, strongest first.
    pub fn pressures(&self) -> Vec<Pressure> { vec![] }
    /// Laws that a revert would also end.
    pub fn dependents(&self, _id: LawId) -> Vec<LawId> { vec![] }
    pub fn signature(&self, _w: &dyn WorldRead) -> Signature { Signature::default() }
}
/// Compact fingerprint used to compare two worlds.
#[derive(Clone, Default, Debug, Serialize, Deserialize)] pub struct Signature { pub laws: Vec<(u64, u16)>, pub props: Vec<(u64, Props)>, pub eco: Vec<(u64, u16)>, pub beliefs: Vec<(u64, u8)>, pub dials: Vec<(Dial, u32)>, pub terrain: Vec<(u64, i32)> }
/// 0..=100.
pub fn distance(_a: &Signature, _b: &Signature) -> f32 { 0.0 }
