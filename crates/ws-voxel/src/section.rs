//! 32^3 palette-compressed section.
//!
//! Index width is 0 (uniform), 4, 8 or 16 bits. Every palette entry carries a use count, so `count`, `palette`
//! and the collapse back to uniform cost nothing. Widths only grow during edits; `compact` shrinks them again.
use rustc_hash::FxHashMap;
use ws_types::*;

const VOL: usize = SECTION_VOLUME;
const MASK: usize = VOL - 1;
/// Version byte of the saved form.
const FORMAT: u8 = 1;

#[derive(Clone, Debug)]
enum Data {
    Uniform(Cell),
    /// Two cells per byte, even index in the low nibble.
    B4(Box<[u8; VOL / 2]>),
    B8(Box<[u8; VOL]>),
    B16(Box<[u16; VOL]>),
}

/// Shared as `Arc<Section>`; writers use `Arc::make_mut`.
#[derive(Clone, Debug)]
pub struct Section {
    data: Data,
    /// Entries with count 0 are free slots. Empty while uniform.
    palette: Vec<Cell>,
    counts: Vec<u32>,
    /// Palette entries in use.
    live: u32,
    /// 16-bit mode only: cell -> palette index (lookups only, never iterated) and the free slots.
    map: Option<Box<Wide>>,
}
#[derive(Clone, Debug, Default)]
struct Wide { ix: FxHashMap<Cell, u16>, free: Vec<u16> }

impl Default for Section { fn default() -> Self { Section::uniform(Cell::AIR) } }

fn boxed<T: Copy + Default, const N: usize>() -> Box<[T; N]> {
    match vec![T::default(); N].into_boxed_slice().try_into() { Ok(b) => b, Err(_) => unreachable!() }
}
/// Index width for a palette of `n` entries.
#[inline] fn width_for(n: usize) -> u8 { match n { 0 | 1 => 0, 2..=16 => 4, 17..=256 => 8, _ => 16 } }

impl Section {
    /// Largest possible output of `encode`.
    pub const MAX_ENCODED: usize = 4 + 3 * VOL + 2 * VOL;

    pub fn uniform(c: Cell) -> Self { Section { data: Data::Uniform(c), palette: Vec::new(), counts: Vec::new(), live: 1, map: None } }

    /// Build from all 32768 cells in `local_index` order. Missing cells are air, extra cells are ignored.
    /// The result is canonical: minimal width, palette sorted.
    pub fn from_cells(c: &[Cell]) -> Self {
        let n = c.len().min(VOL);
        let c = &c[..n];
        let first = if n == VOL { c[0] } else { Cell::AIR };
        if c.iter().all(|&x| x == first) { return Section::uniform(first); }
        // First-seen palette. Linear search while small, hash map after that.
        let mut pal: Vec<Cell> = Vec::with_capacity(16);
        let mut ix: Option<FxHashMap<Cell, u16>> = None;
        let mut idx: Box<[u16; VOL]> = boxed();
        let (mut last, mut last_i) = (first, 0u16);
        pal.push(first);
        for (i, &cell) in c.iter().enumerate() {
            if cell != last {
                last = cell;
                last_i = match &mut ix {
                    Some(m) => *m.entry(cell).or_insert_with(|| { pal.push(cell); (pal.len() - 1) as u16 }),
                    None => match pal.iter().position(|&p| p == cell) {
                        Some(p) => p as u16,
                        None => {
                            pal.push(cell);
                            if pal.len() > 32 { ix = Some(pal.iter().enumerate().map(|(i, &p)| (p, i as u16)).collect()); }
                            (pal.len() - 1) as u16
                        }
                    },
                };
            }
            idx[i] = last_i;
        }
        // Cells past `n` keep index 0, which is air when the input was short.
        // Sort the palette and remap.
        let mut order: Vec<u16> = (0..pal.len() as u16).collect();
        order.sort_unstable_by_key(|&i| pal[i as usize]);
        let mut remap = vec![0u16; pal.len()];
        for (new, &old) in order.iter().enumerate() { remap[old as usize] = new as u16; }
        let palette: Vec<Cell> = order.iter().map(|&i| pal[i as usize]).collect();
        let mut counts = vec![0u32; palette.len()];
        for v in idx.iter_mut() { *v = remap[*v as usize]; counts[*v as usize] += 1; }
        Section::from_indices(palette, counts, &idx)
    }

