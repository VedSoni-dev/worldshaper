//! Pooled particles for every fx key in docs/SPEC.md. Simulated on the render thread (render-only, never in the sim),
//! fixed capacity, no allocation after start. Notes: docs/build/render-entities.md.
use crate::entities::{buffer, depth_state, hash, scene_layout, PartView};
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use ws_types::Sym;

pub const MAX_PARTICLES: usize = 16_384;

// shapes (particle.wgsl)
pub const GLOW: u8 = 0; pub const DISC: u8 = 1; pub const CHIP: u8 = 2; pub const STREAK: u8 = 3; pub const LEAF: u8 = 4; pub const DROP: u8 = 5; pub const HEART: u8 = 6; pub const GLINT: u8 = 7; pub const RING: u8 = 8;
pub const RUNE: u8 = 9; pub const FLAME: u8 = 10; pub const PUFF: u8 = 11; pub const ANGER: u8 = 12; pub const FLAKE: u8 = 13; pub const BOLT: u8 = 14; pub const STAR: u8 = 15;
// flags
/// Adds light instead of covering.
pub const ADD: u8 = 1;
/// Stretched along its motion.
pub const STRETCH: u8 = 2;
/// Lies flat on the ground (rings).
pub const FLAT: u8 = 4;
/// Upright pillar facing the camera; `stretch` / 8 is its height in sizes.
pub const PILLAR: u8 = 8;
/// Stops where it lands instead of bouncing.
pub const STICK: u8 = 16;
/// Leaves and petals: sways sideways as it falls.
pub const FLUTTER: u8 = 32;
/// Pops in with an overshoot, then holds (hearts, stars, marks).
pub const POP: u8 = 64;

#[repr(C)] #[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct ParticleInst { pub pos: [f32; 3], pub size: f32, pub vel: [f32; 3], pub rot: f32, pub color: [u8; 4], pub params: [u8; 4] }

/// One live particle. World space.
#[derive(Clone, Copy, Debug)]
pub struct Pt {
    pub pos: Vec3, pub vel: Vec3, pub age: f32, pub life: f32, pub size: f32, pub size_end: f32, pub rot: f32, pub spin: f32, pub col: u32, pub col_end: u32, pub alpha: f32,
    pub shape: u8, pub flags: u8, pub stretch: u8, pub seed: u8, /** m/s^2, + = falls */ pub gravity: f32, pub drag: f32, /** world y it cannot fall below */ pub floor: f32,
    /// Pulled towards this point with this strength (forming motes); 0 = free.
    pub aim: Vec3, pub pull: f32,
}
impl Default for Pt { fn default() -> Self { Pt { pos: Vec3::ZERO, vel: Vec3::ZERO, age: 0.0, life: 1.0, size: 0.1, size_end: 0.1, rot: 0.0, spin: 0.0, col: 0xFFFFFF, col_end: 0xFFFFFF, alpha: 1.0, shape: DISC, flags: 0, stretch: 0, seed: 0, gravity: 0.0, drag: 0.0, floor: f32::MIN, aim: Vec3::ZERO, pull: 0.0 } } }

/// One recipe line of an fx: `n` particles of a shape.
struct Burst { shape: u8, flags: u8, n: u8, speed: (f32, f32), /** 0 = sphere, 1 = straight up, -1 = flat disc */ up: f32, life: (f32, f32), size: (f32, f32), grow: f32, gravity: f32, drag: f32, /** 0 = event colour */ col: u32, col_end: u32, alpha: f32, spread: f32, spin: f32, stretch: u8 }
const B: Burst = Burst { shape: DISC, flags: 0, n: 8, speed: (0.5, 1.5), up: 0.3, life: (0.5, 1.0), size: (0.05, 0.1), grow: 1.0, gravity: 0.0, drag: 1.0, col: 0, col_end: 0, alpha: 1.0, spread: 0.2, spin: 0.0, stretch: 0 };

