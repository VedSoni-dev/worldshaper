//! OWNER: creatures agent. Per-entity AI state. The shared body (`Entity`) and its storage are in world.rs (lead).
use serde::{Deserialize, Serialize};
/// Stored inside every `Entity` as `brain`. Put whatever the creature/villager code needs here.
/// Saved with postcard: no HashMap, no floats that can be NaN.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Brain {}
