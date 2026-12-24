//! Moving lights: glowing creatures, spells, fire, explosions, impact flashes. Up to 32 at a time light terrain, water and
//! foliage through a 32 x 32 grid of 4 m cells around the camera; each cell holds a bit per light that can reach it, so a
//! fragment reads one word and loops over the one or two lights that matter. Characters ask on the CPU (`LightSink::at`).
use glam::Vec3;
use std::cell::RefCell;

pub const MAX_LIGHTS: usize = 32;
pub const GRID: usize = 32;
/// Metres per grid cell; the grid covers `GRID * CELL` metres square, centred on the camera.
pub const CELL: f32 = 4.0;
/// Lights further than this from the camera are not considered.
const REACH: f32 = 72.0;
const MAX_QUEUED: usize = 256;

/// One light as asked for. `color` is linear radiance next to the source (about 1.0 = a torch); `radius` is where it reaches zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DynLight { pub pos: Vec3, pub color: [f32; 3], pub radius: f32, pub ttl: f32, pub age: f32 }

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct LightGpu { pos: [f32; 4], color: [f32; 4] }
/// Mirror of `LightGrid` in scene.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct LightGridGpu { origin: [f32; 4], lights: [LightGpu; MAX_LIGHTS], cells: [u32; GRID * GRID] }

/// Where passes put lights, and where they read what is lit. Handed out as `FrameCtx::lights`.
pub struct LightSink {
    queued: RefCell<Vec<DynLight>>,
    /// Lights with a life, kept between frames.
    living: Vec<DynLight>,
    /// The lights on the GPU this frame, world space, colour already faded.
    current: Vec<DynLight>,
    scratch: Vec<(f32, DynLight)>,
    gpu: Box<LightGridGpu>,
}

impl Default for LightSink { fn default() -> Self { Self::new() } }

impl LightSink {
    pub fn new() -> Self {
        LightSink { queued: RefCell::new(Vec::with_capacity(MAX_QUEUED)), living: Vec::with_capacity(MAX_QUEUED), current: Vec::with_capacity(MAX_LIGHTS), scratch: Vec::with_capacity(MAX_QUEUED * 2), gpu: Box::new(bytemuck::Zeroable::zeroed()) }
    }
    /// Add a light at world position `pos`. `ttl` seconds: it fades out over that time. `ttl <= 0`: this frame only, so call
    /// again every frame for something that stays (a held spell, a fire). Lights beyond the 32 strongest near the camera are dropped.
    pub fn add(&self, pos: Vec3, color: [f32; 3], radius: f32, ttl: f32) {
        if radius.is_nan() || radius <= 0.05 || !pos.is_finite() { return; }
        let mut q = self.queued.borrow_mut();
        if q.len() < MAX_QUEUED { q.push(DynLight { pos, color: color.map(|c| if c.is_finite() { c.clamp(0.0, 64.0) } else { 0.0 }), radius: radius.min(48.0), ttl, age: 0.0 }); }
    }
    /// Light arriving at a world position from the moving lights (not sun, sky or block light), for a surface facing every
    /// way at once. Multiply by albedo. Reads the lights chosen last frame: fine for anything that moves.
    pub fn at(&self, pos: Vec3) -> Vec3 {
        let mut sum = Vec3::ZERO;
        for l in &self.current {
            let d2 = l.pos.distance_squared(pos);
            if d2 < l.radius * l.radius { let a = 1.0 - d2.sqrt() / l.radius; sum += Vec3::from(l.color) * (a * a * 0.65); }
        }
        sum
    }
    /// How many lights are on this frame.
    pub fn count(&self) -> usize { self.current.len() }
    pub fn clear(&mut self) { self.queued.borrow_mut().clear(); self.living.clear(); self.current.clear(); }

