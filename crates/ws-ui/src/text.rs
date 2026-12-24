//! Glyph atlas and measuring.
//! CoreText shapes (kerning, tracking, fallback fonts for any script) and rasterises the system faces:
//! SF Pro for the interface, New York for the History book, SF Mono for numbers. Coverage goes into one R8 atlas,
//! keyed by (face, glyph, quarter-pixel bin), so text sits on exact subpixel positions and stays crisp at every scale.
use crate::draw::{Rect, ATLAS};
use crate::icons::{self, Icon};
use rustc_hash::{FxHashMap, FxHasher};
use std::ffi::c_void;
use std::hash::Hasher;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum TextStyle { Display, Title1, Title2, Headline, Body, BodyEm, Callout, CalloutEm, Caption, Book, BookEm, BookItalic, BookTitle, BookCaption, Num, NumSmall }
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Family { Sans, Serif, Mono }
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spec { pub fam: Family, /** 0 regular, 1 medium, 2 semibold, 3 bold */ pub weight: u8, pub italic: bool, pub size: f32, pub line: f32, pub track: f32 }
impl TextStyle {
    pub const ALL: [TextStyle; 16] = [TextStyle::Display, TextStyle::Title1, TextStyle::Title2, TextStyle::Headline, TextStyle::Body, TextStyle::BodyEm, TextStyle::Callout, TextStyle::CalloutEm, TextStyle::Caption, TextStyle::Book, TextStyle::BookEm, TextStyle::BookItalic, TextStyle::BookTitle, TextStyle::BookCaption, TextStyle::Num, TextStyle::NumSmall];
    pub(crate) fn spec(self) -> Spec {
        use Family::*;
        let s = |fam, weight, italic, size, line, track| Spec { fam, weight, italic, size, line, track };
        match self {
            TextStyle::Display => s(Sans, 3, false, 40.0, 44.0, -0.4),
            TextStyle::Title1 => s(Sans, 2, false, 28.0, 34.0, -0.2),
            TextStyle::Title2 => s(Sans, 2, false, 22.0, 28.0, 0.0),
            TextStyle::Headline => s(Sans, 2, false, 17.0, 22.0, 0.0),
            TextStyle::Body => s(Sans, 0, false, 15.0, 20.0, 0.0),
            TextStyle::BodyEm => s(Sans, 2, false, 15.0, 20.0, 0.0),
            TextStyle::Callout => s(Sans, 1, false, 13.0, 18.0, 0.0),
            TextStyle::CalloutEm => s(Sans, 2, false, 13.0, 18.0, 0.0),
            TextStyle::Caption => s(Sans, 1, false, 11.0, 14.0, 0.2),
            TextStyle::Book => s(Serif, 0, false, 17.0, 26.0, 0.0),
            TextStyle::BookEm => s(Serif, 2, false, 17.0, 26.0, 0.0),
            TextStyle::BookItalic => s(Serif, 0, true, 15.0, 22.0, 0.0),
            TextStyle::BookTitle => s(Serif, 2, false, 24.0, 30.0, -0.2),
            TextStyle::BookCaption => s(Serif, 1, false, 13.0, 18.0, 0.1),
            TextStyle::Num => s(Mono, 1, false, 12.5, 18.0, 0.0),
            TextStyle::NumSmall => s(Mono, 1, false, 10.5, 14.0, 0.0),
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Metrics { pub size: f32, pub line: f32, pub ascent: f32, pub descent: f32, pub cap: f32 }

// ---------- CoreFoundation / CoreText / CoreGraphics, by hand: three frameworks every Mac has ----------
type Cf = *const c_void;
#[repr(C)] #[derive(Clone, Copy, Default)] struct CGPoint { x: f64, y: f64 }
#[repr(C)] #[derive(Clone, Copy, Default)] struct CGSize { w: f64, h: f64 }
#[repr(C)] #[derive(Clone, Copy, Default)] struct CGRect { o: CGPoint, s: CGSize }
#[repr(C)] #[derive(Clone, Copy)] struct CFRange { loc: isize, len: isize }
#[allow(non_upper_case_globals)]
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFTypeDictionaryKeyCallBacks: u8; static kCFTypeDictionaryValueCallBacks: u8;
    fn CFRelease(o: Cf); fn CFRetain(o: Cf) -> Cf; fn CFEqual(a: Cf, b: Cf) -> u8;
    fn CFStringCreateWithBytes(alloc: Cf, bytes: *const u8, len: isize, enc: u32, ext: u8) -> Cf;
    fn CFStringGetCString(s: Cf, buf: *mut u8, len: isize, enc: u32) -> u8;
    fn CFNumberCreate(alloc: Cf, ty: isize, v: *const c_void) -> Cf;
    fn CFDictionaryCreate(alloc: Cf, keys: *const Cf, vals: *const Cf, n: isize, kc: *const c_void, vc: *const c_void) -> Cf;
    fn CFDictionaryGetValue(d: Cf, key: Cf) -> Cf;
    fn CFAttributedStringCreate(alloc: Cf, s: Cf, attrs: Cf) -> Cf;
    fn CFArrayGetCount(a: Cf) -> isize; fn CFArrayGetValueAtIndex(a: Cf, i: isize) -> Cf;
}
#[allow(non_upper_case_globals)]
#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    static kCTFontAttributeName: Cf; static kCTKernAttributeName: Cf; static kCTFontTraitsAttribute: Cf; static kCTFontWeightTrait: Cf;
    fn CTFontCreateUIFontForLanguage(ui: u32, size: f64, lang: Cf) -> Cf;
    fn CTFontCopyFontDescriptor(f: Cf) -> Cf;
    fn CTFontDescriptorCreateCopyWithAttributes(d: Cf, attrs: Cf) -> Cf;
    fn CTFontCreateWithFontDescriptor(d: Cf, size: f64, m: *const c_void) -> Cf;
    fn CTFontCreateWithName(name: Cf, size: f64, m: *const c_void) -> Cf;
    fn CTFontCreateCopyWithSymbolicTraits(f: Cf, size: f64, m: *const c_void, value: u32, mask: u32) -> Cf;
    fn CTFontCopyPostScriptName(f: Cf) -> Cf;
    fn CTFontGetBoundingRectsForGlyphs(f: Cf, orient: u32, glyphs: *const u16, rects: *mut CGRect, n: isize) -> CGRect;
    fn CTFontDrawGlyphs(f: Cf, glyphs: *const u16, pos: *const CGPoint, n: usize, ctx: Cf);
    fn CTFontGetAscent(f: Cf) -> f64; fn CTFontGetDescent(f: Cf) -> f64; fn CTFontGetCapHeight(f: Cf) -> f64;
    fn CTLineCreateWithAttributedString(a: Cf) -> Cf; fn CTLineGetGlyphRuns(l: Cf) -> Cf;
    fn CTLineGetTypographicBounds(l: Cf, a: *mut f64, d: *mut f64, lead: *mut f64) -> f64;
    fn CTRunGetGlyphCount(r: Cf) -> isize; fn CTRunGetGlyphs(r: Cf, range: CFRange, out: *mut u16); fn CTRunGetPositions(r: Cf, range: CFRange, out: *mut CGPoint); fn CTRunGetAttributes(r: Cf) -> Cf;
}
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGColorSpaceCreateDeviceGray() -> Cf;
    fn CGBitmapContextCreate(data: *mut c_void, w: usize, h: usize, bpc: usize, bpr: usize, space: Cf, info: u32) -> Cf;
    fn CGContextSetGrayFillColor(c: Cf, g: f64, a: f64); fn CGContextSetGrayStrokeColor(c: Cf, g: f64, a: f64);
    fn CGContextFillRect(c: Cf, r: CGRect);
    fn CGContextSaveGState(c: Cf); fn CGContextRestoreGState(c: Cf); fn CGContextTranslateCTM(c: Cf, x: f64, y: f64); fn CGContextScaleCTM(c: Cf, x: f64, y: f64);
    fn CGContextSetShouldAntialias(c: Cf, on: bool); fn CGContextSetShouldSmoothFonts(c: Cf, on: bool);
    fn CGContextSetAllowsFontSubpixelPositioning(c: Cf, on: bool); fn CGContextSetShouldSubpixelPositionFonts(c: Cf, on: bool);
    fn CGContextSetAllowsFontSubpixelQuantization(c: Cf, on: bool); fn CGContextSetShouldSubpixelQuantizeFonts(c: Cf, on: bool);
    fn CGContextBeginPath(c: Cf); fn CGContextMoveToPoint(c: Cf, x: f64, y: f64); fn CGContextAddLineToPoint(c: Cf, x: f64, y: f64);
    fn CGContextAddCurveToPoint(c: Cf, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64); fn CGContextAddQuadCurveToPoint(c: Cf, cx: f64, cy: f64, x: f64, y: f64);
    fn CGContextAddArc(c: Cf, x: f64, y: f64, r: f64, a0: f64, a1: f64, clockwise: i32); fn CGContextAddArcToPoint(c: Cf, x1: f64, y1: f64, x2: f64, y2: f64, r: f64);
    fn CGContextClosePath(c: Cf); fn CGContextStrokePath(c: Cf); fn CGContextFillPath(c: Cf);
    fn CGContextSetLineWidth(c: Cf, w: f64); fn CGContextSetLineCap(c: Cf, cap: i32); fn CGContextSetLineJoin(c: Cf, join: i32);
}
const UTF8: u32 = 0x0800_0100;
fn cfstr(s: &str) -> Cf { unsafe { CFStringCreateWithBytes(std::ptr::null(), s.as_ptr(), s.len() as isize, UTF8, 0) } }
fn cfnum(v: f64) -> Cf { unsafe { CFNumberCreate(std::ptr::null(), 13, &v as *const f64 as *const c_void) } }
fn cfdict(keys: &[Cf], vals: &[Cf]) -> Cf {
    unsafe { CFDictionaryCreate(std::ptr::null(), keys.as_ptr(), vals.as_ptr(), keys.len() as isize, &raw const kCFTypeDictionaryKeyCallBacks as *const c_void, &raw const kCFTypeDictionaryValueCallBacks as *const c_void) }
}
fn release(o: Cf) { if !o.is_null() { unsafe { CFRelease(o) } } }

