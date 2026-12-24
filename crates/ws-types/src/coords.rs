//! World coordinates. 1 block = 1 m. Y is up. Sections are 32^3, columns are 8 sections tall.
use glam::{IVec3, Vec3};
use serde::{Deserialize, Serialize};

pub const SECTION_BITS: i32 = 5;
pub const SECTION_SIZE: i32 = 1 << SECTION_BITS;
pub const SECTION_VOLUME: usize = (SECTION_SIZE * SECTION_SIZE * SECTION_SIZE) as usize;
pub const COLUMN_SECTIONS: i32 = 8;
pub const WORLD_HEIGHT: i32 = SECTION_SIZE * COLUMN_SECTIONS;
pub const DEFAULT_SEA_LEVEL: i32 = 96;
/// The "chunk" that players see in the view-distance slider.
pub const VIEW_CHUNK: i32 = 16;
/// Players and edits are confined to +/- this many blocks so that f32 maths stays exact enough.
pub const WORLD_LIMIT: i32 = 1 << 20;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)]
pub struct BlockPos { pub x: i32, pub y: i32, pub z: i32 }

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)]
pub struct SectionPos { pub x: i32, pub y: i32, pub z: i32 }

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)]
pub struct ColumnPos { pub x: i32, pub z: i32 }

impl BlockPos {
    pub const fn new(x: i32, y: i32, z: i32) -> Self { Self { x, y, z } }
    #[inline] pub fn from_vec(v: Vec3) -> Self { Self::new(v.x.floor() as i32, v.y.floor() as i32, v.z.floor() as i32) }
    #[inline] pub fn section(self) -> SectionPos { SectionPos { x: self.x >> SECTION_BITS, y: self.y >> SECTION_BITS, z: self.z >> SECTION_BITS } }
    #[inline] pub fn column(self) -> ColumnPos { ColumnPos { x: self.x >> SECTION_BITS, z: self.z >> SECTION_BITS } }
    /// Index inside its section, see [`local_index`].
    #[inline] pub fn local(self) -> usize {
        let m = SECTION_SIZE - 1;
        local_index((self.x & m) as usize, (self.y & m) as usize, (self.z & m) as usize)
    }
    #[inline] pub fn offset(self, dx: i32, dy: i32, dz: i32) -> Self { Self::new(self.x + dx, self.y + dy, self.z + dz) }
    #[inline] pub fn step(self, f: Face) -> Self { let d = f.dir(); self.offset(d.x, d.y, d.z) }
    #[inline] pub fn up(self) -> Self { self.offset(0, 1, 0) }
    #[inline] pub fn down(self) -> Self { self.offset(0, -1, 0) }
    /// Centre of the block.
    #[inline] pub fn center(self) -> Vec3 { Vec3::new(self.x as f32 + 0.5, self.y as f32 + 0.5, self.z as f32 + 0.5) }
    #[inline] pub fn min(self) -> Vec3 { Vec3::new(self.x as f32, self.y as f32, self.z as f32) }
    #[inline] pub fn ivec(self) -> IVec3 { IVec3::new(self.x, self.y, self.z) }
    #[inline] pub fn in_height(self) -> bool { self.y >= 0 && self.y < WORLD_HEIGHT }
    #[inline] pub fn dist2(self, o: Self) -> i64 {
        let (x, y, z) = ((self.x - o.x) as i64, (self.y - o.y) as i64, (self.z - o.z) as i64);
        x * x + y * y + z * z
    }
}

impl SectionPos {
    pub const fn new(x: i32, y: i32, z: i32) -> Self { Self { x, y, z } }
    #[inline] pub fn origin(self) -> BlockPos { BlockPos::new(self.x << SECTION_BITS, self.y << SECTION_BITS, self.z << SECTION_BITS) }
    #[inline] pub fn column(self) -> ColumnPos { ColumnPos { x: self.x, z: self.z } }
    #[inline] pub fn step(self, f: Face) -> Self { let d = f.dir(); Self::new(self.x + d.x, self.y + d.y, self.z + d.z) }
    #[inline] pub fn in_height(self) -> bool { self.y >= 0 && self.y < COLUMN_SECTIONS }
}

impl ColumnPos {
    pub const fn new(x: i32, z: i32) -> Self { Self { x, z } }
    #[inline] pub fn section(self, y: i32) -> SectionPos { SectionPos::new(self.x, y, self.z) }
    #[inline] pub fn origin(self) -> BlockPos { BlockPos::new(self.x << SECTION_BITS, 0, self.z << SECTION_BITS) }
    #[inline] pub fn dist2(self, o: Self) -> i64 { let (x, z) = ((self.x - o.x) as i64, (self.z - o.z) as i64); x * x + z * z }
}

/// Voxel order: x fastest, then z, then y. (y layers are contiguous.)
#[inline] pub fn local_index(x: usize, y: usize, z: usize) -> usize { x | (z << 5) | (y << 10) }
#[inline] pub fn local_from_index(i: usize) -> (usize, usize, usize) { (i & 31, i >> 10, (i >> 5) & 31) }

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[repr(u8)]
pub enum Face { PosX = 0, NegX = 1, PosY = 2, NegY = 3, PosZ = 4, NegZ = 5 }

impl Face {
    pub const ALL: [Face; 6] = [Face::PosX, Face::NegX, Face::PosY, Face::NegY, Face::PosZ, Face::NegZ];
    pub const SIDES: [Face; 4] = [Face::PosX, Face::NegX, Face::PosZ, Face::NegZ];
    #[inline] pub const fn dir(self) -> IVec3 {
        match self {
            Face::PosX => IVec3::new(1, 0, 0), Face::NegX => IVec3::new(-1, 0, 0),
            Face::PosY => IVec3::new(0, 1, 0), Face::NegY => IVec3::new(0, -1, 0),
            Face::PosZ => IVec3::new(0, 0, 1), Face::NegZ => IVec3::new(0, 0, -1),
        }
    }
    #[inline] pub const fn opposite(self) -> Face {
        match self { Face::PosX => Face::NegX, Face::NegX => Face::PosX, Face::PosY => Face::NegY, Face::NegY => Face::PosY, Face::PosZ => Face::NegZ, Face::NegZ => Face::PosZ }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn negative_coords_round_trip() {
        for p in [BlockPos::new(-1, 0, -33), BlockPos::new(31, 255, 32), BlockPos::new(-64, 95, 7)] {
            let o = p.section().origin();
            let (x, y, z) = local_from_index(p.local());
            assert_eq!(p, o.offset(x as i32, y as i32, z as i32));
        }
    }
}
