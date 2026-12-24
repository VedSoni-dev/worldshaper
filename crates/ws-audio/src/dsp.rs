//! Small DSP building blocks. Nothing here allocates after construction.
use std::f32::consts::PI;

/// Control-rate block: envelopes are per sample, pitch, filters and panning move once per block.
pub const BLOCK: usize = 64;

/// xorshift32. Deterministic, so offline renders with the same seed are identical.
#[derive(Clone, Copy, Debug)]
pub struct Xs(u32);
impl Xs {
    pub fn new(seed: u32) -> Xs {
        let s = hash(seed, 0x51ED, 0x27D4);
        Xs(if s == 0 { 0x1234_5678 } else { s })
    }
    #[inline] pub fn next(&mut self) -> u32 { let mut x = self.0; x ^= x << 13; x ^= x >> 17; x ^= x << 5; self.0 = x; x }
    /// 0..1
    #[inline] pub fn f(&mut self) -> f32 { (self.next() >> 8) as f32 * (1.0 / 16_777_216.0) }
    /// -1..1
    #[inline] pub fn bi(&mut self) -> f32 { self.f() * 2.0 - 1.0 }
    #[inline] pub fn white(&mut self) -> f32 { self.next() as i32 as f32 * (1.0 / 2_147_483_648.0) }
    #[inline] pub fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.f() }
    #[inline] pub fn below(&mut self, n: u32) -> u32 { ((self.next() as u64 * n as u64) >> 32) as u32 }
    #[inline] pub fn chance(&mut self, p: f32) -> bool { self.f() < p }
    /// 1 ± a
    #[inline] pub fn jit(&mut self, a: f32) -> f32 { 1.0 + a * self.bi() }
}

#[inline] pub fn hash(seed: u32, k: u32, salt: u32) -> u32 {
    let mut x = seed ^ k.wrapping_mul(0x9E37_79B1) ^ salt.wrapping_mul(0x85EB_CA77);
    x ^= x >> 16; x = x.wrapping_mul(0x7FEB_352D); x ^= x >> 15; x = x.wrapping_mul(0x846C_A68B); x ^= x >> 16; x
}
/// -1..1 from a counter, so layers of one voice can share a random value.
#[inline] pub fn hbi(seed: u32, k: u32, salt: u32) -> f32 { (hash(seed, k, salt) >> 8) as f32 * (2.0 / 16_777_216.0) - 1.0 }
#[inline] pub fn h01(seed: u32, k: u32, salt: u32) -> f32 { (hash(seed, k, salt) >> 8) as f32 * (1.0 / 16_777_216.0) }

/// Sine of a phase given in cycles. Parabolic approximation, harmonics below -60 dB.
#[inline] pub fn fsin(x: f32) -> f32 {
    let x = x - x.round();
    let y = x * (8.0 - 16.0 * x.abs());
    y * (0.775 + 0.225 * y.abs())
}
#[inline] pub fn midi_hz(m: f32) -> f32 { 440.0 * ((m - 69.0) / 12.0).exp2() }
#[inline] pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
#[inline] pub fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
/// Per-sample coefficient of a one-pole smoother with time constant `secs`.
#[inline] pub fn tc(secs: f32, sr: f32) -> f32 { 1.0 - (-1.0 / (secs.max(1e-5) * sr)).exp() }
/// One-pole low-pass coefficient for a cutoff in Hz (cheap rational form, good enough for tone shaping).
#[inline] pub fn lp_coef(fc: f32, sr: f32) -> f32 { let w = 2.0 * PI * fc / sr; w / (1.0 + w) }

/// Band-limited saw step correction.
#[inline] fn blep(ph: f32, w: f32) -> f32 {
    if ph < w { let t = ph / w; t + t - t * t - 1.0 }
    else if ph > 1.0 - w { let t = (ph - 1.0) / w; t * t + t + t + 1.0 }
    else { 0.0 }
}
/// Saw in -1..1 for a phase in 0..1.
#[inline] pub fn saw(ph: f32, w: f32) -> f32 { 2.0 * ph - 1.0 - blep(ph, w) }
#[inline] pub fn pulse(ph: f32, w: f32) -> f32 { let p2 = if ph >= 0.5 { ph - 0.5 } else { ph + 0.5 }; saw(ph, w) - saw(p2, w) }

