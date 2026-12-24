//! The authored Classic valley. Owned by the features agent; this is the day-one placeholder with the agreed signatures.
use crate::{ColumnBuf, Generator, Landmark};
use ws_types::*;

/// Authored ground at one position.
#[derive(Clone, Copy, Debug)]
pub struct ValleyGround {
    /// Ground height: the top solid block is `floor(h)`.
    pub h: f32,
    /// 1 inside the authored rect, falling smoothly to 0 across the blend band. The terrain uses `lerp(procedural, h, w)`.
    pub w: f32,
    /// y of the top water cell, -1 for dry. Authoritative where `w >= 1`; in the band the sea still fills low ground.
    pub water: i32,
    /// Biome index to force where `w >= 0.5`, 255 = let the climate decide.
    pub biome: u8,
}

pub struct Valley;
impl Valley {
    /// None when the world has no authored valley (`!settings.classic_valley`).
    pub fn new(_settings: &WorldSettings, _reg: &Registry) -> Option<Valley> { None }
    /// None outside the rect and its blend band. Called for every terrain sample: keep it cheap and exact (no stored map).
    pub fn ground(&self, _x: i32, _z: i32) -> Option<ValleyGround> { None }
    /// Pass 6: paths, buildings, authored trees and anything else placed by hand.
    pub fn decorate(&self, _g: &Generator, _buf: &mut ColumnBuf) {}
    pub fn landmarks(&self, _out: &mut Vec<Landmark>) {}
    /// Feet position and facing (radians, 0 = north) of a new player.
    pub fn spawn(&self, g: &Generator) -> (BlockPos, f32) { (BlockPos::new(0, g.ground_y(0, 0) + 1, 0), 0.0) }
}