    /// Age what lives, take in what was asked for, keep the strongest near the camera and lay them into the grid.
    /// Returns the bytes for the GPU buffer.
    pub(crate) fn build(&mut self, cam: Vec3, dt: f32) -> &[u8] {
        for l in &mut self.living { l.age += dt.max(0.0); }
        self.living.retain(|l| l.age < l.ttl);
        self.scratch.clear();
        let score = |l: DynLight, fade: f32, out: &mut Vec<(f32, DynLight)>| {
            let d = l.pos.distance(cam);
            if d > REACH + l.radius || fade <= 0.0 { return; }
            let power = (l.color[0] + l.color[1] + l.color[2]) * fade;
            let mut k = l;
            k.color = l.color.map(|c| c * fade);
            out.push((power * l.radius * l.radius / (16.0 + d * d), k));
        };
        for l in self.queued.borrow_mut().drain(..) {
            if l.ttl > 0.0 { if self.living.len() < MAX_QUEUED { self.living.push(l); } } else { score(l, 1.0, &mut self.scratch); }
        }
        for l in &self.living { let k = 1.0 - l.age / l.ttl; score(*l, k * k, &mut self.scratch); }
        // strongest first; ties broken by position so the choice does not depend on call order
        self.scratch.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.pos.x.total_cmp(&b.1.pos.x)).then(a.1.pos.z.total_cmp(&b.1.pos.z)).then(a.1.pos.y.total_cmp(&b.1.pos.y)));
        self.scratch.truncate(MAX_LIGHTS);
        self.current.clear();
        self.current.extend(self.scratch.iter().map(|s| s.1));

        // the grid is anchored to the world in whole cells, so lights do not swim between cells as the camera moves
        let half = GRID as f32 * CELL * 0.5;
        let origin = [(cam.x / CELL).floor() * CELL - half - cam.x, (cam.z / CELL).floor() * CELL - half - cam.z];
        let g = &mut *self.gpu;
        g.origin = [origin[0], origin[1], CELL, self.current.len() as f32];
        g.cells.fill(0);
        for (i, l) in self.current.iter().enumerate() {
            let rel = l.pos - cam;
            g.lights[i] = LightGpu { pos: [rel.x, rel.y, rel.z, l.radius], color: [l.color[0], l.color[1], l.color[2], 0.0] };
            let cell = |v: f32| (((v) / CELL).floor() as i32).clamp(0, GRID as i32 - 1) as usize;
            let (x0, x1) = (rel.x - l.radius - origin[0], rel.x + l.radius - origin[0]);
            let (z0, z1) = (rel.z - l.radius - origin[1], rel.z + l.radius - origin[1]);
            if x1 < 0.0 || z1 < 0.0 || x0 >= GRID as f32 * CELL || z0 >= GRID as f32 * CELL { continue; }
            for cz in cell(z0)..=cell(z1) { for cx in cell(x0)..=cell(x1) {
                // skip corner cells the circle does not reach
                let nx = (rel.x - origin[0]).clamp(cx as f32 * CELL, (cx + 1) as f32 * CELL);
                let nz = (rel.z - origin[1]).clamp(cz as f32 * CELL, (cz + 1) as f32 * CELL);
                let (dx, dz) = (nx - (rel.x - origin[0]), nz - (rel.z - origin[1]));
                if dx * dx + dz * dz <= l.radius * l.radius { g.cells[cx + cz * GRID] |= 1 << i; }
            } }
        }
        bytemuck::bytes_of(&*self.gpu)
    }
    pub(crate) const GPU_BYTES: u64 = std::mem::size_of::<LightGridGpu>() as u64;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells_of(s: &LightSink) -> Vec<u32> { s.gpu.cells.to_vec() }

    #[test]
    fn grid_marks_exactly_the_cells_a_light_reaches() {
        let mut s = LightSink::new();
        let cam = Vec3::new(1000.3, 80.0, -503.7);
        s.add(cam + Vec3::new(10.0, 1.0, -6.0), [1.0, 0.5, 0.2], 7.0, 0.0);
        s.build(cam, 0.016);
        assert_eq!(s.count(), 1);
        let (origin, cells) = (s.gpu.origin, cells_of(&s));
        let light = Vec3::new(10.0, 1.0, -6.0);
        let mut marked = 0;
        for cz in 0..GRID { for cx in 0..GRID {
            // brute force: does any point of the cell lie within the radius (in the ground plane)?
            let mut any = false;
            for k in 0..=8 { for j in 0..=8 {
                let (x, z) = (origin[0] + (cx as f32 + j as f32 / 8.0) * CELL, origin[1] + (cz as f32 + k as f32 / 8.0) * CELL);
                if (x - light.x).powi(2) + (z - light.z).powi(2) <= 49.0 { any = true; }
            } }
            let bit = cells[cx + cz * GRID] & 1 != 0;
            if any { assert!(bit, "cell {cx},{cz} is reached but not marked"); }
            if bit { marked += 1; }
        } }
        assert!((9..=25).contains(&marked), "a 7 m light covers about 4 x 4 cells of 4 m, got {marked}");
    }

    #[test]
    fn strongest_thirty_two_survive_and_lives_fade() {
        let mut s = LightSink::new();
        let cam = Vec3::ZERO;
        for i in 0..100 { s.add(Vec3::new(i as f32 * 0.5, 0.0, 0.0), [1.0; 3], 4.0, 0.0); }
        s.add(Vec3::new(500.0, 0.0, 0.0), [50.0; 3], 20.0, 0.0);
        s.build(cam, 0.016);
        assert_eq!(s.count(), MAX_LIGHTS);
        assert!(s.current.iter().all(|l| l.pos.x < 20.0), "the near ones win, the far one is out of reach");
        s.build(cam, 0.016);
        assert_eq!(s.count(), 0, "frame-only lights are gone next frame");
        s.add(Vec3::new(2.0, 0.0, 0.0), [2.0; 3], 6.0, 1.0);
        s.build(cam, 0.0);
        let full = s.at(Vec3::new(2.0, 0.0, 0.0)).x;
        s.build(cam, 0.5);
        let half = s.at(Vec3::new(2.0, 0.0, 0.0)).x;
        assert!(full > 1.0 && half < full * 0.3 && half > 0.0, "{full} then {half}");
        s.build(cam, 0.6);
        assert_eq!(s.count(), 0);
        assert_eq!(s.at(Vec3::new(2.0, 0.0, 0.0)), Vec3::ZERO);
    }

    #[test]
    fn bad_input_is_ignored() {
        let mut s = LightSink::new();
        s.add(Vec3::new(f32::NAN, 0.0, 0.0), [1.0; 3], 4.0, 0.0);
        s.add(Vec3::ZERO, [f32::INFINITY, 1.0, 1.0], 0.0, 0.0);
        s.add(Vec3::ZERO, [f32::NAN, -3.0, 1.0e9], 3.0, 0.0);
        s.build(Vec3::ZERO, 0.016);
        assert_eq!(s.count(), 1);
        assert_eq!(s.current[0].color, [0.0, 0.0, 64.0]);
    }
}
