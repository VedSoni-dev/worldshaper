//! World fingerprint and the distance between two worlds (divergence.md section 8).
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ws_types::*;

pub const SIG_LAWS: usize = 256;
pub const SIG_PROPS: usize = 96;
pub const SIG_ECO: usize = 128;
pub const SIG_BELIEFS: usize = 64;
pub const SIG_TERRAIN: usize = 385;
/// Mixed into a family key for the "props that went down" half of a built-in family's change.
pub const NEG_SALT: u64 = 0x6E65_675F_7072_6F70;

/// Compact fingerprint used to compare two worlds. Missing keys mean "unchanged from the First Valley".
/// `props`: creations carry their full properties; built-in families carry only what laws changed, split into the part that rose
/// (family key) and the part that fell (family key ^ NEG_SALT), so the plain L1 distance is exact.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
pub struct Signature { pub laws: Vec<(u64, u16)>, pub props: Vec<(u64, Props)>, pub eco: Vec<(u64, u16)>, pub beliefs: Vec<(u64, u8)>, pub dials: Vec<(Dial, u32)>, pub terrain: Vec<(u64, i32)> }

impl Signature {
    /// Clamp an untrusted signature to its size limits.
    pub fn sanitize(&mut self) {
        self.laws.truncate(SIG_LAWS); self.props.truncate(SIG_PROPS); self.eco.truncate(SIG_ECO); self.beliefs.truncate(SIG_BELIEFS); self.dials.truncate(Dial::ALL.len()); self.terrain.truncate(SIG_TERRAIN);
        for (_, p) in &mut self.props { p.sanitize(); }
        for (_, v) in &mut self.eco { *v = (*v).min(1000); }
        for (_, v) in &mut self.beliefs { *v = (*v).min(100); }
        for (d, v) in &mut self.dials { *v = validate::clamp_dial(*d, *v); }
    }
}

pub fn family_key(t: Thing) -> u64 { rng::hash2(t.kind as u64 + 1, t.key.stable_hash()) }
pub fn is_tint(d: Dial) -> bool { matches!(d, Dial::SkyTint | Dial::GrassTint | Dial::WaterTint) }

fn l1<K: Ord + Copy, V: Copy>(a: &[(K, V)], b: &[(K, V)], zero: V, diff: impl Fn(V, V) -> u64) -> u64 {
    let (ma, mb): (BTreeMap<K, V>, BTreeMap<K, V>) = (a.iter().copied().collect(), b.iter().copied().collect());
    let mut sum = 0u64;
    for (k, va) in &ma { sum = sum.saturating_add(diff(*va, mb.get(k).copied().unwrap_or(zero))); }
    for (k, vb) in &mb { if !ma.contains_key(k) { sum = sum.saturating_add(diff(zero, *vb)); } }
    sum
}
/// weight * x / (x + k) in centi-points, rounded up so that the triangle inequality survives integer maths.
fn sat(x: u64, k: u64, weight: u64) -> u64 { let x = x.min(1 << 40); (weight * 100 * x).div_ceil(x + k) }

/// The six components in centi-points: laws, props, ecology, beliefs, dials, terrain. Their sum is the distance.
pub fn components(a: &Signature, b: &Signature) -> [u32; 6] {
    let laws = l1(&a.laws, &b.laws, 0u16, |x, y| x.abs_diff(y) as u64);
    let props = l1(&a.props, &b.props, Props::EMPTY, |x, y| x.distance(&y) as u64);
    let eco = l1(&a.eco, &b.eco, 0u16, |x, y| x.abs_diff(y) as u64);
    let beliefs = l1(&a.beliefs, &b.beliefs, 0u8, |x, y| x.abs_diff(y) as u64);
    let dial = |s: &Signature| -> Vec<(Dial, u32)> { s.dials.iter().map(|&(d, v)| (d, if is_tint(d) { v } else { v.min(1000) })).collect() };
    let mut dials = 0u64;
    let (da, db): (BTreeMap<Dial, u32>, BTreeMap<Dial, u32>) = (dial(a).into_iter().collect(), dial(b).into_iter().collect());
    for &d in Dial::ALL {
        let base = if is_tint(d) { 0 } else { 100 };
        let (x, y) = (da.get(&d).copied().unwrap_or(base), db.get(&d).copied().unwrap_or(base));
        dials += if is_tint(d) { if x == y { 0 } else { 100 } } else { x.abs_diff(y) as u64 };
    }
    let terrain = l1(&a.terrain, &b.terrain, 0i32, |x, y| (x as i64 - y as i64).unsigned_abs());
    // Terrain is a count of blocks: K was 200 000, so an hour of building or digging read as nothing at all. 1500 blocks is half the scale.
    // K is scaled by each component's divisor so the raw sums stay exact.
    [sat(laws, 12 * 100, 35) as u32, sat(props, 25 * 100, 20) as u32, sat(eco, 60 * 10, 15) as u32, sat(beliefs, 2 * 100, 10) as u32, sat(dials, 8 * 25, 10) as u32, sat(terrain, 1500, 10) as u32]
}
/// 0..=10_000. A true metric: zero on identical worlds, symmetric, and never shorter by detour.
pub fn distance_centi(a: &Signature, b: &Signature) -> u32 { components(a, b).iter().sum::<u32>().min(10_000) }
/// 0..=100. "Unrecognizable" is 60 or more from the First Valley.
pub fn distance(a: &Signature, b: &Signature) -> f32 { distance_centi(a, b) as f32 / 100.0 }

