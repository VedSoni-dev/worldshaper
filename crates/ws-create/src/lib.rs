//! Crafting, fusion, describe-anything and magic. Fusion and describe are pure functions.
pub mod magic;
use ws_types::*;
pub struct Made { pub creation: Creation, /** 0..=100 */ pub instability: u8, /** colour for the forming effect */ pub color: u32, /** why it came out like this, plain sentences */ pub notes: Vec<String>, /** words understood / ignored, for highlighting */ pub words: Vec<(String, bool)> }
/// Commutative. Same inputs give the same result in every world.
pub fn fuse(_a: Thing, _b: Thing, _binder: Option<Thing>, _reg: &Registry) -> Result<Made, String> { Err("not yet".into()) }
/// Any sentence makes something. Never fails on real text; needs no AI.
pub fn describe(_words: &str, _reg: &Registry) -> Result<Made, String> { Err("not yet".into()) }
/// "a frozen world of giant spiders with two moons" -> settings, plus a truth to become the first law.
pub fn world_from_words(_words: &str) -> (WorldSettings, String) { (WorldSettings::default(), String::new()) }
/// A sentence -> law with real effects ("nothing dies here", "trees hate fire").
pub fn truth_to_law(_words: &str, _reg: &Registry) -> Option<Law> { None }
/// Stats of a tool or armour stack from its material and tuning.
#[derive(Clone, Copy, Debug, Default, PartialEq)] pub struct ToolStats { pub bite: u8, pub speed: u8, pub damage: u16, pub endurance: u16, pub guard: u8 }
pub fn tool_stats(_s: &ItemStack, _reg: &Registry) -> ToolStats { ToolStats { bite: 30, speed: 0, damage: 4, endurance: 0, guard: 0 } }
/// Can this be made from `slots`? Returns what to take from each slot.
pub fn craft_plan(_r: &RecipeDef, _count: u8, _slots: &[ItemStack], _material: Option<u8>, _reg: &Registry) -> Option<Vec<(u8, u16)>> { None }