    /// `palette` has no free slots and at least two entries; `idx` holds valid indices.
    fn from_indices(mut palette: Vec<Cell>, mut counts: Vec<u32>, idx: &[u16; VOL]) -> Section {
        let live = palette.len() as u32;
        let (data, map) = match width_for(palette.len()) {
            4 => {
                let mut d: Box<[u8; VOL / 2]> = boxed();
                for (o, p) in d.iter_mut().zip(idx.as_chunks::<2>().0) { *o = (p[0] | (p[1] << 4)) as u8; }
                palette.resize(16, Cell::AIR); counts.resize(16, 0);
                (Data::B4(d), None)
            }
            8 => {
                let mut d: Box<[u8; VOL]> = boxed();
                for (o, p) in d.iter_mut().zip(idx.iter()) { *o = *p as u8; }
                palette.resize(256, Cell::AIR); counts.resize(256, 0);
                (Data::B8(d), None)
            }
            _ => {
                let ix = palette.iter().enumerate().map(|(i, &p)| (p, i as u16)).collect();
                (Data::B16(Box::new(*idx)), Some(Box::new(Wide { ix, free: Vec::new() })))
            }
        };
        Section { data, palette, counts, live, map }
    }

    #[inline] fn index(&self, i: usize) -> usize {
        match &self.data {
            Data::Uniform(_) => 0,
            Data::B4(d) => ((d[i >> 1] >> ((i & 1) << 2)) & 15) as usize,
            Data::B8(d) => d[i] as usize,
            Data::B16(d) => d[i] as usize,
        }
    }

    #[inline] pub fn get(&self, i: usize) -> Cell {
        let i = i & MASK;
        match &self.data {
            Data::Uniform(c) => *c,
            Data::B4(d) => self.palette[((d[i >> 1] >> ((i & 1) << 2)) & 15) as usize],
            Data::B8(d) => self.palette[d[i] as usize],
            Data::B16(d) => self.palette[d[i] as usize],
        }
    }

    /// Returns the old cell.
    pub fn set(&mut self, i: usize, c: Cell) -> Cell {
        let i = i & MASK;
        if let Data::Uniform(u) = self.data {
            if u == c { return u; }
            self.palette = vec![Cell::AIR; 16]; self.counts = vec![0; 16];
            self.palette[0] = u; self.counts[0] = VOL as u32; self.live = 1;
            self.data = Data::B4(boxed());
        }
        let oi = self.index(i);
        let old = self.palette[oi];
        if old == c { return old; }
        self.counts[oi] -= 1;
        if self.counts[oi] == 0 {
            self.live -= 1;
            if let Some(w) = &mut self.map { w.ix.remove(&old); w.free.push(oi as u16); }
        }
        let ni = self.slot_for(c);
        if self.counts[ni] == 0 { self.live += 1; }
        self.counts[ni] += 1;
        if self.counts[ni] == VOL as u32 { *self = Section::uniform(c); return old; }
        match &mut self.data {
            Data::B4(d) => { let s = (i & 1) << 2; d[i >> 1] = (d[i >> 1] & !(15 << s)) | ((ni as u8) << s); }
            Data::B8(d) => d[i] = ni as u8,
            Data::B16(d) => d[i] = ni as u16,
            Data::Uniform(_) => {}
        }
        old
    }

    /// Palette index holding `c`, taking a free slot or widening the indices when needed.
    fn slot_for(&mut self, c: Cell) -> usize {
        if let Some(w) = &mut self.map {
            if let Some(&i) = w.ix.get(&c) { return i as usize; }
            let i = match w.free.pop() {
                Some(i) => { self.palette[i as usize] = c; i }
                None => { self.palette.push(c); self.counts.push(0); (self.palette.len() - 1) as u16 }
            };
            w.ix.insert(c, i);
            return i as usize;
        }
        // A stale entry with the same value is as good as a free slot; the first match is the live one if any is.
        if let Some(i) = self.palette.iter().position(|&p| p == c) { return i; }
        if let Some(i) = self.counts.iter().position(|&n| n == 0) { self.palette[i] = c; return i; }
        self.widen();
        self.slot_for(c)
    }

    fn widen(&mut self) {
        match &self.data {
            Data::B4(d) => {
                let mut n: Box<[u8; VOL]> = boxed();
                for (i, o) in n.iter_mut().enumerate() { *o = (d[i >> 1] >> ((i & 1) << 2)) & 15; }
                self.palette.resize(256, Cell::AIR); self.counts.resize(256, 0);
                self.data = Data::B8(n);
            }
            Data::B8(d) => {
                let mut n: Box<[u16; VOL]> = boxed();
                for (o, &v) in n.iter_mut().zip(d.iter()) { *o = v as u16; }
                let mut w = Wide::default();
                for (i, (&p, &cnt)) in self.palette.iter().zip(&self.counts).enumerate() {
                    if cnt > 0 { w.ix.insert(p, i as u16); } else { w.free.push(i as u16); }
                }
                w.free.reverse();
                self.map = Some(Box::new(w));
                self.data = Data::B16(n);
            }
            _ => {}
        }
    }

    /// Index bits per cell: 0, 4, 8 or 16.
    pub fn bits(&self) -> u8 { match self.data { Data::Uniform(_) => 0, Data::B4(_) => 4, Data::B8(_) => 8, Data::B16(_) => 16 } }
    /// Distinct cells present.
    pub fn distinct(&self) -> usize { self.live as usize }

    /// Shrink to the narrowest width that fits and sort the palette. True if the storage changed.
    /// Call it when a section goes quiet (before saving, on unload); edits never shrink by themselves.
    pub fn compact(&mut self) -> bool {
        if matches!(self.data, Data::Uniform(_)) { return false; }
        if width_for(self.live as usize) == self.bits() && self.is_sorted() { return false; }
        let (palette, counts, idx) = self.canonical();
        *self = Section::from_indices(palette, counts, &idx);
        true
    }

    /// Live entries are in ascending order with no gaps before them.
    fn is_sorted(&self) -> bool {
        let n = self.live as usize;
        self.counts.len() >= n && self.counts[..n].iter().all(|&c| c > 0) && self.palette[..n].windows(2).all(|w| w[0] < w[1])
    }

    /// Sorted live palette, its counts, and every cell's index into it.
    fn canonical(&self) -> (Vec<Cell>, Vec<u32>, Box<[u16; VOL]>) {
        let mut order: Vec<u16> = (0..self.palette.len() as u16).filter(|&i| self.counts[i as usize] > 0).collect();
        order.sort_unstable_by_key(|&i| self.palette[i as usize]);
        let mut remap = vec![0u16; self.palette.len()];
        for (new, &old) in order.iter().enumerate() { remap[old as usize] = new as u16; }
        let mut idx: Box<[u16; VOL]> = boxed();
        match &self.data {
            Data::Uniform(_) => {}
            Data::B4(d) => for (i, o) in idx.iter_mut().enumerate() { *o = remap[((d[i >> 1] >> ((i & 1) << 2)) & 15) as usize]; },
            Data::B8(d) => for (o, &v) in idx.iter_mut().zip(d.iter()) { *o = remap[v as usize]; },
            Data::B16(d) => for (o, &v) in idx.iter_mut().zip(d.iter()) { *o = remap[v as usize]; },
        }
        (order.iter().map(|&i| self.palette[i as usize]).collect(), order.iter().map(|&i| self.counts[i as usize]).collect(), idx)
    }

    pub fn is_uniform(&self) -> Option<Cell> { if let Data::Uniform(c) = self.data { Some(c) } else { None } }

    /// Every distinct cell with its count. Order is stable for a given edit history but otherwise unspecified;
    /// sort it if the order can reach sim state.
    pub fn palette(&self) -> impl Iterator<Item = (Cell, u32)> + '_ {
        self.is_uniform().map(|c| (c, VOL as u32)).into_iter()
            .chain(self.palette.iter().zip(&self.counts).filter(|p| *p.1 > 0).map(|(c, n)| (*c, *n)))
    }
    pub fn count(&self, b: BlockId) -> u32 { self.palette().filter(|p| p.0.block() == b).map(|p| p.1).sum() }
    /// True if any cell satisfies `f`. Looks at the palette only.
    pub fn any(&self, mut f: impl FnMut(Cell) -> bool) -> bool { self.palette().any(|p| f(p.0)) }

    /// Write `f(cell)` for all 32768 cells; `f` runs once per palette entry where that is cheaper. `out` shorter than a section is filled as far as it goes.
    pub fn map_into<T: Copy + Default>(&self, out: &mut [T], mut f: impl FnMut(Cell) -> T) {
        match &self.data {
            Data::Uniform(c) => out.fill(f(*c)),
            Data::B4(d) => {
                let mut lut = [T::default(); 16];
                for (l, (&p, &n)) in lut.iter_mut().zip(self.palette.iter().zip(&self.counts)) { if n > 0 { *l = f(p); } }
                for (o, &b) in out.chunks_mut(2).zip(d.iter()) { o[0] = lut[(b & 15) as usize]; if let Some(x) = o.get_mut(1) { *x = lut[(b >> 4) as usize]; } }
            }
            Data::B8(d) => {
                let mut lut = [T::default(); 256];
                for (l, (&p, &n)) in lut.iter_mut().zip(self.palette.iter().zip(&self.counts)) { if n > 0 { *l = f(p); } }
                for (o, &b) in out.iter_mut().zip(d.iter()) { *o = lut[b as usize]; }
            }
            Data::B16(d) => {
                let (mut last, mut val) = (u16::MAX, T::default());
                for (o, &b) in out.iter_mut().zip(d.iter()) { if b != last { last = b; val = f(self.palette[b as usize]); } *o = val; }
            }
        }
    }
    pub fn unpack(&self, out: &mut [Cell]) { self.map_into(out, |c| c) }

    /// Compact bytes for saving: `u8 version, u16 palette_len, u8 bits, palette_len x u24 cell (ascending),
    /// 32768 indices of `bits` bits` (little endian, 4-bit pairs low nibble first). Equal sections give equal bytes.
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.push(FORMAT);
        if let Data::Uniform(c) = self.data {
            out.extend_from_slice(&[1, 0, 0]);
            out.extend_from_slice(&c.0.to_le_bytes()[..3]);
            return;
        }
        let (palette, _, idx) = self.canonical();
        let bits = width_for(palette.len());
        if bits == 0 { out.extend_from_slice(&[1, 0, 0]); out.extend_from_slice(&palette[0].0.to_le_bytes()[..3]); return; }
        out.extend_from_slice(&(palette.len() as u16).to_le_bytes());
        out.push(bits);
        out.reserve(palette.len() * 3 + VOL * bits as usize / 8);
        for p in &palette { out.extend_from_slice(&p.0.to_le_bytes()[..3]); }
        match bits {
            4 => out.extend(idx.as_chunks::<2>().0.iter().map(|p| (p[0] | (p[1] << 4)) as u8)),
            8 => out.extend(idx.iter().map(|&v| v as u8)),
            _ => for v in idx.iter() { out.extend_from_slice(&v.to_le_bytes()); },
        }
    }

    /// Accepts exactly what `encode` writes and nothing else: any length, width, order or index that is off gives
    /// `None`. Never panics and never allocates more than one section. Block ids are not checked against a registry;
    /// do that with `palette()`.
    pub fn decode(b: &[u8]) -> Option<Section> {
        if b.len() < 7 || b.len() > Self::MAX_ENCODED || b[0] != FORMAT { return None; }
        let n = u16::from_le_bytes([b[1], b[2]]) as usize;
        let bits = b[3];
        if n == 0 || n > VOL || bits != width_for(n) { return None; }
        let (pal, body) = b[4..].split_at_checked(n * 3)?;
        if body.len() != VOL * bits as usize / 8 { return None; }
        let palette: Vec<Cell> = pal.as_chunks::<3>().0.iter().map(|p| Cell(u32::from_le_bytes([p[0], p[1], p[2], 0]))).collect();
        if !palette.windows(2).all(|w| w[0] < w[1]) { return None; }
        if bits == 0 { return Some(Section::uniform(palette[0])); }
        let mut idx: Box<[u16; VOL]> = boxed();
        match bits {
            4 => for (o, &v) in idx.as_chunks_mut::<2>().0.iter_mut().zip(body) { o[0] = (v & 15) as u16; o[1] = (v >> 4) as u16; },
            8 => for (o, &v) in idx.iter_mut().zip(body) { *o = v as u16; },
            _ => for (o, v) in idx.iter_mut().zip(body.as_chunks::<2>().0) { *o = u16::from_le_bytes([v[0], v[1]]); },
        }
        let mut counts = vec![0u32; n];
        for &v in idx.iter() { *counts.get_mut(v as usize)? += 1; }
        if counts.contains(&0) { return None; }
        Some(Section::from_indices(palette, counts, &idx))
    }

    /// Hash of the contents, independent of palette order and width.
    pub fn content_hash(&self) -> u64 {
        if let Data::Uniform(c) = self.data { return ws_types::rng::hash2(0x5EC7, c.0 as u64); }
        let mut h = 0x5EC7u64;
        let (mut last, mut val) = (usize::MAX, 0u64);
        for i in 0..VOL {
            let ix = self.index(i);
            if ix != last { last = ix; val = self.palette[ix].0 as u64; }
            h = (h.rotate_left(5) ^ val).wrapping_mul(0x517C_C1B7_2722_0A95);
        }
        ws_types::rng::mix(h)
    }

    pub fn heap_bytes(&self) -> usize {
        let d = match self.data { Data::Uniform(_) => 0, Data::B4(_) => VOL / 2, Data::B8(_) => VOL, Data::B16(_) => VOL * 2 };
        d + self.palette.capacity() * 4 + self.counts.capacity() * 4 + self.map.as_ref().map_or(0, |w| w.ix.capacity() * 8 + w.free.capacity() * 2 + 64)
    }
}

