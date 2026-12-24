use crate::{light_column, LightScratch, LightSection, LightTable, Section};
use std::{cell::RefCell, sync::Arc};
use ws_types::*;

/// 32x32x256 blocks. `biomes` indexes Registry::biomes; `height` = y of the highest non-air cell + 1. Both indexed x | z << 5.
#[derive(Clone)]
pub struct Column { pub pos: ColumnPos, pub sections: [Arc<Section>; 8], pub light: [Arc<LightSection>; 8], pub biomes: Arc<[u8; 1024]>, pub height: Box<[u16; 1024]> }

thread_local! { static SCRATCH: RefCell<LightScratch> = RefCell::new(LightScratch::default()); }

impl Column {
    pub fn empty(pos: ColumnPos) -> Self { Column { pos, sections: std::array::from_fn(|_| Arc::new(Section::default())), light: std::array::from_fn(|_| Arc::new(LightSection::uniform(0xF0))), biomes: Arc::new([0; 1024]), height: Box::new([0; 1024]) } }

    /// Build from a function of world coordinates. Height is computed; light is not (call `light_alone`).
    pub fn from_fn(pos: ColumnPos, f: impl Fn(i32, i32, i32) -> Cell) -> Self {
        let mut c = Column::empty(pos);
        let o = pos.origin();
        let mut buf = vec![Cell::AIR; SECTION_VOLUME];
        for sy in 0..COLUMN_SECTIONS {
            for (i, b) in buf.iter_mut().enumerate() { let (x, y, z) = local_from_index(i); *b = f(o.x + x as i32, sy * SECTION_SIZE + y as i32, o.z + z as i32); }
            c.sections[sy as usize] = Arc::new(Section::from_cells(&buf));
        }
        c.recompute_height();
        c
    }

    /// Any position works: x and z wrap into the column, y outside the world is air.
    #[inline] pub fn get(&self, p: BlockPos) -> Cell { if p.in_height() { self.sections[(p.y >> 5) as usize].get(p.local()) } else { Cell::AIR } }

    /// Write one cell, keeping `height` right. Returns the old cell (air outside the world, where nothing is written).
    /// Light is not touched: tell the `LightEngine` with `edit(p, old, new)`.
    pub fn set(&mut self, p: BlockPos, c: Cell) -> Cell {
        if !p.in_height() { return Cell::AIR; }
        let s = &mut self.sections[(p.y >> 5) as usize];
        let old = s.get(p.local());
        if old == c { return old; }
        Arc::make_mut(s).set(p.local(), c);
        let i = ((p.x & 31) | (p.z & 31) << 5) as usize;
        let h = self.height[i] as i32;
        if !c.is_air() { if p.y >= h { self.height[i] = p.y as u16 + 1; } }
        else if p.y + 1 == h {
            let mut y = p.y - 1;
            while y >= 0 && self.sections[(y >> 5) as usize].get(local_index((p.x & 31) as usize, (y & 31) as usize, (p.z & 31) as usize)).is_air() {
                // Skip whole empty sections.
                if y & 31 == 31 && self.sections[(y >> 5) as usize].is_uniform().is_some() { y -= 32; } else { y -= 1; }
            }
            self.height[i] = (y + 1) as u16;
        }
        old
    }

