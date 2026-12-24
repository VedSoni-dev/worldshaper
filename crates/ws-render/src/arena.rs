//! Offset allocator for one big GPU buffer: sections and LOD tiles each take one range. First fit, coalescing frees.
//! Units are elements (quads), rounded up to `GRAIN` so that remeshes of similar size reuse the same hole.

pub const GRAIN: u32 = 64;

pub struct Arena {
    cap: u32,
    /// Free ranges (offset, len), sorted by offset, never adjacent.
    free: Vec<(u32, u32)>,
    used: u32,
}

impl Arena {
    pub fn new(cap: u32) -> Self { let cap = cap / GRAIN * GRAIN; let mut free = Vec::with_capacity(1024); free.push((0, cap)); Arena { cap, free, used: 0 } }
    pub fn capacity(&self) -> u32 { self.cap }
    pub fn used(&self) -> u32 { self.used }
    #[cfg(test)] pub fn free_total(&self) -> u32 { self.cap - self.used }
    #[cfg(test)] pub fn largest_free(&self) -> u32 { self.free.iter().map(|f| f.1).max().unwrap_or(0) }
    #[inline] pub fn round(n: u32) -> u32 { n.div_ceil(GRAIN) * GRAIN }

    /// Offset of a range holding `n` elements, or None when no hole is large enough.
    pub fn alloc(&mut self, n: u32) -> Option<u32> {
        if n == 0 { return Some(0); }
        let n = Self::round(n);
        let i = self.free.iter().position(|f| f.1 >= n)?;
        let (off, len) = self.free[i];
        if len == n { self.free.remove(i); } else { self.free[i] = (off + n, len - n); }
        self.used += n;
        Some(off)
    }
    /// Give back a range obtained from `alloc(n)` with the same `n`.
    pub fn free(&mut self, off: u32, n: u32) {
        if n == 0 { return; }
        let n = Self::round(n);
        let i = self.free.partition_point(|f| f.0 < off);
        let merge_prev = i > 0 && self.free[i - 1].0 + self.free[i - 1].1 == off;
        let merge_next = i < self.free.len() && off + n == self.free[i].0;
        match (merge_prev, merge_next) {
            (true, true) => { self.free[i - 1].1 += n + self.free[i].1; self.free.remove(i); }
            (true, false) => self.free[i - 1].1 += n,
            (false, true) => self.free[i] = (off, n + self.free[i].1),
            (false, false) => self.free.insert(i, (off, n)),
        }
        self.used -= n;
    }
    /// Extend the arena; the new space is free.
    pub fn grow(&mut self, new_cap: u32) {
        let new_cap = new_cap / GRAIN * GRAIN;
        if new_cap <= self.cap { return; }
        let (old, add) = (self.cap, new_cap - self.cap);
        self.cap = new_cap;
        self.used += add;
        self.free(old, add);
    }
    pub fn clear(&mut self) { self.free.clear(); self.free.push((0, self.cap)); self.used = 0; }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Lcg(u64);
    impl Lcg { fn next(&mut self) -> u32 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.0 >> 33) as u32 } }

    #[test]
    fn random_alloc_free_never_overlaps() {
        let mut a = Arena::new(1 << 20);
        let mut r = Lcg(7);
        let mut live: Vec<(u32, u32)> = Vec::new();
        for step in 0..100_000 {
            if live.len() < 400 && (!r.next().is_multiple_of(3) || live.is_empty()) {
                let n = 1 + r.next() % 6000;
                if let Some(off) = a.alloc(n) {
                    assert_eq!(off % GRAIN, 0);
                    assert!(off + Arena::round(n) <= a.capacity());
                    live.push((off, n));
                }
            } else {
                let i = (r.next() as usize) % live.len();
                let (off, n) = live.swap_remove(i);
                a.free(off, n);
            }
            if step % 5000 == 0 {
                let mut v: Vec<_> = live.iter().map(|&(o, n)| (o, o + Arena::round(n))).collect();
                v.sort();
                for w in v.windows(2) { assert!(w[0].1 <= w[1].0, "ranges overlap"); }
                assert_eq!(a.used(), v.iter().map(|x| x.1 - x.0).sum::<u32>());
                for w in a.free.windows(2) { assert!(w[0].0 + w[0].1 < w[1].0, "free list sorted and coalesced"); }
            }
        }
        for (off, n) in live.drain(..) { a.free(off, n); }
        assert_eq!(a.used(), 0);
        assert_eq!(a.largest_free(), a.capacity(), "everything coalesces back into one hole");
    }

    #[test]
    fn grow_adds_free_space_at_the_end() {
        let mut a = Arena::new(1024);
        let x = a.alloc(1024).unwrap();
        assert!(a.alloc(1).is_none());
        a.grow(4096);
        assert_eq!(a.free_total(), 3072);
        let y = a.alloc(3000).unwrap();
        assert_eq!((x, y), (0, 1024));
        a.free(x, 1024); a.free(y, 3000);
        assert_eq!(a.largest_free(), 4096);
    }
}
