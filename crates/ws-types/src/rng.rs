//! Counter-based deterministic RNG. Never seed from the clock inside the simulation.

#[inline] pub const fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
#[inline] pub const fn hash2(a: u64, b: u64) -> u64 { mix(a ^ mix(b)) }
#[inline] pub const fn hash_pos(seed: u64, x: i32, y: i32, z: i32) -> u64 {
    mix(seed ^ mix((x as u32 as u64) | ((z as u32 as u64) << 32)) ^ (y as u32 as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93))
}
/// Stable string hash (FNV-1a), independent of platform and Rust version.
pub const fn hash_str(s: &str) -> u64 {
    let b = s.as_bytes(); let mut h = 0xcbf2_9ce4_8422_2325u64; let mut i = 0;
    while i < b.len() { h = (h ^ b[i] as u64).wrapping_mul(0x100_0000_01b3); i += 1; }
    mix(h)
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Rng(u64);

impl Rng {
    pub const fn from_seed(seed: u64) -> Self { Self(mix(seed)) }
    /// The standard way to get randomness in the sim. `salt` distinguishes call sites.
    pub const fn new(seed: u64, tick: u64, entity: u64, salt: u64) -> Self { Self(hash2(hash2(seed, tick), hash2(entity, salt))) }
    #[inline] pub fn next_u64(&mut self) -> u64 { let v = mix(self.0); self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15); v }
    #[inline] pub fn next_u32(&mut self) -> u32 { (self.next_u64() >> 32) as u32 }
    /// 0..n (0 when n == 0)
    #[inline] pub fn below(&mut self, n: u32) -> u32 { ((self.next_u32() as u64 * n as u64) >> 32) as u32 }
    /// lo..=hi
    #[inline] pub fn range(&mut self, lo: i32, hi: i32) -> i32 { if hi <= lo { lo } else { lo + self.below((hi - lo + 1) as u32) as i32 } }
    #[inline] pub fn f32(&mut self) -> f32 { (self.next_u32() >> 8) as f32 / (1u32 << 24) as f32 }
    #[inline] pub fn frange(&mut self, lo: f32, hi: f32) -> f32 { lo + (hi - lo) * self.f32() }
    #[inline] pub fn chance(&mut self, p: f32) -> bool { self.f32() < p }
    #[inline] pub fn permille(&mut self, p: u16) -> bool { self.below(1000) < p as u32 }
    pub fn pick<'a, T>(&mut self, s: &'a [T]) -> Option<&'a T> { if s.is_empty() { None } else { Some(&s[self.below(s.len() as u32) as usize]) } }
    pub fn shuffle<T>(&mut self, s: &mut [T]) { for i in (1..s.len()).rev() { s.swap(i, self.below(i as u32 + 1) as usize); } }
    /// Index chosen in proportion to its weight.
    pub fn weighted(&mut self, w: &[u32]) -> Option<usize> {
        let t: u32 = w.iter().sum(); if t == 0 { return None; }
        let mut r = self.below(t);
        for (i, &x) in w.iter().enumerate() { if r < x { return Some(i); } r -= x; }
        None
    }
}
