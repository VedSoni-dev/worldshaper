//! The valley's type: four embedded OFL families set with fontdue, the same on every platform.
//! `Scribe` owns its own R8 coverage atlas, so anyone who needs text in this style (the interface, speech scraps in the
//! world) can hold one. Licences and sources: `crates/ws-ui/fonts/README.md`.
use crate::draw::{Rect, ATLAS};
use crate::text::Quad;
use fontdue::{Font, FontSettings};
use rustc_hash::{FxHashMap, FxHasher};
use std::hash::Hasher;
use std::sync::OnceLock;

/// Which hand set the words.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Typeface {
    /** IM Fell English: titles, laws */ Fell = 0, FellItalic = 1, /** small capitals: stamped labels */ FellSc = 2,
    /** Crimson Text: everything that is read */ Text = 3, TextItalic = 4, TextBold = 5,
    /** Kalam: what people say and write */ Hand = 6, /** Reenie Beanie: the chronicler's margin */ Note = 7,
}
static FACES: OnceLock<Vec<Font>> = OnceLock::new();
fn faces() -> &'static [Font] {
    FACES.get_or_init(|| {
        let files: [&[u8]; 8] = [
            include_bytes!("../fonts/IMFellEnglish-Regular.ttf"), include_bytes!("../fonts/IMFellEnglish-Italic.ttf"), include_bytes!("../fonts/IMFellEnglishSC-Regular.ttf"),
            include_bytes!("../fonts/CrimsonText-Regular.ttf"), include_bytes!("../fonts/CrimsonText-Italic.ttf"), include_bytes!("../fonts/CrimsonText-SemiBold.ttf"),
            include_bytes!("../fonts/Kalam-Regular.ttf"), include_bytes!("../fonts/ReenieBeanie.ttf"),
        ];
        // The files are part of the binary; if one could not be read there is no text at all, which must be loud.
        files.iter().map(|b| Font::from_bytes(*b, FontSettings { scale: 36.0, ..Default::default() }).expect("embedded font")).collect()
    })
}

#[derive(Clone, Copy, Default)] struct Slot { x: u16, y: u16, w: u16, h: u16, ox: i16, oy: i16 }
struct Shaped { glyphs: Vec<(u16, f32)>, width: f32, used: u32 }
#[derive(Clone, Copy, Debug, Default)] pub struct FaceMetrics { pub ascent: f32, pub descent: f32, pub x_height: f32 }

pub struct Scribe {
    atlas: Vec<u8>, shelf_x: usize, shelf_y: usize, shelf_h: usize, dirty: Option<(u32, u32)>,
    slots: FxHashMap<u64, Slot>, shaped: FxHashMap<u64, Shaped>, px: f32, frame: u32,
    /// Output of `emit`: one quad per visible glyph, in reading order. The caller drains it.
    pub quads: Vec<Quad>,
}
impl Default for Scribe { fn default() -> Self { Self::new() } }
impl Scribe {
    pub fn new() -> Scribe { faces(); Scribe { atlas: vec![0; ATLAS * ATLAS], shelf_x: 1, shelf_y: 1, shelf_h: 0, dirty: Some((0, ATLAS as u32)), slots: FxHashMap::default(), shaped: FxHashMap::default(), px: 1.0, frame: 0, quads: Vec::new() } }
    /// Start a frame. `px` = device pixels per canvas point.
    pub fn begin(&mut self, px: f32) {
        let px = px.clamp(0.5, 6.0);
        if (px - self.px).abs() > 1e-4 { self.px = px; self.reset(); }
        self.frame = self.frame.wrapping_add(1);
        if self.frame.is_multiple_of(512) { let f = self.frame; self.shaped.retain(|_, s| f.wrapping_sub(s.used) < 1800); }
        if self.shaped.len() > 12_000 { self.shaped.clear(); }
        self.quads.clear();
    }
    fn reset(&mut self) { self.slots.clear(); self.atlas.fill(0); self.shelf_x = 1; self.shelf_y = 1; self.shelf_h = 0; self.dirty = Some((0, ATLAS as u32)); }
    pub fn atlas(&self) -> &[u8] { &self.atlas }
    pub fn take_dirty(&mut self) -> Option<(u32, u32)> { self.dirty.take() }
    /// Mark the whole atlas for upload (after the renderer switched to it).
    pub fn mark_all_dirty(&mut self) { self.dirty = Some((0, ATLAS as u32)); }
    pub fn px(&self) -> f32 { self.px }
    pub fn metrics(&self, face: Typeface, size: f32) -> FaceMetrics {
        let f = &faces()[face as usize]; let m = f.horizontal_line_metrics(size).unwrap_or(fontdue::LineMetrics { ascent: size * 0.8, descent: -size * 0.2, line_gap: 0.0, new_line_size: size });
        FaceMetrics { ascent: m.ascent, descent: -m.descent, x_height: f.metrics('x', size).height as f32 }
    }

