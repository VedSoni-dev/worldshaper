//! Hidden storyteller. Design: docs/design/director.md.
use serde::{Deserialize, Serialize}; use ws_types::*;
#[derive(Clone, Default, Serialize, Deserialize)] pub struct Director {}
impl Director {
    pub fn new(_s: &WorldSettings) -> Self { Self::default() }
    pub fn step(&mut self, _w: &dyn WorldRead, _law: &crate::LawState, _events: &[Event], _ops: &mut Vec<Op>) {}
}