/// Vector drawing into the scratch bitmap, used by `icons`. Units are a 24 x 24 grid, y down.
pub(crate) struct Painter { ctx: Cf }
impl Painter {
    pub fn m(&mut self, x: f32, y: f32) { unsafe { CGContextMoveToPoint(self.ctx, x as f64, y as f64) } }
    pub fn l(&mut self, x: f32, y: f32) { unsafe { CGContextAddLineToPoint(self.ctx, x as f64, y as f64) } }
    pub fn c(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) { unsafe { CGContextAddCurveToPoint(self.ctx, x1 as f64, y1 as f64, x2 as f64, y2 as f64, x as f64, y as f64) } }
    pub fn q(&mut self, cx: f32, cy: f32, x: f32, y: f32) { unsafe { CGContextAddQuadCurveToPoint(self.ctx, cx as f64, cy as f64, x as f64, y as f64) } }
    pub fn z(&mut self) { unsafe { CGContextClosePath(self.ctx) } }
    /// Degrees, increasing clockwise on screen, 0 = east.
    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32) { unsafe { CGContextAddArc(self.ctx, cx as f64, cy as f64, r as f64, (a0 as f64).to_radians(), (a1 as f64).to_radians(), 0) } }
    pub fn circle(&mut self, cx: f32, cy: f32, r: f32) { self.m(cx + r, cy); self.arc(cx, cy, r, 0.0, 360.0); self.z(); }
    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let (x, y, w, h, r) = (x as f64, y as f64, w as f64, h as f64, r as f64);
        unsafe { CGContextMoveToPoint(self.ctx, x + r, y); CGContextAddArcToPoint(self.ctx, x + w, y, x + w, y + h, r); CGContextAddArcToPoint(self.ctx, x + w, y + h, x, y + h, r); CGContextAddArcToPoint(self.ctx, x, y + h, x, y, r); CGContextAddArcToPoint(self.ctx, x, y, x + w, y, r); CGContextClosePath(self.ctx); }
    }
    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32) { self.m(x1, y1); self.l(x2, y2); }
    pub fn sw(&mut self, w: f32) { unsafe { CGContextSetLineWidth(self.ctx, w as f64) } }
    pub fn butt(&mut self, on: bool) { unsafe { CGContextSetLineCap(self.ctx, if on { 0 } else { 1 }) } }
    pub fn stroke(&mut self) { unsafe { CGContextStrokePath(self.ctx); CGContextBeginPath(self.ctx) } }
    pub fn fill(&mut self) { unsafe { CGContextFillPath(self.ctx); CGContextBeginPath(self.ctx) } }
    pub fn dot(&mut self, cx: f32, cy: f32, r: f32) { self.circle(cx, cy, r); self.fill(); }
}