/// Every fx key of the spec. Unknown keys fall back by prefix ("dust_stone" -> "dust"), then to "dust".
pub const FX_KEYS: [&str; 26] = ["dust", "leaves", "splash", "steam", "spark", "flame", "smoke", "petals", "glow_motes", "heal", "poison", "frost", "shock", "crumble", "hearts", "anger", "tears", "stars", "confetti", "fizzle", "ripple", "blood_none", "chips", "ink", "ember", "splinter"];
fn recipe(key: &str) -> &'static [Burst] {
    match key {
        "dust" => &[Burst { shape: PUFF, n: 7, speed: (0.3, 1.1), up: 0.25, life: (0.5, 1.0), size: (0.1, 0.2), grow: 2.4, drag: 2.5, alpha: 0.5, ..B }, Burst { shape: CHIP, n: 4, speed: (1.0, 2.4), up: 0.6, life: (0.4, 0.8), size: (0.025, 0.05), gravity: 9.0, spin: 8.0, ..B }],
        "crumble" => &[Burst { shape: CHIP, n: 14, speed: (1.2, 3.2), up: 0.55, life: (0.6, 1.2), size: (0.04, 0.09), gravity: 12.0, spin: 10.0, drag: 0.4, spread: 0.4, ..B }, Burst { shape: PUFF, n: 6, speed: (0.3, 0.9), up: 0.2, life: (0.6, 1.1), size: (0.16, 0.3), grow: 2.2, drag: 2.5, alpha: 0.45, spread: 0.35, ..B }],
        "leaves" => &[Burst { shape: LEAF, flags: FLUTTER | STICK, n: 9, speed: (0.4, 1.4), up: 0.2, life: (1.6, 3.0), size: (0.06, 0.1), gravity: 1.6, drag: 1.8, spin: 3.0, spread: 0.5, ..B }],
        "petals" => &[Burst { shape: LEAF, flags: FLUTTER | STICK, n: 12, speed: (0.3, 1.2), up: 0.5, life: (2.0, 3.6), size: (0.035, 0.06), gravity: 0.9, drag: 1.6, spin: 4.0, spread: 0.5, col_end: 0xFFF4F0, ..B }],
        "splash" => &[Burst { shape: DROP, flags: STRETCH, n: 14, speed: (1.6, 3.6), up: 0.8, life: (0.4, 0.8), size: (0.03, 0.06), gravity: 11.0, drag: 0.2, col: 0xCFE6F2, alpha: 0.85, stretch: 6, ..B }, Burst { shape: RING, flags: FLAT, n: 2, speed: (0.0, 0.0), life: (0.5, 0.8), size: (0.15, 0.25), grow: 4.0, col: 0xE8F4FA, alpha: 0.7, spread: 0.05, ..B }],
        "tears" => &[Burst { shape: DROP, n: 4, speed: (0.3, 0.8), up: 0.2, life: (0.6, 1.0), size: (0.03, 0.045), gravity: 6.0, col: 0x9CCBEA, alpha: 0.9, spread: 0.12, ..B }],
        "steam" => &[Burst { shape: PUFF, n: 8, speed: (0.3, 0.8), up: 0.9, life: (1.0, 1.8), size: (0.12, 0.2), grow: 2.6, gravity: -0.8, drag: 1.2, col: 0xF2F4F4, alpha: 0.4, ..B }],
        "smoke" => &[Burst { shape: PUFF, n: 9, speed: (0.3, 0.9), up: 0.85, life: (1.4, 2.6), size: (0.14, 0.24), grow: 3.0, gravity: -0.9, drag: 0.9, col: 0x4A4744, col_end: 0x8A8782, alpha: 0.55, ..B }],
        "spark" => &[Burst { shape: STREAK, flags: ADD | STRETCH, n: 14, speed: (2.0, 5.5), up: 0.4, life: (0.25, 0.6), size: (0.03, 0.05), gravity: 9.0, drag: 0.8, col: 0xFFD27A, col_end: 0xFF6A2A, stretch: 10, ..B }, Burst { shape: GLOW, flags: ADD, n: 1, speed: (0.0, 0.0), life: (0.12, 0.16), size: (0.5, 0.6), col: 0xFFC46A, alpha: 0.6, spread: 0.0, ..B }],
        "shock" => &[Burst { shape: BOLT, flags: ADD, n: 6, speed: (0.5, 2.0), up: 0.0, life: (0.12, 0.3), size: (0.12, 0.22), col: 0xCFE8FF, spin: 0.0, spread: 0.3, ..B }, Burst { shape: STREAK, flags: ADD | STRETCH, n: 10, speed: (3.0, 7.0), up: 0.2, life: (0.15, 0.35), size: (0.025, 0.04), col: 0xA8D4FF, stretch: 12, ..B }, Burst { shape: GLOW, flags: ADD, n: 1, speed: (0.0, 0.0), life: (0.1, 0.14), size: (0.9, 1.1), col: 0xBFE0FF, alpha: 0.7, spread: 0.0, ..B }],
        "flame" => &[Burst { shape: FLAME, flags: ADD, n: 10, speed: (0.3, 0.9), up: 0.95, life: (0.4, 0.8), size: (0.12, 0.2), grow: 0.3, gravity: -2.5, drag: 1.0, col: 0xFFB24A, col_end: 0xE0441E, ..B }, Burst { shape: STREAK, flags: ADD | STRETCH, n: 4, speed: (0.8, 2.0), up: 0.9, life: (0.5, 1.0), size: (0.018, 0.03), gravity: -1.5, col: 0xFFD88A, stretch: 6, ..B }],
        "glow_motes" => &[Burst { shape: GLOW, flags: ADD, n: 10, speed: (0.08, 0.35), up: 0.3, life: (1.6, 3.2), size: (0.04, 0.08), gravity: -0.15, drag: 0.6, spread: 0.6, alpha: 0.9, ..B }],
        "heal" => &[Burst { shape: GLINT, flags: ADD, n: 8, speed: (0.3, 0.8), up: 0.95, life: (0.8, 1.4), size: (0.06, 0.1), gravity: -0.8, drag: 0.8, col: 0xA8F0B4, spread: 0.4, ..B }, Burst { shape: RING, flags: FLAT | ADD, n: 1, speed: (0.0, 0.0), life: (0.6, 0.7), size: (0.3, 0.3), grow: 3.0, col: 0x8FE0A0, alpha: 0.7, spread: 0.0, ..B }],
        "poison" => &[Burst { shape: DISC, n: 8, speed: (0.15, 0.5), up: 0.9, life: (0.8, 1.5), size: (0.03, 0.07), grow: 1.5, gravity: -0.6, drag: 1.0, col: 0x86B552, col_end: 0x5A7A3A, alpha: 0.8, spread: 0.3, ..B }, Burst { shape: PUFF, n: 3, speed: (0.1, 0.3), up: 0.6, life: (1.0, 1.5), size: (0.15, 0.22), grow: 2.0, drag: 1.5, col: 0x7A9A4A, alpha: 0.3, ..B }],
        "frost" => &[Burst { shape: FLAKE, n: 10, speed: (0.3, 1.2), up: 0.2, life: (1.0, 2.0), size: (0.04, 0.08), gravity: 0.7, drag: 1.4, spin: 2.0, col: 0xE6F4FF, spread: 0.4, ..B }, Burst { shape: PUFF, n: 3, speed: (0.1, 0.4), up: 0.1, life: (0.8, 1.3), size: (0.16, 0.25), grow: 2.0, drag: 1.5, col: 0xDCEEFA, alpha: 0.3, ..B }],
        "hearts" => &[Burst { shape: HEART, flags: POP, n: 3, speed: (0.25, 0.5), up: 0.97, life: (1.1, 1.6), size: (0.09, 0.13), gravity: -0.25, drag: 0.6, col: 0xF0707E, spread: 0.3, ..B }],
        "anger" => &[Burst { shape: ANGER, flags: POP, n: 1, speed: (0.1, 0.2), up: 1.0, life: (0.8, 1.0), size: (0.14, 0.16), col: 0xE5654F, spread: 0.2, ..B }, Burst { shape: PUFF, n: 3, speed: (0.6, 1.2), up: 0.9, life: (0.4, 0.7), size: (0.06, 0.1), grow: 2.0, drag: 2.0, col: 0xF2E8E4, alpha: 0.6, spread: 0.15, ..B }],
        "stars" => &[Burst { shape: STAR, flags: POP, n: 5, speed: (0.5, 1.2), up: 0.6, life: (0.7, 1.2), size: (0.06, 0.1), gravity: 1.5, drag: 1.2, spin: 3.0, col: 0xF4D26A, spread: 0.3, ..B }, Burst { shape: GLINT, flags: ADD, n: 4, speed: (0.2, 0.8), up: 0.5, life: (0.4, 0.8), size: (0.05, 0.09), col: 0xFFF0B8, spread: 0.4, ..B }],
        "confetti" => &[Burst { shape: CHIP, flags: FLUTTER | STICK, n: 24, speed: (1.5, 4.0), up: 0.85, life: (1.6, 2.8), size: (0.03, 0.05), gravity: 3.5, drag: 1.6, spin: 12.0, col: 1, spread: 0.3, ..B }],
        "fizzle" => &[Burst { shape: PUFF, n: 8, speed: (0.3, 0.9), up: 0.1, life: (0.6, 1.1), size: (0.1, 0.18), grow: 2.0, gravity: 0.6, drag: 2.2, col: 0x8C8A86, alpha: 0.5, spread: 0.4, ..B }, Burst { shape: STREAK, flags: STRETCH, n: 6, speed: (0.6, 1.4), up: -0.6, life: (0.4, 0.7), size: (0.02, 0.03), gravity: 4.0, col: 0xA8A6A0, alpha: 0.7, stretch: 5, ..B }],
        "ripple" => &[Burst { shape: RING, flags: FLAT | ADD, n: 3, speed: (0.0, 0.0), life: (1.0, 1.8), size: (0.2, 0.5), grow: 14.0, alpha: 0.8, spread: 0.0, ..B }, Burst { shape: RUNE, flags: ADD, n: 6, speed: (0.3, 0.8), up: 0.95, life: (1.0, 1.8), size: (0.07, 0.1), gravity: -0.4, drag: 0.5, spread: 1.2, ..B }],
        // what a blow throws (vfx_events.rs): hard chips of whatever was struck, flecks of ink, embers, splinters of wood
        "chips" => &[Burst { shape: CHIP, n: 12, speed: (2.2, 6.0), up: 0.45, life: (0.35, 0.8), size: (0.03, 0.075), gravity: 15.0, spin: 16.0, drag: 0.5, spread: 0.15, ..B }, Burst { shape: PUFF, n: 3, speed: (0.4, 1.0), up: 0.3, life: (0.3, 0.6), size: (0.1, 0.18), grow: 2.2, drag: 3.0, alpha: 0.45, spread: 0.15, ..B }],
        "ink" => &[Burst { shape: DROP, flags: STRETCH | STICK, n: 9, speed: (2.0, 6.5), up: 0.35, life: (0.5, 1.1), size: (0.022, 0.05), gravity: 13.0, drag: 0.3, col: 0x1C1A26, alpha: 0.95, spread: 0.1, stretch: 7, ..B }, Burst { shape: CHIP, flags: FLUTTER | STICK, n: 5, speed: (0.8, 2.6), up: 0.6, life: (0.9, 1.7), size: (0.025, 0.055), gravity: 3.0, drag: 2.0, spin: 12.0, col: 0x1C1A26, col_end: 0x3A3550, alpha: 0.9, spread: 0.2, ..B }],
        "ember" => &[Burst { shape: STREAK, flags: ADD | STRETCH, n: 12, speed: (1.5, 4.5), up: 0.6, life: (0.4, 0.9), size: (0.022, 0.04), gravity: 3.0, drag: 1.4, col: 0xFFC46A, col_end: 0xD9472B, stretch: 8, ..B }, Burst { shape: FLAME, flags: ADD, n: 5, speed: (0.3, 1.0), up: 0.9, life: (0.3, 0.6), size: (0.1, 0.18), grow: 0.3, gravity: -2.5, drag: 1.0, col: 0xFFB24A, col_end: 0xE0441E, ..B }, Burst { shape: PUFF, n: 3, speed: (0.3, 0.8), up: 0.8, life: (0.7, 1.2), size: (0.1, 0.16), grow: 2.4, gravity: -0.8, drag: 1.2, col: 0x3A3632, alpha: 0.4, ..B }],
        "splinter" => &[Burst { shape: STREAK, flags: STRETCH, n: 10, speed: (2.0, 5.5), up: 0.5, life: (0.4, 0.9), size: (0.02, 0.035), gravity: 12.0, drag: 0.5, stretch: 9, spread: 0.2, ..B }, Burst { shape: CHIP, n: 5, speed: (1.0, 3.0), up: 0.6, life: (0.5, 0.9), size: (0.03, 0.06), gravity: 12.0, spin: 14.0, spread: 0.2, ..B }],
        "blood_none" => &[Burst { shape: STAR, flags: POP, n: 2, speed: (0.6, 1.2), up: 0.7, life: (0.3, 0.45), size: (0.07, 0.1), drag: 2.0, col: 0xFFF6E0, spin: 4.0, spread: 0.15, ..B }, Burst { shape: PUFF, n: 3, speed: (0.5, 1.0), up: 0.4, life: (0.3, 0.5), size: (0.06, 0.1), grow: 2.0, drag: 3.0, col: 0xF4F0EA, alpha: 0.5, spread: 0.15, ..B }],
        _ => { if let Some(i) = key.rfind('_') { recipe(&key[..i]) } else { recipe("dust") } }
    }
}
const CONFETTI: [u32; 6] = [0xE5654F, 0xF0B45C, 0x7FBF8A, 0x7FB2D9, 0xB79AD6, 0xF4F1EA];