/// Same cells, whatever the internal layout.
impl PartialEq for Section {
    fn eq(&self, o: &Section) -> bool {
        if self.live != o.live { return false; }
        match (self.is_uniform(), o.is_uniform()) { (Some(a), Some(b)) => return a == b, (None, None) => {}, _ => return false }
        (0..VOL).all(|i| self.get(i) == o.get(i))
    }
}
impl Eq for Section {}

#[cfg(test)]
mod tests {
    use super::*;
    fn cell(r: &mut Rng, kinds: u32) -> Cell { let k = r.below(kinds); Cell::with(BlockId((k * 7 % 6000) as u16), (k % 16) as u8, (k / 16 % 16) as u8) }
    fn check(s: &Section, model: &[Cell]) {
        for i in 0..VOL { assert_eq!(s.get(i), model[i], "cell {i}"); }
        let mut want: Vec<(Cell, u32)> = Vec::new();
        let mut sorted = model.to_vec(); sorted.sort_unstable();
        for c in sorted { match want.last_mut() { Some(l) if l.0 == c => l.1 += 1, _ => want.push((c, 1)) } }
        let mut got: Vec<_> = s.palette().collect(); got.sort_unstable();
        assert_eq!(got, want);
        assert_eq!(s.distinct(), want.len());
        assert_eq!(s.is_uniform().is_some(), want.len() == 1);
    }