/// State variable filter (trapezoidal). `bp` is normalised to unity gain at the centre.
#[derive(Clone, Copy, Default, Debug)]
pub struct Svf { ic1: f32, ic2: f32, a1: f32, a2: f32, a3: f32, k: f32 }
impl Svf {
    pub fn new(fc: f32, q: f32, sr: f32) -> Svf { let mut s = Svf::default(); s.set(fc, q, sr); s }
    #[inline] pub fn set(&mut self, fc: f32, q: f32, sr: f32) {
        let g = (PI * (fc / sr).clamp(0.0003, 0.46)).tan();
        self.k = 1.0 / q.max(0.3);
        self.a1 = 1.0 / (1.0 + g * (g + self.k)); self.a2 = g * self.a1; self.a3 = g * self.a2;
    }
    /// (low, band, high)
    #[inline] pub fn tick(&mut self, v0: f32) -> (f32, f32, f32) {
        let v3 = v0 - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1; self.ic2 = 2.0 * v2 - self.ic2;
        (v2, v1 * self.k, v0 - self.k * v1 - v2)
    }
    #[inline] pub fn lp(&mut self, x: f32) -> f32 { self.tick(x).0 }
    #[inline] pub fn bp(&mut self, x: f32) -> f32 { self.tick(x).1 }
    #[inline] pub fn hp(&mut self, x: f32) -> f32 { self.tick(x).2 }
}

const FDN: usize = 8;
const FDN_LEN: [usize; FDN] = [1423, 1721, 1973, 2269, 2609, 2917, 3331, 3697];
const AP_LEN: [usize; 4] = [241, 83, 211, 67];

/// Eight-line feedback delay network with input diffusion. Used for the world (cave) and the music.
pub struct Reverb {
    lines: [Vec<f32>; FDN], idx: [usize; FDN], lp: [f32; FDN], g: [f32; FDN], damp: f32,
    ap: [Vec<f32>; 4], ap_i: [usize; 4], sr: f32, t60: f32, norm: f32, quiet: u32, cleared: bool,
}
impl Reverb {
    pub fn new(sr: f32, t60: f32) -> Reverb {
        let k = sr / 48_000.0;
        let mut r = Reverb {
            lines: std::array::from_fn(|i| vec![0.0; ((FDN_LEN[i] as f32 * k) as usize).max(8) | 1]), idx: [0; FDN], lp: [0.0; FDN], g: [0.0; FDN], damp: 0.5,
            ap: std::array::from_fn(|i| vec![0.0; ((AP_LEN[i] as f32 * k) as usize).max(4)]), ap_i: [0; 4], sr, t60: 0.0, norm: 1.0, quiet: 0, cleared: true,
        };
        r.set(t60, 6000.0);
        r
    }
    /// Decay time in seconds and the frequency above which the tail darkens.
    pub fn set(&mut self, t60: f32, damp_hz: f32) {
        self.damp = lp_coef(damp_hz, self.sr);
        if (t60 - self.t60).abs() < 0.01 { return; }
        self.t60 = t60;
        self.norm = (1.0 / t60.max(0.3)).sqrt().min(1.3);
        for i in 0..FDN { self.g[i] = 10f32.powf(-3.0 * self.lines[i].len() as f32 / (self.sr * t60.max(0.05))); }
    }
    pub fn buffers(&mut self) -> impl Iterator<Item = &mut Vec<f32>> { self.quiet = 0; self.cleared = false; self.lp = [0.0; FDN]; self.lines.iter_mut().chain(self.ap.iter_mut()) }
    /// Adds the wet signal to `ol`/`or`. Costs nothing while the input and the tail are silent.
    pub fn process(&mut self, il: &[f32], ir: &[f32], ol: &mut [f32], or: &mut [f32], wet: f32) {
        let n = il.len();
        let mut peak = 0f32;
        for i in 0..n { peak = peak.max(il[i].abs()).max(ir[i].abs()); }
        if peak < 1e-7 {
            self.quiet = self.quiet.saturating_add(n as u32);
            if self.quiet as f32 > self.sr * (self.t60 * 1.6 + 0.3) {
                if !self.cleared { for l in &mut self.lines { l.fill(0.0); } for a in &mut self.ap { a.fill(0.0); } self.lp = [0.0; FDN]; self.cleared = true; }
                return;
            }
        } else { self.quiet = 0; self.cleared = false; }
        let s = 0.353_553_4; // 1/sqrt(8)
        let wet = wet * self.norm;
        for i in 0..n {
            let mut xl = il[i]; let mut xr = ir[i];
            for j in 0..4 {
                let x = if j < 2 { &mut xl } else { &mut xr };
                let b = &mut self.ap[j]; let k = self.ap_i[j];
                let d = b[k]; let y = d - 0.6 * *x; b[k] = *x + 0.6 * y; *x = y;
                self.ap_i[j] = if k + 1 >= b.len() { 0 } else { k + 1 };
            }
            let mut o = [0f32; FDN];
            for j in 0..FDN {
                let v = self.lines[j][self.idx[j]];
                self.lp[j] += self.damp * (v - self.lp[j]);
                o[j] = self.lp[j] * self.g[j];
            }
            ol[i] += wet * (o[0] + o[2] - o[4] - o[6]);
            or[i] += wet * (o[1] - o[3] + o[5] - o[7]);
            // Hadamard mix
            let mut h = 1;
            while h < FDN {
                let mut j = 0;
                while j < FDN { for k in j..j + h { let a = o[k]; let b = o[k + h]; o[k] = a + b; o[k + h] = a - b; } j += h * 2; }
                h *= 2;
            }
            for j in 0..FDN {
                let x = if j & 1 == 0 { xl } else { xr };
                let k = self.idx[j];
                self.lines[j][k] = o[j] * s + x + 1e-18;
                self.idx[j] = if k + 1 >= self.lines[j].len() { 0 } else { k + 1 };
            }
        }
    }
}

