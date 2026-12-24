//! Small timing statistics: fixed rings, percentiles, median and MAD. No allocation after construction.
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};

/// Fixed-size ring of samples owned by one thread.
pub struct Ring { buf: Vec<f32>, head: usize, len: usize, scratch: Vec<f32> }
impl Ring {
    pub fn new(cap: usize) -> Ring { Ring { buf: vec![0.0; cap.max(1)], head: 0, len: 0, scratch: Vec::with_capacity(cap.max(1)) } }
    pub fn push(&mut self, v: f32) { let n = self.buf.len(); self.buf[self.head] = v; self.head = (self.head + 1) % n; self.len = (self.len + 1).min(n); }
    pub fn len(&self) -> usize { self.len }
    pub fn is_empty(&self) -> bool { self.len == 0 }
    pub fn clear(&mut self) { self.head = 0; self.len = 0; }
    pub fn last(&self) -> f32 { if self.len == 0 { 0.0 } else { self.buf[(self.head + self.buf.len() - 1) % self.buf.len()] } }
    /// q in 0..=1. 0 when empty.
    pub fn percentile(&mut self, q: f32) -> f32 {
        if self.len == 0 { return 0.0; }
        self.scratch.clear();
        self.scratch.extend_from_slice(&self.buf[..self.len]);
        percentile_in_place(&mut self.scratch, q)
    }
    pub fn mean(&self) -> f32 { if self.len == 0 { 0.0 } else { self.buf[..self.len].iter().sum::<f32>() / self.len as f32 } }
    pub fn max(&self) -> f32 { self.buf[..self.len].iter().copied().fold(0.0, f32::max) }
    pub fn samples(&self) -> &[f32] { &self.buf[..self.len] }
}

pub fn percentile_in_place(v: &mut [f32], q: f32) -> f32 {
    if v.is_empty() { return 0.0; }
    let k = ((v.len() - 1) as f32 * q.clamp(0.0, 1.0)).round() as usize;
    let (_, x, _) = v.select_nth_unstable_by(k, |a, b| a.total_cmp(b));
    *x
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Summary { pub median: f32, pub mad: f32, pub p95: f32, pub p99: f32, pub max: f32, pub mean: f32, pub n: usize }
pub fn summarize(samples: &[f32]) -> Summary {
    if samples.is_empty() { return Summary::default(); }
    let mut v = samples.to_vec();
    let median = percentile_in_place(&mut v, 0.5);
    let p95 = percentile_in_place(&mut v, 0.95);
    let p99 = percentile_in_place(&mut v, 0.99);
    let max = v.iter().copied().fold(f32::MIN, f32::max);
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    let mut dev: Vec<f32> = v.iter().map(|x| (x - median).abs()).collect();
    let mad = percentile_in_place(&mut dev, 0.5);
    Summary { median, mad, p95, p99, max, mean, n: samples.len() }
}

/// Ring written by one thread and read (approximately) by another, for the overlay and benchmarks.
pub struct SharedRing { buf: Vec<AtomicU32>, head: AtomicUsize }
impl SharedRing {
    pub fn new(cap: usize) -> SharedRing { SharedRing { buf: (0..cap.max(1)).map(|_| AtomicU32::new(u32::MAX)).collect(), head: AtomicUsize::new(0) } }
    pub fn push(&self, v: f32) { let h = self.head.fetch_add(1, Relaxed); self.buf[h % self.buf.len()].store(v.to_bits(), Relaxed); }
    /// Total samples ever pushed.
    pub fn count(&self) -> usize { self.head.load(Relaxed) }
    /// Copies the newest samples into `out` (cleared first).
    pub fn read(&self, out: &mut Vec<f32>) {
        out.clear();
        for a in &self.buf { let b = a.load(Relaxed); if b != u32::MAX { out.push(f32::from_bits(b)); } }
    }
    /// Samples pushed after `since` (a previous `count`), oldest first, at most the ring size.
    pub fn read_since(&self, since: usize, out: &mut Vec<f32>) {
        out.clear();
        let head = self.count(); let n = self.buf.len();
        let from = since.max(head.saturating_sub(n));
        for i in from..head { let b = self.buf[i % n].load(Relaxed); if b != u32::MAX { out.push(f32::from_bits(b)); } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn percentiles() {
        let mut r = Ring::new(100);
        for i in 1..=100 { r.push(i as f32); }
        assert_eq!(r.percentile(0.5), 51.0);
        assert_eq!(r.percentile(0.99), 99.0);
        assert_eq!(r.max(), 100.0);
        let s = summarize(&[1.0, 2.0, 3.0, 4.0, 100.0]);
        assert_eq!(s.median, 3.0); assert_eq!(s.mad, 1.0); assert_eq!(s.max, 100.0);
    }
    #[test]
    fn shared_ring_reads_since() {
        let r = SharedRing::new(8);
        for i in 0..20 { r.push(i as f32); }
        let mut out = Vec::new();
        r.read_since(17, &mut out);
        assert_eq!(out, [17.0, 18.0, 19.0]);
        r.read_since(0, &mut out);
        assert_eq!(out.len(), 8);
    }
}