    #[test]
    fn set_get_matches_a_plain_array_through_every_width() {
        let mut r = Rng::from_seed(1);
        let mut s = Section::default();
        let mut model = vec![Cell::AIR; VOL];
        for (round, kinds) in [(0, 3u32), (1, 14), (2, 200), (3, 3000), (4, 40_000), (5, 5)] {
            for _ in 0..40_000 {
                let (i, c) = (r.below(VOL as u32) as usize, cell(&mut r, kinds));
                assert_eq!(s.set(i, c), model[i]);
                model[i] = c;
            }
            check(&s, &model);
            assert!(s.bits() >= [4, 4, 8, 16, 16, 16][round], "round {round}");
        }
        // Compaction keeps the contents and narrows the indices.
        for i in 0..VOL { if model[i].0 > 3 { s.set(i, Cell(1)); model[i] = Cell(1); } }
        assert_eq!(s.bits(), 16);
        assert!(s.compact()); assert!(!s.compact());
        assert_eq!(s.bits(), 4);
        check(&s, &model);
        // Filling with one cell collapses to uniform without being asked.
        for i in 0..VOL { s.set(i, Cell(9)); }
        assert_eq!(s.is_uniform(), Some(Cell(9)));
        assert_eq!(s.heap_bytes(), 0);
    }