struct Face { font: Cf, ascent: f32, descent: f32, cap: f32 }
#[derive(Clone, Copy)] struct SGlyph { face: u16, glyph: u16, x: f32, y: f32 }
struct Shaped { glyphs: Vec<SGlyph>, width: f32, used: u32 }
#[derive(Clone, Copy, Default)] struct Slot { x: u16, y: u16, w: u16, h: u16, ox: i16, oy: i16 }
/// One glyph or icon to draw: where (canvas pt) and which atlas texels `[x, y, w, h]`.
#[derive(Clone, Copy, Debug)] pub struct Quad { pub r: Rect, pub uv: [u16; 4] }

const SCRATCH: usize = 512;
pub struct Fonts {
    faces: Vec<Face>, face_ix: FxHashMap<(u8, u8, bool, u16), u16>, shaped: FxHashMap<u64, Shaped>, slots: FxHashMap<u64, Slot>,
    atlas: Vec<u8>, shelf_x: usize, shelf_y: usize, shelf_h: usize, dirty: Option<(u32, u32)>,
    ctx: Cf, buf: Vec<u8>, px: f32, text_scale: f32, frame: u32,
    tmp_g: Vec<u16>, tmp_p: Vec<CGPoint>,
    /// Output of `emit` and `icon`; the caller drains it.
    pub quads: Vec<Quad>,
}
// The CoreText objects are only ever used by the thread that owns the `Fonts`.
unsafe impl Send for Fonts {}
impl Drop for Fonts { fn drop(&mut self) { for f in &self.faces { release(f.font); } release(self.ctx); } }
impl Default for Fonts { fn default() -> Self { Self::new() } }