pub struct Particles { pts: Vec<Pt>, pub inst: Vec<ParticleInst>, rng: u32, /** 0..1, from the quality governor */ pub amount: f32, /** live cap, lowered on cheap quality steps */ pub cap: usize }
impl Default for Particles { fn default() -> Self { Self::new() } }
impl Particles {
    pub fn new() -> Self { Particles { pts: Vec::with_capacity(MAX_PARTICLES), inst: Vec::with_capacity(MAX_PARTICLES), rng: 0x9E37_79B9, amount: 1.0, cap: MAX_PARTICLES } }
    pub fn len(&self) -> usize { self.pts.len() }
    pub fn is_empty(&self) -> bool { self.pts.is_empty() }
    pub fn clear(&mut self) { self.pts.clear(); self.inst.clear(); }
    #[inline] pub fn rnd(&mut self) -> f32 { self.rng = self.rng.wrapping_add(0x9E37_79B9); (hash(self.rng) >> 8) as f32 / 16_777_216.0 }
    #[inline] pub fn range(&mut self, r: (f32, f32)) -> f32 { r.0 + (r.1 - r.0) * self.rnd() }
    /// Uniform direction on the sphere.
    pub fn dir(&mut self) -> Vec3 { let z = self.rnd() * 2.0 - 1.0; let a = self.rnd() * std::f32::consts::TAU; let r = (1.0 - z * z).max(0.0).sqrt(); Vec3::new(r * a.cos(), z, r * a.sin()) }
    /// Adds one particle; when full the oldest slot is reused.
    pub fn spawn(&mut self, p: Pt) { let cap = self.cap.min(MAX_PARTICLES); if cap == 0 { return; }
        if self.pts.len() >= cap { let i = (hash(self.rng) as usize) % self.pts.len(); self.pts[i] = p; } else { self.pts.push(p); } }

