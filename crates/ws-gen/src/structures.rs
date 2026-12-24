//! Generated structures. Owned by the features agent; this is the day-one placeholder with the agreed signatures.
use crate::{ColumnBuf, Generator, Landmark};
/// Pass 5: stamp `Registry::structure_spawns`.
pub fn place(_g: &Generator, _buf: &mut ColumnBuf) {}
/// Append generated structures whose anchor may lie within r blocks of (x, z). The caller filters by exact distance.
pub fn landmarks(_g: &Generator, _x: i32, _z: i32, _r: i32, _out: &mut Vec<Landmark>) {}