const LOOK: usize = 64;
/// Look-ahead limiter with a soft ceiling. Output never exceeds 0.98.
pub struct Limiter { buf: [[f32; 2]; LOOK], i: usize, env: f32, gain: f32, rel: f32, att: f32, rec: f32, pub reduction: f32 }
impl Limiter {
    pub const THRESH: f32 = 0.84;
    pub fn new(sr: f32) -> Limiter { Limiter { buf: [[0.0; 2]; LOOK], i: 0, env: 0.0, gain: 1.0, rel: (-1.0 / (0.12 * sr)).exp(), att: 1.0 - (-1.0 / 12.0f32).exp(), rec: tc(0.08, sr), reduction: 1.0 } }
    #[inline] pub fn tick(&mut self, l: f32, r: f32) -> (f32, f32) {
        let pk = l.abs().max(r.abs());
        self.env = pk.max(self.env * self.rel);
        let target = if self.env > Self::THRESH { Self::THRESH / self.env } else { 1.0 };
        self.gain += (target - self.gain) * if target < self.gain { self.att } else { self.rec };
        let [dl, dr] = self.buf[self.i];
        self.buf[self.i] = [l, r];
        self.i = (self.i + 1) % LOOK;
        self.reduction = self.reduction.min(self.gain);
        (soft(dl * self.gain), soft(dr * self.gain))
    }
}
#[inline] fn soft(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.9 { x } else { (0.9 + 0.08 * ((a - 0.9) / 0.08).tanh()).copysign(x) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn fast_sine_is_close() {
        for i in 0..1000 { let x = i as f32 / 1000.0 * 3.0 - 1.5; assert!((fsin(x) - (x * std::f32::consts::TAU).sin()).abs() < 0.0012, "{x}"); }
    }
    #[test] fn limiter_holds_the_ceiling() {
        let mut l = Limiter::new(48_000.0);
        let mut r = Xs::new(3);
        for i in 0..96_000 { let x = if i % 9000 < 3000 { r.white() * 6.0 } else { r.white() * 0.1 }; let (a, b) = l.tick(x, -x); assert!(a.abs() <= 0.98 && b.abs() <= 0.98); }
    }
    #[test] fn reverb_decays_and_sleeps() {
        let mut rv = Reverb::new(48_000.0, 1.0);
        let (mut ol, mut or) = ([0f32; 32], [0f32; 32]);
        let mut imp = [0f32; 32]; imp[0] = 1.0;
        rv.process(&imp, &imp, &mut ol, &mut or, 1.0);
        let z = [0f32; 32]; let mut early = 0f32; let mut late = 0f32;
        for b in 0..6000 { ol.fill(0.0); or.fill(0.0); rv.process(&z, &z, &mut ol, &mut or, 1.0); let e: f32 = ol.iter().map(|x| x * x).sum(); if b < 300 { early += e } else if (2700..3000).contains(&b) { late += e } assert!(e.is_finite()); }
        assert!(early > 0.0 && late < early * 1e-4, "{early} {late}");
        assert!(rv.cleared);
    }
}