    /// An effect from `RenderEvent::Fx`. `color` 0 = the recipe's own colours; `n` scales the count (0 = default, 8 = normal).
    pub fn fx(&mut self, at: Vec3, key: Sym, color: u32, n: u8) { self.fx_str(at, key.as_str(), color, n) }
    pub fn fx_str(&mut self, at: Vec3, key: &str, color: u32, n: u8) {
        let k = if n == 0 { 1.0 } else { (n as f32 / 8.0).clamp(0.25, 4.0) } * self.amount;
        for b in recipe(key) {
            let count = ((b.n as f32 * k).round() as usize).max((self.amount > 0.0) as usize);
            for i in 0..count {
                let d = self.dir();
                let dir = if b.up >= 0.0 { (d * (1.0 - b.up) + Vec3::Y * b.up).normalize_or(Vec3::Y) } else { (Vec3::new(d.x, d.y * (1.0 + b.up), d.z)).normalize_or(Vec3::X) };
                let off = self.dir() * b.spread * self.rnd();
                let col = if b.col == 1 { CONFETTI[(i + (self.rng as usize >> 3)) % 6] } else if b.col != 0 { b.col } else if color & 0xFFFFFF != 0 { if b.shape == PUFF { crate::entities::lighten(color, 0.35) } else { color } } else { 0xC9BFA8 };
                let size = self.range(b.size); let life = self.range(b.life); let speed = self.range(b.speed);
                let seed = (self.rnd() * 255.0) as u8; let rot = if b.spin != 0.0 || matches!(b.shape, CHIP | LEAF | FLAKE | BOLT) { self.rnd() * std::f32::consts::TAU } else { 0.0 }; let spin = b.spin * (self.rnd() - 0.5) * 2.0;
                let ring = b.shape == RING && b.flags & FLAT != 0;
                self.spawn(Pt { pos: at + off + if ring { Vec3::Y * (0.03 + 0.01 * i as f32) } else { Vec3::ZERO }, vel: dir * speed, age: if ring { -(i as f32) * 0.18 } else { 0.0 }, life, size, size_end: size * b.grow, rot, spin, col, col_end: if b.col_end != 0 && col == b.col { b.col_end } else { col }, alpha: b.alpha,
                    shape: b.shape, flags: b.flags, stretch: b.stretch, seed, gravity: b.gravity, drag: b.drag, floor: at.y - 1.2, aim: Vec3::ZERO, pull: 0.0 });
            }
        }
    }
    /// Advance every particle. `wind` in m/s pushes the light ones.
    pub fn update(&mut self, dt: f32, wind: [f32; 2]) {
        let dt = dt.min(0.05); let w = Vec3::new(wind[0], 0.0, wind[1]);
        let mut i = 0;
        while i < self.pts.len() {
            let p = &mut self.pts[i];
            p.age += dt;
            if p.age >= p.life { self.pts.swap_remove(i); continue; }
            if p.age < 0.0 { i += 1; continue; }
            p.vel.y -= p.gravity * dt;
            if p.pull > 0.0 { let to = p.aim - p.pos; let d = to.length().max(0.05); let side = Vec3::new(-to.z, 0.0, to.x) / d; p.vel += (to / d * p.pull + side * p.pull * 0.9) * dt; if d < 0.12 { p.age = p.age.max(p.life - 0.1); } }
            if p.drag > 0.0 { let k = (-p.drag * dt).exp(); let light = (p.drag * 0.25).min(1.0); p.vel = (p.vel - w * light) * k + w * light; }
            if p.flags & FLUTTER != 0 { let a = p.age * 5.0 + p.seed as f32; p.pos += Vec3::new(a.sin(), 0.0, (a * 0.8).cos()) * (0.5 * dt); }
            p.pos += p.vel * dt; p.rot += p.spin * dt;
            if p.pos.y < p.floor { p.pos.y = p.floor; if p.flags & STICK != 0 { p.vel = Vec3::ZERO; p.spin = 0.0; p.gravity = 0.0; } else { p.vel.y = -p.vel.y * 0.35; p.vel.x *= 0.6; p.vel.z *= 0.6; p.spin *= 0.5; } }
            i += 1;
        }
    }
    /// Fill `inst` relative to the camera. Covering particles first, lights last.
    pub fn build(&mut self, cam: Vec3) {
        self.inst.clear();
        for pass in 0..2u8 { for p in &self.pts {
            if (p.flags & ADD != 0) as u8 != pass || p.age < 0.0 { continue; }
            let t = p.age / p.life;
            let fade = if p.flags & POP != 0 { (t * 8.0).min(1.0) * ((1.0 - t) * 4.0).min(1.0) } else { (t * 12.0).min(1.0) * (1.0 - t * t) };
            let mut size = p.size + (p.size_end - p.size) * (1.0 - (1.0 - t) * (1.0 - t));
            if p.flags & POP != 0 { let k = (t * 6.0).min(1.0); size *= 1.0 - (1.0 - k).powi(3) + (k * std::f32::consts::PI).sin() * 0.25; }
            let c = crate::entities::mix(p.col, p.col_end, t);
            // rings keep a constant width in metres as they grow: `stretch` is that width in cm (0 = 5 cm)
            let stretch = if p.shape == RING { ((if p.stretch == 0 { 0.05 } else { p.stretch as f32 * 0.01 }) / size.max(0.01) * 1020.0).clamp(1.0, 255.0) as u8 } else { p.stretch };
            self.inst.push(ParticleInst { pos: (p.pos - cam).into(), size, vel: p.vel.into(), rot: p.rot, color: [(c >> 16) as u8, (c >> 8) as u8, c as u8, (fade * p.alpha * 255.0).clamp(0.0, 255.0) as u8], params: [p.shape, p.flags & 15, stretch, p.seed] });
        } }
    }
}