    /// Raw light byte (sky high nibble, block low nibble). Above the world is full sky, below is dark.
    #[inline] pub fn light_raw(&self, p: BlockPos) -> u8 {
        if p.in_height() { self.light[(p.y >> 5) as usize].raw(p.local()) } else if p.y >= WORLD_HEIGHT { 0xF0 } else { 0 }
    }

    pub fn recompute_height(&mut self) {
        let mut left = 1024;
        let mut done = [false; 1024];
        self.height.fill(0);
        for sy in (0..COLUMN_SECTIONS as usize).rev() {
            let s = &self.sections[sy];
            if s.is_uniform().is_some_and(|c| c.is_air()) { continue; }
            let full = s.is_uniform().is_some();
            for y in (0..32usize).rev() {
                for i in 0..1024 {
                    if !done[i] && (full || !s.get(i | y << 10).is_air()) { done[i] = true; left -= 1; self.height[i] = (sy * 32 + y + 1) as u16; }
                }
                if left == 0 { return; }
            }
        }
    }

    /// Light from this column's own blocks only. Pure. Borders are stitched by the sim when columns meet
    /// (`LightEngine::column_added`).
    pub fn light_alone(&mut self, reg: &Registry) {
        let t = LightTable::new(reg);
        SCRATCH.with(|s| match s.try_borrow_mut() { Ok(mut s) => self.light_with(&t, &mut s), Err(_) => self.light_with(&t, &mut LightScratch::default()) });
    }
    /// `light_alone` with a table and buffers the caller keeps (no allocation beyond the light arrays themselves).
    pub fn light_with(&mut self, t: &LightTable, s: &mut LightScratch) { self.light = light_column(&self.sections, t, s); }

    /// Shrink sections that have become simpler. Returns bytes of block and light storage now held.
    pub fn compact(&mut self) -> usize {
        for s in &mut self.sections { if s.bits() != 0 && Arc::make_mut(s).compact() { /* narrowed */ } }
        self.heap_bytes()
    }
    pub fn heap_bytes(&self) -> usize { self.sections.iter().map(|s| s.heap_bytes()).sum::<usize>() + self.light.iter().map(|l| l.heap_bytes()).sum::<usize>() }
}

/// One tree of a distant tile, as `ws_gen` will plant it when the column is generated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LodTree { /** Trunk position in the column, 0..32. */ pub x: u8, pub z: u8, /** Lowest trunk block. */ pub y: u8, /** From there to the top of the crown, and the crown's radius in half metres. */ pub height: u8, pub radius: u8, pub shape: TreeShape, pub leaf: BlockId, pub trunk: BlockId, pub seed: u8 }
/// Distant terrain, 2 m cells, 16x16 per column.
#[derive(Clone, Debug)]
pub struct LodTile { pub pos: ColumnPos, pub height: [u8; 256], pub top: [BlockId; 256], pub canopy: [u8; 256], /** Leaf block of the tree whose crown `canopy` describes, per cell; AIR = unknown (the mesher falls back to `LodParams::leaf`). */ pub canopy_block: [BlockId; 256], pub water: [u32; 8], /** Every tree rooted in the column. */ pub trees: Vec<LodTree> }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn height_follows_edits() {
        let mut r = Rng::from_seed(9);
        let mut c = Column::from_fn(ColumnPos::new(-2, 5), |x, y, z| if y < 70 + ((x * 7 + z * 3) & 15) || (y == 200 && x & 3 == 0) { Cell(1) } else { Cell::AIR });
        let o = c.pos.origin();
        let check = |c: &Column| {
            let mut fresh = c.clone(); fresh.recompute_height();
            assert_eq!(c.height, fresh.height);
            for i in 0..1024 {
                let (x, z) = ((i & 31) as i32, (i >> 5) as i32);
                let top = (0..256).rev().find(|&y| !c.get(o.offset(x, y, z)).is_air()).map_or(0, |y| y + 1);
                assert_eq!(c.height[i] as i32, top);
            }
        };
        check(&c);
        assert_eq!(c.height[0], 201);
        for _ in 0..4000 {
            let (x, z) = (r.range(0, 5), r.range(0, 5));
            let y = if r.chance(0.5) { c.height[(x | z << 5) as usize] as i32 - r.range(0, 1) } else { r.range(-3, 258) };
            let new = if r.chance(0.5) { Cell::AIR } else { Cell(2) };
            let p = o.offset(x, y, z);
            let before = c.get(p);
            assert_eq!(c.set(p, new), if p.in_height() { before } else { Cell::AIR });
        }
        check(&c);
        // Dig a column all the way out.
        for y in (0..256).rev() { c.set(o.offset(9, y, 9), Cell::AIR); }
        assert_eq!(c.height[9 | 9 << 5], 0);
        check(&c);
        assert_eq!(c.get(o.offset(0, -1, 0)), Cell::AIR);
        assert_eq!((c.light_raw(o.offset(0, 300, 0)), c.light_raw(o.offset(0, -1, 0))), (0xF0, 0));
        assert!(c.compact() > 0);
    }
}