impl Fonts {
    pub fn new() -> Fonts {
        let mut buf = vec![0u8; SCRATCH * SCRATCH];
        let ctx = unsafe {
            let space = CGColorSpaceCreateDeviceGray();
            let c = CGBitmapContextCreate(buf.as_mut_ptr() as *mut c_void, SCRATCH, SCRATCH, 8, SCRATCH, space, 0);
            release(space);
            if !c.is_null() {
                CGContextSetShouldAntialias(c, true); CGContextSetShouldSmoothFonts(c, false);
                CGContextSetAllowsFontSubpixelPositioning(c, true); CGContextSetShouldSubpixelPositionFonts(c, true);
                CGContextSetAllowsFontSubpixelQuantization(c, false); CGContextSetShouldSubpixelQuantizeFonts(c, false);
                CGContextSetLineCap(c, 1); CGContextSetLineJoin(c, 1);
            }
            c
        };
        Fonts { faces: Vec::new(), face_ix: FxHashMap::default(), shaped: FxHashMap::default(), slots: FxHashMap::default(), atlas: vec![0; ATLAS * ATLAS], shelf_x: 1, shelf_y: 1, shelf_h: 0, dirty: None,
            ctx, buf, px: 1.0, text_scale: 1.0, frame: 0, tmp_g: Vec::new(), tmp_p: Vec::new(), quads: Vec::new() }
    }
    /// Start a frame. `px` = device pixels per canvas point.
    pub fn begin(&mut self, px: f32, text_scale: f32) {
        let px = px.clamp(0.5, 6.0);
        if (px - self.px).abs() > 1e-4 { self.px = px; self.reset_atlas(); }
        if (text_scale - self.text_scale).abs() > 1e-4 { self.text_scale = text_scale; self.shaped.clear(); }
        self.frame = self.frame.wrapping_add(1);
        if self.frame.is_multiple_of(512) { let f = self.frame; self.shaped.retain(|_, s| f.wrapping_sub(s.used) < 1800); }
        if self.shaped.len() > 12_000 { self.shaped.clear(); }
        self.quads.clear();
    }
    fn reset_atlas(&mut self) { self.slots.clear(); self.atlas.fill(0); self.shelf_x = 1; self.shelf_y = 1; self.shelf_h = 0; self.dirty = Some((0, ATLAS as u32)); }
    pub fn atlas(&self) -> &[u8] { &self.atlas }
    /// Rows changed since the last call.
    pub fn take_dirty(&mut self) -> Option<(u32, u32)> { self.dirty.take() }
    pub fn px(&self) -> f32 { self.px }