    #[test]
    fn free_palette_slots_are_reused_before_widening() {
        let mut s = Section::default();
        for k in 0..5000u32 { s.set(0, Cell(k + 1)); s.set(1, Cell(k + 2)); }
        assert_eq!(s.bits(), 4);
        assert_eq!(s.distinct(), 3);
        for k in 0..300u32 { s.set(k as usize, Cell(k + 1)); }
        assert_eq!(s.bits(), 16);
        assert_eq!(s.get(299), Cell(300));
        assert_eq!(s.count(BlockId(7)), 1);
    }

    #[test]
    fn from_cells_unpack_and_map() {
        let mut r = Rng::from_seed(2);
        for kinds in [1u32, 2, 16, 17, 256, 257, 9000] {
            let model: Vec<Cell> = (0..VOL).map(|_| cell(&mut r, kinds)).collect();
            let s = Section::from_cells(&model);
            check(&s, &model);
            assert_eq!(s.bits(), width_for(s.distinct()));
            let mut out = vec![Cell::AIR; VOL]; s.unpack(&mut out);
            assert_eq!(out, model);
            let mut ids = vec![0u16; VOL]; s.map_into(&mut ids, |c| c.block().0);
            assert!(ids.iter().zip(&model).all(|(a, b)| *a == b.block().0));
        }
        // Short and long inputs do not panic.
        let s = Section::from_cells(&[Cell(5); 10]);
        assert_eq!((s.get(9), s.get(10)), (Cell(5), Cell::AIR));
        assert_eq!(Section::from_cells(&vec![Cell(3); VOL + 9]).is_uniform(), Some(Cell(3)));
        assert_eq!(Section::from_cells(&[]).is_uniform(), Some(Cell::AIR));
    }

