//! Caves. Owned by the features agent; this is the day-one placeholder with the agreed signature.
use crate::{ColumnBuf, Generator};
/// Pass 2: remove stone. Must stay inside `buf` and be a pure function of world position.
/// `buf.ground` / `buf.water` give the terrain surface; do not open the sea or a lake into a cave by accident.
pub fn carve(_g: &Generator, _buf: &mut ColumnBuf) {}