    fn face(&mut self, st: TextStyle) -> u16 {
        let sp = st.spec(); let size = sp.size * self.text_scale;
        let key = (sp.fam as u8, sp.weight, sp.italic, (size * 4.0).round() as u16);
        if let Some(i) = self.face_ix.get(&key) { return *i; }
        let font = make_font(sp.fam, sp.weight, sp.italic, size as f64);
        let i = self.push_face(font);
        self.face_ix.insert(key, i); i
    }
    fn push_face(&mut self, font: Cf) -> u16 {
        let (a, d, c) = unsafe { (CTFontGetAscent(font) as f32, CTFontGetDescent(font) as f32, CTFontGetCapHeight(font) as f32) };
        self.faces.push(Face { font, ascent: a, descent: d, cap: c }); (self.faces.len() - 1) as u16
    }
    pub fn metrics(&mut self, st: TextStyle) -> Metrics {
        let sp = st.spec(); let f = self.face(st); let f = &self.faces[f as usize];
        Metrics { size: sp.size * self.text_scale, line: (sp.line * self.text_scale).round(), ascent: f.ascent, descent: f.descent, cap: f.cap }
    }
    /// PostScript name of the face behind a style (for the notes and tests).
    pub fn face_name(&mut self, st: TextStyle) -> String {
        let f = self.face(st); let mut b = [0u8; 128];
        unsafe { let n = CTFontCopyPostScriptName(self.faces[f as usize].font); if n.is_null() { return String::new(); } CFStringGetCString(n, b.as_mut_ptr(), 128, UTF8); release(n); }
        String::from_utf8_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]).into_owned()
    }

    fn shape(&mut self, s: &str, face: u16, track: f32) -> u64 {
        let mut h = FxHasher::default(); h.write(s.as_bytes()); h.write_u16(face); h.write_i32((track * 64.0) as i32); let key = h.finish();
        if let Some(e) = self.shaped.get_mut(&key) { e.used = self.frame; return key; }
        let mut out = Shaped { glyphs: Vec::new(), width: 0.0, used: self.frame };
        if !s.is_empty() { unsafe {
            let font = self.faces[face as usize].font;
            let cs = cfstr(s);
            if !cs.is_null() {
                let kern = cfnum(track as f64);
                let attrs = if track != 0.0 { cfdict(&[kCTFontAttributeName, kCTKernAttributeName], &[font, kern]) } else { cfdict(&[kCTFontAttributeName], &[font]) };
                let astr = CFAttributedStringCreate(std::ptr::null(), cs, attrs);
                let line = CTLineCreateWithAttributedString(astr);
                let runs = CTLineGetGlyphRuns(line);
                for i in 0..CFArrayGetCount(runs) {
                    let run = CFArrayGetValueAtIndex(runs, i); let n = CTRunGetGlyphCount(run) as usize; if n == 0 { continue; }
                    let rf = CFDictionaryGetValue(CTRunGetAttributes(run), kCTFontAttributeName);
                    let fi = if rf.is_null() || rf == font { face } else {
                        match self.faces.iter().position(|f| f.font == rf || CFEqual(f.font, rf) != 0) { Some(p) => p as u16, None => { CFRetain(rf); self.push_face(rf) } }
                    };
                    self.tmp_g.clear(); self.tmp_g.resize(n, 0); self.tmp_p.clear(); self.tmp_p.resize(n, CGPoint::default());
                    CTRunGetGlyphs(run, CFRange { loc: 0, len: 0 }, self.tmp_g.as_mut_ptr()); CTRunGetPositions(run, CFRange { loc: 0, len: 0 }, self.tmp_p.as_mut_ptr());
                    for k in 0..n { out.glyphs.push(SGlyph { face: fi, glyph: self.tmp_g[k], x: self.tmp_p[k].x as f32, y: self.tmp_p[k].y as f32 }); }
                }
                let (mut a, mut d, mut l) = (0.0, 0.0, 0.0);
                out.width = (CTLineGetTypographicBounds(line, &mut a, &mut d, &mut l) as f32 - track).max(0.0);
                release(line); release(astr); release(attrs); release(kern); release(cs);
            }
        } }
        self.shaped.insert(key, out); key
    }
    /// Width of one line in points.
    pub fn measure(&mut self, s: &str, st: TextStyle) -> f32 { let f = self.face(st); let k = self.shape(s, f, st.spec().track * self.text_scale); self.shaped[&k].width }

    /// Lay out one line with its line box starting at (x, y). Longer than `max_w`: cut with an ellipsis, never mid-glyph.
    /// Quads are appended to `self.quads`. Returns the width used.
    pub fn emit(&mut self, s: &str, st: TextStyle, x: f32, y: f32, max_w: f32) -> f32 {
        let m = self.metrics(st); let face = self.face(st); let track = st.spec().track * self.text_scale;
        let base = ((y + (m.line - (m.ascent + m.descent)) * 0.5 + m.ascent) * self.px).round();
        let key = self.shape(s, face, track); let w = self.shaped[&key].width;
        if w <= max_w + 0.01 { self.place(key, usize::MAX, x, base); return w; }
        let ek = self.shape("\u{2026}", face, 0.0); let ew = self.shaped[&ek].width; let limit = max_w - ew;
        let (mut keep, mut end) = (0, 0.0);
        { let g = &self.shaped[&key].glyphs; for i in 0..g.len() { let e = if i + 1 < g.len() { g[i + 1].x } else { w }; if e > limit { break; } keep = i + 1; end = e; } }
        if limit <= 0.0 { return 0.0; }
        self.place(key, keep, x, base); self.place(ek, usize::MAX, x + end, base); end + ew
    }
    fn place(&mut self, key: u64, count: usize, x: f32, base_px: f32) {
        let glyphs = match self.shaped.get_mut(&key) { Some(s) => std::mem::take(&mut s.glyphs), None => return };
        let px = self.px;
        for g in glyphs.iter().take(count) {
            let fx = (x + g.x) * px; let ix = fx.floor(); let bin = (((fx - ix) * 4.0) as u8).min(3);
            let slot = self.glyph_slot(g.face, g.glyph, bin);
            if slot.w == 0 { continue; }
            let by = base_px - (g.y * px).round();
            self.quads.push(Quad { r: Rect { x: (ix + slot.ox as f32) / px, y: (by - slot.oy as f32) / px, w: slot.w as f32 / px, h: slot.h as f32 / px }, uv: [slot.x, slot.y, slot.w, slot.h] });
        }
        if let Some(s) = self.shaped.get_mut(&key) { s.glyphs = glyphs; }
    }
    fn glyph_slot(&mut self, face: u16, glyph: u16, bin: u8) -> Slot {
        let key = (face as u64) << 32 | (glyph as u64) << 8 | bin as u64;
        if let Some(s) = self.slots.get(&key) { return *s; }
        let font = self.faces[face as usize].font; let px = self.px as f64; let sub = bin as f64 * 0.25;
        let mut slot = Slot::default();
        unsafe {
            let mut bb = CGRect::default();
            CTFontGetBoundingRectsForGlyphs(font, 0, &glyph, &mut bb, 1);
            if bb.s.w > 0.0 && bb.s.h > 0.0 && !self.ctx.is_null() {
                let x0 = (bb.o.x * px + sub).floor() - 1.0; let x1 = ((bb.o.x + bb.s.w) * px + sub).ceil() + 1.0;
                let y0 = (bb.o.y * px).floor() - 1.0; let y1 = ((bb.o.y + bb.s.h) * px).ceil() + 1.0;
                let (w, h) = (((x1 - x0) as usize).min(SCRATCH), ((y1 - y0) as usize).min(SCRATCH));
                self.clear_scratch(w, h);
                CGContextSaveGState(self.ctx); CGContextTranslateCTM(self.ctx, sub - x0, -y0); CGContextScaleCTM(self.ctx, px, px);
                CGContextSetGrayFillColor(self.ctx, 1.0, 1.0);
                CTFontDrawGlyphs(font, &glyph, &CGPoint { x: 0.0, y: 0.0 }, 1, self.ctx);
                CGContextRestoreGState(self.ctx);
                slot = self.store(w, h); slot.ox = x0 as i16; slot.oy = y1 as i16;
            }
        }
        self.slots.insert(key, slot); slot
    }
    fn clear_scratch(&mut self, w: usize, h: usize) {
        unsafe { CGContextSetGrayFillColor(self.ctx, 0.0, 1.0); CGContextFillRect(self.ctx, CGRect { o: CGPoint { x: 0.0, y: 0.0 }, s: CGSize { w: w as f64 + 1.0, h: h as f64 + 1.0 } }); }
    }
    /// Copy the bottom-left w x h of the scratch bitmap into the atlas.
    fn store(&mut self, w: usize, h: usize) -> Slot {
        if w == 0 || h == 0 { return Slot::default(); }
        if self.shelf_x + w + 1 > ATLAS { self.shelf_x = 1; self.shelf_y += self.shelf_h + 1; self.shelf_h = 0; }
        if self.shelf_y + h + 1 > ATLAS {
            // Full: start over. Everything still on screen is re-rasterised as it is asked for.
            self.reset_atlas();
        }
        let (ax, ay) = (self.shelf_x, self.shelf_y);
        for r in 0..h { let src = (SCRATCH - h + r) * SCRATCH; self.atlas[(ay + r) * ATLAS + ax..(ay + r) * ATLAS + ax + w].copy_from_slice(&self.buf[src..src + w]); }
        self.shelf_x += w + 1; self.shelf_h = self.shelf_h.max(h);
        let (lo, hi) = (ay as u32, (ay + h) as u32);
        self.dirty = Some(match self.dirty { Some((a, b)) => (a.min(lo), b.max(hi)), None => (lo, hi) });
        Slot { x: ax as u16, y: ay as u16, w: w as u16, h: h as u16, ox: 0, oy: 0 }
    }
    /// A vector icon drawn into rect `r` (square, canvas pt). Appends one quad.
    pub fn icon(&mut self, icon: Icon, r: Rect) {
        let px = self.px; let side = ((r.w.min(r.h) * px).round() as usize).clamp(4, SCRATCH - 2);
        let key = 0xFFFFu64 << 32 | (icon as u64) << 16 | side as u64;
        let slot = match self.slots.get(&key) { Some(s) => *s, None => {
            let mut slot = Slot::default();
            if !self.ctx.is_null() {
                self.clear_scratch(side, side);
                unsafe {
                    CGContextSaveGState(self.ctx); CGContextTranslateCTM(self.ctx, 0.0, side as f64); let k = side as f64 / 24.0; CGContextScaleCTM(self.ctx, k, -k);
                    CGContextSetGrayFillColor(self.ctx, 1.0, 1.0); CGContextSetGrayStrokeColor(self.ctx, 1.0, 1.0); CGContextSetLineWidth(self.ctx, icons::STROKE as f64); CGContextSetLineCap(self.ctx, 1); CGContextSetLineJoin(self.ctx, 1); CGContextBeginPath(self.ctx);
                    icons::paint(icon, &mut Painter { ctx: self.ctx });
                    CGContextRestoreGState(self.ctx);
                }
                slot = self.store(side, side);
            }
            self.slots.insert(key, slot); slot
        } };
        if slot.w == 0 { return; }
        let (cx, cy) = (((r.x + r.w * 0.5) * px - side as f32 * 0.5).round(), ((r.y + r.h * 0.5) * px - side as f32 * 0.5).round());
        self.quads.push(Quad { r: Rect { x: cx / px, y: cy / px, w: side as f32 / px, h: side as f32 / px }, uv: [slot.x, slot.y, slot.w, slot.h] });
    }
}

