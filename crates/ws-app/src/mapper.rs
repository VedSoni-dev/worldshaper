//! The map in the book: what the land looks like from above, but only where the player has been. One column a frame is
//! read from the sections the mesh director already holds, kept as small tiles, and painted into one picture when the map
//! is open. Colours are the land's own, pulled towards the brown of the hide; hills are shaded from the north-west.
//! Kept per world in `<home>/cache/maps`, so a map survives the session; losing the file only means walking again.
use crate::meshing::MeshDirector;
use glam::Vec3;
use rustc_hash::FxHashMap;
use std::path::PathBuf;
use ws_render::Renderer;
use ws_types::*;

/// Metres per pixel, pixels per side of a tile, of the picture.
const STEP: i32 = 2; const N: usize = 16; pub const SIZE: usize = 640;
/// How far around the player counts as seen, in columns.
const SEE: i32 = 3;
const MAX_TILES: usize = 6000;
pub const IMAGE: u64 = 0x4D41_5031;
const HIDE: [f32; 3] = [198.0, 168.0, 122.0];

type Tile = [[u8; 4]; N * N];
#[derive(Default)]
pub struct Mapper { tiles: FxHashMap<ColumnPos, Box<Tile>>, ring: usize, dirty: bool, unsaved: bool, painted_at: f64, centre: [i32; 2], world: String, picture: Vec<u8> }

impl Mapper {
    fn file(world: &str) -> Option<PathBuf> { (!world.is_empty() && world.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')).then(|| ws_save::home().join("cache").join("maps").join(format!("{world}.map"))) }
    pub fn open(&mut self, world: &str) {
        self.tiles.clear(); self.world = world.to_string(); self.dirty = true; self.unsaved = false;
        let Some(b) = Self::file(world).and_then(|p| std::fs::read(p).ok()) else { return };
        for rec in b.chunks_exact(8 + N * N * 4).take(MAX_TILES) {
            let i = |o: usize| i32::from_le_bytes([rec[o], rec[o + 1], rec[o + 2], rec[o + 3]]);
            let mut t = Box::new([[0u8; 4]; N * N]);
            for (px, s) in t.iter_mut().zip(rec[8..].chunks_exact(4)) { px.copy_from_slice(s); }
            self.tiles.insert(ColumnPos::new(i(0), i(4)), t);
        }
    }
    /// The unsaved world behind the menu was given a name.
    pub fn rename(&mut self, world: &str) { self.world = world.to_string(); }
    pub fn close(&mut self) {
        if self.unsaved && let Some(p) = Self::file(&self.world) {
            let mut keys: Vec<ColumnPos> = self.tiles.keys().copied().collect(); keys.sort_by_key(|c| (c.x, c.z));
            let mut b = Vec::with_capacity(keys.len() * (8 + N * N * 4));
            for c in keys { b.extend_from_slice(&c.x.to_le_bytes()); b.extend_from_slice(&c.z.to_le_bytes()); for px in self.tiles[&c].iter() { b.extend_from_slice(px); } }
            if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
            if let Err(e) = std::fs::write(&p, b) { log::warn!("the map could not be kept: {e}"); }
        }
        self.tiles.clear(); self.world.clear(); self.unsaved = false;
    }

    /// Look at one column near the player.
    pub fn see(&mut self, pos: Vec3, meshes: &MeshDirector, reg: &Registry) {
        let side = SEE * 2 + 1; let k = (self.ring as i32) % (side * side); self.ring = self.ring.wrapping_add(1);
        let me = BlockPos::from_vec(pos).column(); let c = ColumnPos::new(me.x + k % side - SEE, me.z + k / side - SEE);
        if !meshes.has_column(c) || (self.tiles.len() >= MAX_TILES && !self.tiles.contains_key(&c)) { return; }
        let mut t: Tile = [[0; 4]; N * N];
        for (i, px) in t.iter_mut().enumerate() {
            let (x, z) = (c.x * 32 + (i % N) as i32 * STEP, c.z * 32 + (i / N) as i32 * STEP);
            // under a roof of rock the sky is not what one remembers: start from well above the player
            let Some((y, cell)) = meshes.top(x, z, reg) else { continue };
            let d = reg.block(cell.block()); let p = reg.bprops(cell.block());
            let rgb = if p.get(Prop::Fluid) > 0 && p.get(Prop::Heat) < 60 { 0x6E93A8 } else if d.look.top != 0 { d.look.top } else { d.look.base };
            *px = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, (y.clamp(1, 255)) as u8];
        }
        if self.tiles.get(&c).is_none_or(|o| **o != t) { self.tiles.insert(c, Box::new(t)); self.dirty = true; self.unsaved = true; }
    }

    /// Paint and upload when the map is open and something changed. Returns what `GameUi::set_map_image` wants.
    pub fn picture(&mut self, pos: Vec3, now: f64, r: &mut Renderer) -> (u64, [f32; 2], f32) {
        let half = SIZE as i32 * STEP / 2; let (px, pz) = (pos.x as i32, pos.z as i32);
        let far = (px - self.centre[0]).abs().max((pz - self.centre[1]).abs()) > half / 2;
        if far || self.picture.is_empty() || (self.dirty && now > self.painted_at + 1.5) {
            if far || self.picture.is_empty() { self.centre = [px.div_euclid(32) * 32, pz.div_euclid(32) * 32]; }
            self.paint(); self.dirty = false; self.painted_at = now;
            r.image(IMAGE, SIZE as u32, SIZE as u32, &self.picture);
        }
        (IMAGE, [self.centre[0] as f32, self.centre[1] as f32], (SIZE as i32 * STEP) as f32)
    }
    fn paint(&mut self) {
        self.picture.clear(); self.picture.resize(SIZE * SIZE * 4, 0);
        let half = SIZE as i32 * STEP / 2; let (ox, oz) = (self.centre[0] - half, self.centre[1] - half);
        for (c, t) in &self.tiles {
            let (bx, bz) = ((c.x * 32 - ox) / STEP, (c.z * 32 - oz) / STEP);
            if bx < 0 || bz < 0 || bx as usize + N > SIZE || bz as usize + N > SIZE { continue; }
            for z in 0..N { for x in 0..N {
                let p = t[z * N + x]; if p[3] == 0 { continue; }
                let nw = if x > 0 && z > 0 { t[(z - 1) * N + x - 1][3] } else { p[3] } as f32;
                let shade = (1.0 + (p[3] as f32 - nw) * 0.055).clamp(0.68, 1.2);
                let o = ((bz as usize + z) * SIZE + bx as usize + x) * 4;
                for k in 0..3 { self.picture[o + k] = ((HIDE[k] * 0.42 + p[k] as f32 * 0.58) * shade).clamp(0.0, 255.0) as u8; }
                self.picture[o + 3] = 255;
            } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_was_seen_is_painted_and_the_rest_stays_blank() {
        let mut m = Mapper::default();
        m.tiles.insert(ColumnPos::new(0, 0), Box::new([[90, 140, 60, 100]; N * N]));
        m.paint();
        let at = |x: i32, z: i32| { let i = (((z + SIZE as i32) / STEP) as usize * SIZE + ((x + SIZE as i32) / STEP) as usize) * 4; m.picture[i + 3] };
        assert_eq!(at(16, 16), 255); assert_eq!(at(-16, 16), 0); assert_eq!(at(40, 16), 0);
        assert!(Mapper::file("../x").is_none() && Mapper::file("").is_none());
    }
}
