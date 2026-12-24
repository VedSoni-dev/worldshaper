//! Shared types. Owned by the orchestrator: other crates must not edit this crate, ask instead.
pub mod coords; pub mod flow; pub mod law; pub mod limits; pub mod props; pub mod registry; pub mod rng; pub mod rules; pub mod settings; pub mod sym; pub mod text; pub mod things; pub mod validate;
pub use {coords::*, flow::*, law::*, props::*, registry::Registry, rng::Rng, rules::*, settings::*, sym::Sym, things::*};
pub use arrayvec::ArrayVec;
pub use glam;
/// Simulation ticks per second.
pub const TPS: u32 = 20;
pub const TICK_DT: f32 = 1.0 / TPS as f32;
/// Classic day. Tick 0 is sunrise, 12_000 sunset.
pub const DAY_TICKS: u64 = 24_000;