/// Target distance in centi-points for a world this many divergence-minutes old.
pub fn target_centi(dc_min: u64) -> u32 {
    const KNOTS: [(u64, u64); 8] = [(0, 0), (10, 300), (30, 1000), (60, 2000), (120, 3600), (180, 4700), (300, 6200), (600, 8000)];
    for w in KNOTS.windows(2) {
        let ((m0, d0), (m1, d1)) = (w[0], w[1]);
        if dc_min <= m1 { return (d0 + (d1 - d0) * (dc_min - m0) / (m1 - m0)) as u32; }
    }
    8000
}

#[cfg(test)]
mod tests {
    use super::*;
    fn random(r: &mut Rng) -> Signature {
        let mut s = Signature::default();
        for _ in 0..r.below(12) { s.laws.push((r.below(20) as u64, r.below(800) as u16)); }
        for _ in 0..r.below(6) { let mut p = Props::EMPTY; for _ in 0..r.below(8) { if let Some(k) = Prop::from_index(r.below(63) as u8) { p.set(k, r.below(101) as u8); } } s.props.push((r.below(10) as u64, p)); }
        for _ in 0..r.below(8) { s.eco.push((r.below(12) as u64, r.below(1001) as u16)); }
        for _ in 0..r.below(5) { s.beliefs.push((r.below(6) as u64, r.below(101) as u8)); }
        for _ in 0..r.below(5) { let d = Dial::ALL[r.below(Dial::ALL.len() as u32) as usize]; s.dials.push((d, if is_tint(d) { r.below(3) } else { 25 + r.below(300) })); }
        for _ in 0..r.below(10) { s.terrain.push((r.below(16) as u64, r.range(-200_000, 200_000))); }
        s
    }
    #[test]
    fn distance_is_a_metric_on_200_random_signatures() {
        let mut r = Rng::from_seed(7);
        let sigs: Vec<Signature> = (0..200).map(|_| random(&mut r)).collect();
        for i in 0..200 {
            let (a, b, c) = (&sigs[i], &sigs[(i * 7 + 3) % 200], &sigs[(i * 13 + 5) % 200]);
            assert_eq!(distance_centi(a, a), 0);
            assert_eq!(distance_centi(a, b), distance_centi(b, a));
            assert!(distance_centi(a, c) <= distance_centi(a, b) + distance_centi(b, c), "triangle broken at {i}");
            assert!(distance_centi(a, b) <= 10_000);
        }
    }
    #[test]
    fn worked_example_matches_the_design() {
        // 8 Minor + 8 Major + 3 Epochal at strength 75 against an untouched world.
        let mut s = Signature::default();
        for i in 0..8 { s.laws.push((i, 75)); s.laws.push((100 + i, 3 * 75)); }
        for i in 0..3 { s.laws.push((200 + i, 8 * 75)); }
        let c = components(&s, &Signature::default());
        assert!((2700..=2760).contains(&c[0]), "laws component {}", c[0]);
        assert_eq!(target_centi(300), 6200); assert_eq!(target_centi(20), 650); assert_eq!(target_centi(9999), 8000);
    }
}