    #[test]
    fn encode_is_canonical_and_round_trips() {
        let mut r = Rng::from_seed(3);
        for kinds in [1u32, 2, 16, 17, 256, 257, 5000] {
            let model: Vec<Cell> = (0..VOL).map(|_| cell(&mut r, kinds)).collect();
            let a = Section::from_cells(&model);
            // Same contents reached by edits in a different order.
            let mut b = Section::uniform(Cell(0xFF_FFFF));
            let mut order: Vec<usize> = (0..VOL).collect(); r.shuffle(&mut order);
            for i in order { b.set(i, model[i]); }
            assert_eq!(a, b);
            assert_eq!(a.content_hash(), b.content_hash());
            let (mut ea, mut eb) = (Vec::new(), Vec::new());
            a.encode(&mut ea); b.encode(&mut eb);
            assert_eq!(ea, eb);
            assert!(ea.len() <= Section::MAX_ENCODED);
            let d = Section::decode(&ea).expect("decodes");
            check(&d, &model);
            let mut ed = Vec::new(); d.encode(&mut ed);
            assert_eq!(ea, ed);
        }
        let mut worst = Vec::new();
        Section::from_cells(&(0..VOL as u32).map(Cell).collect::<Vec<_>>()).encode(&mut worst);
        assert_eq!(worst.len(), Section::MAX_ENCODED);
    }

    #[test]
    fn decode_rejects_bad_input() {
        let mut ok = Vec::new();
        Section::from_cells(&(0..VOL).map(|i| Cell((i % 5) as u32)).collect::<Vec<_>>()).encode(&mut ok);
        assert!(Section::decode(&ok).is_some());
        assert!(Section::decode(&[]).is_none());
        assert!(Section::decode(&ok[..ok.len() - 1]).is_none(), "truncated");
        let mut b = ok.clone(); b.push(0); assert!(Section::decode(&b).is_none(), "trailing byte");
        let mut b = ok.clone(); b[0] = 9; assert!(Section::decode(&b).is_none(), "version");
        let mut b = ok.clone(); b[3] = 8; assert!(Section::decode(&b).is_none(), "width");
        let mut b = ok.clone(); b[4 + 15] = 0x77; assert!(Section::decode(&b).is_none(), "index past the palette");
        let mut b = ok.clone(); b.swap(4, 7); assert!(Section::decode(&b).is_none(), "palette order");
        let mut b = ok.clone(); b[1] = 0; assert!(Section::decode(&b).is_none(), "empty palette");
        let mut b = ok.clone(); b[1] = 0xFF; b[2] = 0xFF; assert!(Section::decode(&b).is_none(), "palette length lie");
        // Unused palette entry.
        let mut b = Vec::new(); Section::from_cells(&(0..VOL).map(|i| Cell((i == 0) as u32)).collect::<Vec<_>>()).encode(&mut b);
        b[7 + 3] &= 0xF0; assert!(Section::decode(&b).is_none(), "unused entry");
    }

