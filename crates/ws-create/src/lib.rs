//! Crafting, fusion, describe-anything and magic. Fusion and describe are pure functions of their inputs and the registry.
//! How it works and how to tune it: docs/build/create.md.
pub mod acts;
pub mod building;
pub mod color;
pub mod describe;
pub mod fusion;
pub mod hear;
pub mod lexicon;
pub mod magic;
pub mod make;
pub mod naming;
pub mod tools;
pub mod truth;
pub mod world;
pub mod worth;
use ws_types::*;

pub struct Made { pub creation: Creation, /** 0..=100 */ pub instability: u8, /** colour for the forming effect */ pub color: u32, /** why it came out like this, plain sentences */ pub notes: Vec<String>, /** words understood / ignored, for highlighting */ pub words: Vec<(String, bool)>, /** reactions it came through, by id: first-time discoveries are worth Wonder */ pub found: Vec<Sym> }

/// Commutative. Same inputs give the same result in every world.
pub fn fuse(a: Thing, b: Thing, binder: Option<Thing>, reg: &Registry) -> Result<Made, String> { fusion::fuse(a, b, binder, reg) }
/// Any sentence makes something. Never fails on real text; needs no AI.
pub fn describe(words: &str, reg: &Registry) -> Result<Made, String> { describe::describe(words, reg) }
/// `describe`, plus the things the sentence invents on the way ("a tree that grows gold apples" also makes the gold apple).
/// Register the parts first, then the main creation, or its rule about them is dropped by validation.
pub fn describe_parts(words: &str, reg: &Registry) -> Result<(Made, Vec<Made>), String> { describe::describe_parts(words, reg) }
/// "a frozen world of giant spiders with two moons" -> settings, plus a truth to become the first law.
/// `describe` for a maker who has only met part of the world. Words for things never met are heard as their closest
/// known cousin, with a note for each ("You have never seen keening. The world guesses: glass."). `known` is asked
/// about shipped and made things alike; shapes ("sword", "house") are always understood.
pub fn describe_known(words: &str, reg: &Registry, known: &dyn Fn(Thing) -> bool) -> Result<Made, String> { describe::describe_heard(words, reg, &hear::Known { thing: known, act: &|_| true }, false).map(|x| x.0) }
/// The same with behaviours too, and the parts a sentence invents (see `describe_parts`).
pub fn describe_heard(words: &str, reg: &Registry, known: &hear::Known, deep: bool) -> Result<(Made, Vec<Made>), String> { describe::describe_heard(words, reg, known, deep) }
pub fn world_from_words(words: &str) -> (WorldSettings, String) { world::world_from_words(words) }
/// A sentence -> law with real effects ("nothing dies here", "trees hate fire"). None when nothing in it can be made true.
pub fn truth_to_law(words: &str, reg: &Registry) -> Option<Law> { truth::truth_to_law(words, reg) }
pub use tools::{craft_plan, dig_ticks, hit_damage, tool_stats, ToolStats};
/// Problems in the word and reaction data, empty when all is well.
pub fn data_errors() -> Vec<String> { lexicon::lexicon().errors.iter().chain(&make::reactions().1).cloned().collect() }
