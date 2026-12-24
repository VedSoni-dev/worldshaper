//! OWNER: gifts agent (docs/GIFTS.md). The lead created this skeleton so that the call sites exist; everything
//! in here is yours. Keep the signatures marked "called by the lead" (docs/build/sim-internals.md, section Gifts).
use crate::world::World;
use serde::{Deserialize, Serialize};
use ws_types::*;

/// Saved state: levels, progress, Wonder, what has been met. Vec/BTreeMap only (the bytes feed `state_hash`).
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct GiftState { /** level 0..=3 per `Gift::ALL` index */ pub levels: [u8; 9], pub wonder: u16 }

/// Called by the lead wherever a power is used. 3 in Creative and when the world option gives powers from the
/// start, 0 when the option is None, else what was earned.
pub fn level(w: &World, g: Gift) -> u8 {
    if w.settings.mode == GameMode::Creative { return 3; }
    match w.settings.powers { Powers::Given => 3, Powers::None => 0, Powers::Earned => w.gifts.levels.get(g as usize).copied().unwrap_or(0).min(3) }
}
/// Called by the lead: tick phase after the rule engine, before the thinking crates (read `w.events_this_tick()`).
pub fn step(_w: &mut World) {}
/// Called by the lead when the HUD is rebuilt.
pub fn views(_w: &World) -> Vec<GiftView> { Vec::new() }
/// Called by the lead for the HUD jar.
pub fn wonder(w: &World) -> u16 { w.gifts.wonder }
/// Called by the lead: one line for the toast when a survival player tries a power they have not earned
/// (`need` = the level that would allow it).
pub fn hint(_w: &World, g: Gift, _need: u8) -> String { format!("You have not earned {} yet.", g.label()) }
/// Called by the lead before a survival creation starts forming: check the offering against its worth and take
/// the Wonder it costs. Err = refused, with the line to show. `offered` = the stacks that go into it.
pub fn offer(_w: &mut World, _c: &Creation, _offered: &[ItemStack]) -> Result<(), String> { Ok(()) }