    fn shape(&mut self, s: &str, face: Typeface, size: f32) -> u64 {
        let mut h = FxHasher::default(); h.write(s.as_bytes()); h.write_u8(face as u8); h.write_u32((size * 16.0) as u32); let key = h.finish();
        if let Some(e) = self.shaped.get_mut(&key) { e.used = self.frame; return key; }
        let f = &faces()[face as usize]; let mut out = Shaped { glyphs: Vec::new(), width: 0.0, used: self.frame };
        let (mut x, mut prev) = (0.0f32, None);
        for ch in s.chars() {
            if ch.is_control() { continue; }
            let gi = f.lookup_glyph_index(ch);
            if let Some(p) = prev { x += f.horizontal_kern_indexed(p, gi, size).unwrap_or(0.0); }
            out.glyphs.push((gi, x)); x += f.metrics_indexed(gi, size).advance_width; prev = Some(gi);
        }
        out.width = x; self.shaped.insert(key, out); key
    }
    /// Width of one line in points.
    pub fn measure(&mut self, s: &str, face: Typeface, size: f32) -> f32 { let k = self.shape(s, face, size); self.shaped[&k].width }
    /// Set one line with its baseline at `base` (canvas pt). Longer than `max_w`: cut with an ellipsis. Returns the width used.
    pub fn emit(&mut self, s: &str, face: Typeface, size: f32, x: f32, base: f32, max_w: f32) -> f32 {
        let key = self.shape(s, face, size); let w = self.shaped[&key].width; let base_px = (base * self.px).round();
        if w <= max_w + 0.01 { self.place(key, usize::MAX, face, size, x, base_px); return w; }
        let ek = self.shape("\u{2026}", face, size); let ew = self.shaped[&ek].width; let limit = max_w - ew;
        if limit <= 0.0 { return 0.0; }
        let (mut keep, mut end) = (0, 0.0);
        { let g = &self.shaped[&key].glyphs; for i in 0..g.len() { let e = if i + 1 < g.len() { g[i + 1].1 } else { w }; if e > limit { break; } keep = i + 1; end = e; } }
        self.place(key, keep, face, size, x, base_px); self.place(ek, usize::MAX, face, size, x + end, base_px); end + ew
    }
    fn place(&mut self, key: u64, count: usize, face: Typeface, size: f32, x: f32, base_px: f32) {
        let glyphs = match self.shaped.get_mut(&key) { Some(s) => std::mem::take(&mut s.glyphs), None => return }; let px = self.px;
        for (gi, gx) in glyphs.iter().take(count) {
            let ix = ((x + gx) * px).round(); let slot = self.slot(face, *gi, size);
            if slot.w == 0 { continue; }
            self.quads.push(Quad { r: Rect { x: (ix + slot.ox as f32) / px, y: (base_px - slot.oy as f32) / px, w: slot.w as f32 / px, h: slot.h as f32 / px }, uv: [slot.x, slot.y, slot.w, slot.h] });
        }
        if let Some(s) = self.shaped.get_mut(&key) { s.glyphs = glyphs; }
    }
    fn slot(&mut self, face: Typeface, gi: u16, size: f32) -> Slot {
        let spx = size * self.px; let key = (face as u64) << 48 | (gi as u64) << 24 | ((spx * 8.0) as u64 & 0xFF_FFFF);
        if let Some(s) = self.slots.get(&key) { return *s; }
        let (m, bmp) = faces()[face as usize].rasterize_indexed(gi, spx);
        let mut slot = Slot::default();
        if m.width > 0 && m.height > 0 && m.width < ATLAS / 2 && m.height < ATLAS / 2 {
            let (w, h) = (m.width, m.height);
            if self.shelf_x + w + 1 > ATLAS { self.shelf_x = 1; self.shelf_y += self.shelf_h + 1; self.shelf_h = 0; }
            if self.shelf_y + h + 1 > ATLAS { self.reset(); }
            let (ax, ay) = (self.shelf_x, self.shelf_y);
            for r in 0..h { self.atlas[(ay + r) * ATLAS + ax..(ay + r) * ATLAS + ax + w].copy_from_slice(&bmp[r * w..r * w + w]); }
            self.shelf_x += w + 1; self.shelf_h = self.shelf_h.max(h);
            let (lo, hi) = (ay as u32, (ay + h) as u32); self.dirty = Some(match self.dirty { Some((a, b)) => (a.min(lo), b.max(hi)), None => (lo, hi) });
            slot = Slot { x: ax as u16, y: ay as u16, w: w as u16, h: h as u16, ox: m.xmin as i16, oy: (m.ymin + m.height as i32) as i16 };
        }
        self.slots.insert(key, slot); slot
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_face_sets_text_and_cuts_with_an_ellipsis() {
        let mut s = Scribe::new(); s.begin(2.0);
        for f in [Typeface::Fell, Typeface::FellItalic, Typeface::FellSc, Typeface::Text, Typeface::TextItalic, Typeface::TextBold, Typeface::Hand, Typeface::Note] {
            let w = s.measure("The wolves hunt at night", f, 16.0); assert!(w > 60.0 && w < 260.0, "{f:?}: {w}");
            s.quads.clear(); let used = s.emit("The wolves hunt at night", f, 16.0, 0.0, 20.0, w * 0.5); assert!(used <= w * 0.5 + 0.01 && !s.quads.is_empty(), "{f:?}");
            assert!(s.metrics(f, 16.0).ascent > 6.0);
        }
        assert!(s.take_dirty().is_some());
    }
}