    #[test]
    fn fuzz_decode_never_panics_and_accepts_only_canonical_bytes() {
        let mut r = Rng::from_seed(0xF22);
        let mut seeds: Vec<Vec<u8>> = Vec::new();
        for kinds in [1u32, 2, 9, 16, 17, 100, 256, 257, 700] {
            let mut e = Vec::new();
            Section::from_cells(&(0..VOL).map(|_| cell(&mut r, kinds)).collect::<Vec<_>>()).encode(&mut e);
            seeds.push(e);
        }
        let (mut accepted, mut out) = (0, Vec::new());
        for round in 0..6000u32 {
            let mut b = if round % 4 == 0 {
                // Pure noise with a plausible header.
                let len = [7usize, 4 + 6 + VOL / 2, 4 + 60 + VOL, 4 + 900 + 2 * VOL, r.below(3000) as usize][r.below(5) as usize];
                let mut v: Vec<u8> = (0..len).map(|_| r.next_u32() as u8).collect();
                if v.len() > 3 && r.chance(0.8) { v[0] = FORMAT; v[3] = [0, 4, 8, 16][r.below(4) as usize]; if r.chance(0.5) { v[2] = 0; } }
                v
            } else { seeds[r.below(seeds.len() as u32) as usize].clone() };
            if round % 4 != 0 {
                for _ in 0..r.range(1, 4) {
                    match r.below(6) {
                        0 => { let i = r.below(b.len() as u32) as usize; b[i] ^= 1 << r.below(8); }
                        1 => { let i = r.below(b.len().min(40) as u32) as usize; b[i] = r.next_u32() as u8; }
                        2 => { let n = r.below(b.len() as u32) as usize; b.truncate(n); }
                        3 => { let n = r.below(64); b.extend((0..n).map(|_| 0u8)); }
                        4 => { let (i, j) = (r.below(b.len() as u32) as usize, r.below(b.len() as u32) as usize); b.swap(i, j); }
                        _ => { let i = r.below(b.len() as u32) as usize; let n = (b.len() - i).min(r.below(300) as usize); b.drain(i..i + n); }
                    }
                    if b.is_empty() { break; }
                }
            }
            if let Some(s) = Section::decode(&b) {
                accepted += 1;
                out.clear(); s.encode(&mut out);
                assert_eq!(out, b, "accepted bytes must be canonical");
                assert_eq!(s.palette().map(|p| p.1).sum::<u32>(), VOL as u32);
                let mut s = s; s.set(5, Cell(77)); assert_eq!(s.get(5), Cell(77));
            }
        }
        assert!(accepted > 20, "mutations that leave the bytes valid should still decode ({accepted})");
    }

    #[test] #[ignore = "benchmark"]
    fn bench_section() {
        use std::{hint::black_box, time::Instant};
        let mut r = Rng::from_seed(7);
        let order: Vec<usize> = (0..VOL).map(|_| r.below(VOL as u32) as usize).collect();
        for kinds in [1u32, 12, 200, 2000] {
            let model: Vec<Cell> = (0..VOL).map(|_| cell(&mut r, kinds)).collect();
            let t = Instant::now(); let mut s = Section::default();
            for _ in 0..50 { s = Section::from_cells(black_box(&model)); }
            let build = t.elapsed().as_secs_f64() * 1e6 / 50.0;
            let (t, mut sum) = (Instant::now(), 0u64);
            for _ in 0..200 { for &i in &order { sum = sum.wrapping_add(s.get(black_box(i)).0 as u64); } }
            let rnd = t.elapsed().as_secs_f64() * 1e9 / (200 * VOL) as f64;
            let t = Instant::now();
            for _ in 0..200 { for i in 0..VOL { sum = sum.wrapping_add(s.get(i).0 as u64); } }
            let seq = t.elapsed().as_secs_f64() * 1e9 / (200 * VOL) as f64;
            let t = Instant::now();
            for k in 0..20 { for &i in &order { s.set(i, model[(i + k) & MASK]); } }
            let set = t.elapsed().as_secs_f64() * 1e9 / (20 * VOL) as f64;
            let (t, mut e) = (Instant::now(), Vec::new());
            for _ in 0..50 { e.clear(); s.encode(&mut e); black_box(Section::decode(&e)); }
            let codec = t.elapsed().as_secs_f64() * 1e6 / 50.0;
            println!("{kinds:>5} kinds ({} bit): get {rnd:.2} ns random, {seq:.2} ns sequential; set {set:.1} ns; from_cells {build:.0} us; encode+decode {codec:.0} us, {} bytes [{}]", s.bits(), e.len(), sum & 1);
        }
    }
}