/// The system faces by role. Weight and design are asked for through font descriptor traits, the way AppKit does it,
/// so optical sizes follow the point size.
fn make_font(fam: Family, weight: u8, italic: bool, size: f64) -> Cf {
    let w = [0.0, 0.23, 0.3, 0.4][weight.min(3) as usize];
    unsafe {
        let base = CTFontCreateUIFontForLanguage(2, size, std::ptr::null());
        let wn = cfnum(w); let dk = cfstr("NSCTFontUIFontDesignTrait");
        let dv = cfstr(match fam { Family::Sans => "NSCTFontUIFontDesignDefault", Family::Serif => "NSCTFontUIFontDesignSerif", Family::Mono => "NSCTFontUIFontDesignMonospaced" });
        let traits = if fam == Family::Sans { cfdict(&[kCTFontWeightTrait], &[wn]) } else { cfdict(&[kCTFontWeightTrait, dk], &[wn, dv]) };
        let attrs = cfdict(&[kCTFontTraitsAttribute], &[traits]);
        let d0 = CTFontCopyFontDescriptor(base); let d1 = CTFontDescriptorCreateCopyWithAttributes(d0, attrs);
        let mut f = CTFontCreateWithFontDescriptor(d1, size, std::ptr::null());
        for o in [d1, d0, attrs, traits, dv, dk, wn] { release(o); }
        if f.is_null() { f = base; } else { release(base); }
        if fam != Family::Sans && !design_matches(f, fam) {
            // Older systems: fall back to a named face of the same role.
            for name in if fam == Family::Serif { ["Charter", "Georgia", "Times New Roman"] } else { ["SF Mono", "Menlo", "Monaco"] } {
                let n = cfstr(name); let g = CTFontCreateWithName(n, size, std::ptr::null()); release(n);
                if !g.is_null() { release(f); f = g; break; }
            }
        }
        if italic { let g = CTFontCreateCopyWithSymbolicTraits(f, size, std::ptr::null(), 1, 1); if !g.is_null() { release(f); f = g; } }
        f
    }
}
fn design_matches(f: Cf, fam: Family) -> bool {
    let mut b = [0u8; 128];
    unsafe { let n = CTFontCopyPostScriptName(f); if n.is_null() { return false; } CFStringGetCString(n, b.as_mut_ptr(), 128, UTF8); release(n); }
    let s = String::from_utf8_lossy(&b).to_ascii_lowercase();
    match fam { Family::Serif => s.contains("newyork") || s.contains("ny"), Family::Mono => s.contains("mono"), Family::Sans => true }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn system_faces_load_and_measure() {
        let mut f = Fonts::new(); f.begin(2.0, 1.0);
        for st in TextStyle::ALL { assert!(f.measure("Wrenfold", st) > 10.0, "{st:?}"); assert!(f.metrics(st).ascent > 4.0); }
        assert!(f.measure("Wrenfold", TextStyle::Headline) > f.measure("Wrenfold", TextStyle::Body));
        let w = f.measure("A long label that will not fit", TextStyle::Body);
        let used = f.emit("A long label that will not fit", TextStyle::Body, 0.0, 0.0, w * 0.5);
        assert!(used <= w * 0.5 + 0.01 && used > w * 0.25 && !f.quads.is_empty());
        assert!(f.take_dirty().is_some());
        // Numbers are tabular.
        assert!((f.measure("1111", TextStyle::Num) - f.measure("8888", TextStyle::Num)).abs() < 0.01);
    }
}