/// Pipeline and instance buffer.
pub struct ParticleGpu { pipeline: wgpu::RenderPipeline, buf: wgpu::Buffer, pub len: u32 }
impl ParticleGpu {
    /// `depth` None = no depth attachment (UI previews).
    pub fn new(device: &wgpu::Device, color: wgpu::TextureFormat, depth: Option<wgpu::TextureFormat>, samples: u32, reverse_z: bool) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("particle"), source: wgpu::ShaderSource::Wgsl(include_str!("particle.wgsl").into()) });
        let layout = scene_layout(device);
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("particle"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        const ATTR: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32, 2 => Float32x3, 3 => Float32, 4 => Unorm8x4, 5 => Uint8x4];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor { label: Some("particle"), layout: Some(&pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 40, step_mode: wgpu::VertexStepMode::Instance, attributes: &ATTR })] },
            primitive: wgpu::PrimitiveState::default(), depth_stencil: depth.map(|d| depth_state(d, false, reverse_z)), multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: color, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })] }), multiview_mask: None, cache: None });
        ParticleGpu { pipeline, buf: buffer(device, "particles", (MAX_PARTICLES * 40) as u64, wgpu::BufferUsages::VERTEX), len: 0 }
    }
    pub fn upload(&mut self, queue: &wgpu::Queue, inst: &[ParticleInst]) { let n = inst.len().min(MAX_PARTICLES); self.len = n as u32; if n > 0 { queue.write_buffer(&self.buf, 0, bytemuck::cast_slice(&inst[..n])); } }
    /// Translucent stage: depth test on, write off.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, view: &PartView) {
        if self.len == 0 { return; }
        pass.set_pipeline(&self.pipeline); pass.set_bind_group(0, &view.bind, &[]); pass.set_vertex_buffer(0, self.buf.slice(..)); pass.draw(0..6, 0..self.len);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn instance_is_40_bytes() { assert_eq!(std::mem::size_of::<ParticleInst>(), 40); }
    #[test] fn every_spec_fx_key_has_its_own_recipe() {
        let dust = recipe("dust").as_ptr();
        for k in FX_KEYS { let r = recipe(k); assert!(!r.is_empty()); if k != "dust" { assert_ne!(r.as_ptr(), dust, "{k} falls back to dust"); }
            let mut p = Particles::new(); p.fx_str(Vec3::new(1.0, 2.0, 3.0), k, 0, 8); assert!(p.len() >= 3 || k == "tears" || k == "hearts" || k == "anger", "{k}: {}", p.len());
            for _ in 0..300 { p.update(0.016, [0.4, 0.1]); p.build(Vec3::ZERO); for i in &p.inst { assert!(i.pos.iter().all(|v| v.is_finite()) && i.size.is_finite() && i.size >= 0.0); } }
            assert_eq!(p.len(), 0, "{k} never dies"); }
        assert_eq!(recipe("dust_stone").as_ptr(), dust); assert_eq!(recipe("nonsense").as_ptr(), dust); assert_eq!(recipe("spark_blue").as_ptr(), recipe("spark").as_ptr());
    }
    #[test] fn pool_never_grows_past_its_cap() {
        let mut p = Particles::new(); let cap = p.pts.capacity();
        for i in 0..4000 { p.fx_str(Vec3::splat(i as f32 * 0.01), "confetti", 0, 32); }
        assert_eq!(p.len(), MAX_PARTICLES); assert_eq!(p.pts.capacity(), cap); p.build(Vec3::ZERO); assert_eq!(p.inst.len(), MAX_PARTICLES);
        p.amount = 0.0; p.clear(); p.fx_str(Vec3::ZERO, "dust", 0, 8); assert_eq!(p.len(), 0);
    }
}
