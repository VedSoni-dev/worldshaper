//! Glyph atlas and measuring without CoreText: the `text` module of every build that is not macOS (Windows 10/11
//! today). Same public surface as `text.rs`, so widgets and the renderer do not know which one they got.
//!
//! macOS (`text.rs`)                       here
//! CoreText shaping and system faces       fontdue over the installed TrueType files: Segoe UI for the interface,
//!                                         Georgia for the History book, Consolas for numbers
//! CoreText fallback fonts                 a short list of fallback files, each loaded the first time it is needed
//! CoreGraphics paths for the icons        the small software path rasteriser at the end of this file
//!
//! Known gaps against the Mac: no ligatures or complex-script shaping (pair kerning only), glyphs sit on whole
//! pixels instead of quarter pixels, no colour emoji. `TextStyle::spec` is a copy of the one in `text.rs`;
//! the test `styles_match_the_mac_module` fails on the Mac when they drift. Notes: docs/build/windows.md.
// On the Mac this file is normally compiled only for its own tests, beside `text.rs`: `icons::paint` then takes the
// CoreGraphics painter, so the icon half is not called.
#![cfg_attr(all(target_os = "macos", not(feature = "portable-text")), allow(dead_code))]
use crate::draw::{Rect, ATLAS};
#[cfg(any(not(target_os = "macos"), feature = "portable-text"))]
use crate::icons;
use crate::icons::Icon;
use rustc_hash::{FxHashMap, FxHashSet, FxHasher};
use std::hash::Hasher;
use std::path::PathBuf;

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

// ---------- which files ----------
/// Font folders, first match wins. `WORLDSHAPER_FONTS` names an extra folder that is looked at first.
fn font_dirs() -> Vec<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let mut d: Vec<PathBuf> = var("WORLDSHAPER_FONTS").into_iter().collect();
    #[cfg(windows)]
    {
        d.push(var("WINDIR").or_else(|| var("SystemRoot")).unwrap_or_else(|| PathBuf::from("C:\\Windows")).join("Fonts"));
        if let Some(l) = var("LOCALAPPDATA") { d.push(l.join("Microsoft").join("Windows").join("Fonts")); }
    }
    // Only so this module can be tested on the Mac that builds it, and so a Linux build would show text.
    #[cfg(not(windows))]
    d.extend(["/System/Library/Fonts/Supplemental", "/Library/Fonts", "/usr/share/fonts/truetype/dejavu", "/usr/share/fonts/truetype/liberation"].map(PathBuf::from));
    d
}
/// Files to try for a role, best first. The tail of each list is what Wine and stripped-down installs have.
fn candidates(fam: Family, weight: u8, italic: bool) -> &'static [&'static str] {
    // Segoe UI, Georgia and Consolas have no medium cut: medium draws as regular, semibold and bold as the heavy file.
    let heavy = weight >= 2;
    match (fam, heavy, italic) {
        (Family::Sans, false, false) => &["segoeui.ttf", "arial.ttf", "tahoma.ttf", "verdana.ttf", "DejaVuSans.ttf", "LiberationSans-Regular.ttf"],
        (Family::Sans, false, true) => &["segoeuii.ttf", "ariali.ttf", "Arial Italic.ttf", "segoeui.ttf", "arial.ttf", "DejaVuSans-Oblique.ttf", "DejaVuSans.ttf"],
        (Family::Sans, true, false) => if weight >= 3 { &["segoeuib.ttf", "seguisb.ttf", "arialbd.ttf", "Arial Bold.ttf", "tahomabd.ttf", "DejaVuSans-Bold.ttf", "segoeui.ttf", "arial.ttf", "tahoma.ttf"] }
            else { &["seguisb.ttf", "segoeuib.ttf", "arialbd.ttf", "Arial Bold.ttf", "tahomabd.ttf", "DejaVuSans-Bold.ttf", "segoeui.ttf", "arial.ttf", "tahoma.ttf"] },
        (Family::Sans, true, true) => &["seguisbi.ttf", "segoeuiz.ttf", "arialbi.ttf", "Arial Bold Italic.ttf", "seguisb.ttf", "segoeuib.ttf", "arialbd.ttf", "arial.ttf"],
        (Family::Serif, false, false) => &["georgia.ttf", "times.ttf", "Times New Roman.ttf", "DejaVuSerif.ttf", "LiberationSerif-Regular.ttf"],
        (Family::Serif, false, true) => &["georgiai.ttf", "Georgia Italic.ttf", "timesi.ttf", "Times New Roman Italic.ttf", "georgia.ttf", "times.ttf", "DejaVuSerif.ttf"],
        (Family::Serif, true, false) => &["georgiab.ttf", "Georgia Bold.ttf", "timesbd.ttf", "Times New Roman Bold.ttf", "georgia.ttf", "times.ttf", "DejaVuSerif-Bold.ttf"],
        (Family::Serif, true, true) => &["georgiaz.ttf", "Georgia Bold Italic.ttf", "timesbi.ttf", "georgiab.ttf", "georgia.ttf", "times.ttf"],
        (Family::Mono, false, false) => &["consola.ttf", "cour.ttf", "lucon.ttf", "Courier New.ttf", "Andale Mono.ttf", "DejaVuSansMono.ttf", "LiberationMono-Regular.ttf"],
        (Family::Mono, false, true) => &["consolai.ttf", "couri.ttf", "Courier New Italic.ttf", "consola.ttf", "cour.ttf", "Courier New.ttf", "DejaVuSansMono.ttf"],
        (Family::Mono, true, false) => &["consolab.ttf", "courbd.ttf", "Courier New Bold.ttf", "consola.ttf", "cour.ttf", "Courier New.ttf", "DejaVuSansMono-Bold.ttf"],
        (Family::Mono, true, true) => &["consolaz.ttf", "courbi.ttf", "consolab.ttf", "consola.ttf", "cour.ttf", "Courier New.ttf"],
    }
}
/// Tried in this order for a character the style's own file does not have: symbols and arrows, the interface face
/// (for the serif and mono styles), then Chinese, Japanese, Korean, Indic scripts, and emoji outlines.
const FALLBACKS: [&[&str]; 8] = [&["seguisym.ttf", "Arial Unicode.ttf", "DejaVuSans.ttf"], &["segoeui.ttf", "arial.ttf", "tahoma.ttf"], &["msyh.ttc", "simsun.ttc"], &["YuGothR.ttc", "meiryo.ttc", "msgothic.ttc"],
    &["malgun.ttf"], &["Nirmala.ttc", "Nirmala.ttf"], &["seguihis.ttf", "ebrima.ttf", "leelawui.ttf"], &["seguiemj.ttf"]];

struct Face { /** Index into `files`; NONE when no file for the role could be read. */ file: u16, size: f32, ascent: f32, descent: f32, cap: f32 }
const NONE: u16 = u16::MAX;
#[derive(Clone, Copy)] struct SGlyph { face: u16, glyph: u16, x: f32, y: f32 }
struct Shaped { glyphs: Vec<SGlyph>, width: f32, used: u32 }
#[derive(Clone, Copy, Default)] struct Slot { x: u16, y: u16, w: u16, h: u16, ox: i16, oy: i16 }
/// One glyph or icon to draw: where (canvas pt) and which atlas texels `[x, y, w, h]`.
#[derive(Clone, Copy, Debug)] pub struct Quad { pub r: Rect, pub uv: [u16; 4] }

/// Largest glyph or icon bitmap side, in pixels.
const SCRATCH: usize = 512;
pub struct Fonts {
    dirs: Vec<PathBuf>, files: Vec<fontdue::Font>, by_name: FxHashMap<&'static str, Option<u16>>, fallback: [Option<u16>; FALLBACKS.len()], fallback_tried: [bool; FALLBACKS.len()], missing: FxHashSet<char>,
    faces: Vec<Face>, face_ix: FxHashMap<(u8, u8, bool, u16), u16>, file_face: FxHashMap<(u16, u16), u16>, shaped: FxHashMap<u64, Shaped>, slots: FxHashMap<u64, Slot>,
    atlas: Vec<u8>, shelf_x: usize, shelf_y: usize, shelf_h: usize, dirty: Option<(u32, u32)>,
    px: f32, text_scale: f32, frame: u32,
    /// Output of `emit` and `icon`; the caller drains it.
    pub quads: Vec<Quad>,
}
impl Default for Fonts { fn default() -> Self { Self::new() } }

impl Fonts {
    pub fn new() -> Fonts {
        Fonts { dirs: font_dirs(), files: Vec::new(), by_name: FxHashMap::default(), fallback: [None; FALLBACKS.len()], fallback_tried: [false; FALLBACKS.len()], missing: FxHashSet::default(),
            faces: Vec::new(), face_ix: FxHashMap::default(), file_face: FxHashMap::default(), shaped: FxHashMap::default(), slots: FxHashMap::default(),
            atlas: vec![0; ATLAS * ATLAS], shelf_x: 1, shelf_y: 1, shelf_h: 0, dirty: None, px: 1.0, text_scale: 1.0, frame: 0, quads: Vec::new() }
    }
    /// Start a frame. `px` = device pixels per canvas point.
    pub fn begin(&mut self, px: f32, text_scale: f32) {
        let px = px.clamp(0.5, 6.0);
        if (px - self.px).abs() > 1e-4 { self.px = px; self.reset_atlas(); }
        if (text_scale - self.text_scale).abs() > 1e-4 { self.text_scale = text_scale; self.shaped.clear(); }
        self.frame = self.frame.wrapping_add(1);
        if self.frame % 512 == 0 { let f = self.frame; self.shaped.retain(|_, s| f.wrapping_sub(s.used) < 1800); }
        if self.shaped.len() > 12_000 { self.shaped.clear(); }
        self.quads.clear();
    }
    fn reset_atlas(&mut self) { self.slots.clear(); self.atlas.fill(0); self.shelf_x = 1; self.shelf_y = 1; self.shelf_h = 0; self.dirty = Some((0, ATLAS as u32)); }
    pub fn atlas(&self) -> &[u8] { &self.atlas }
    /// Rows changed since the last call.
    pub fn take_dirty(&mut self) -> Option<(u32, u32)> { self.dirty.take() }
    pub fn px(&self) -> f32 { self.px }

    /// The first of `names` that exists in a font folder and parses. Each name is tried once per run.
    fn load(&mut self, names: &[&'static str]) -> u16 {
        for name in names {
            if let Some(known) = self.by_name.get(name) { if let Some(i) = known { return *i; } continue; }
            let mut found = None;
            for dir in &self.dirs {
                let Ok(bytes) = std::fs::read(dir.join(name)) else { continue };
                if let Ok(font) = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()) && self.files.len() < NONE as usize - 1 { self.files.push(font); found = Some((self.files.len() - 1) as u16); break; }
            }
            self.by_name.insert(name, found);
            if let Some(i) = found { return i; }
        }
        NONE
    }
    fn face(&mut self, st: TextStyle) -> u16 {
        let sp = st.spec(); let size = sp.size * self.text_scale;
        let key = (sp.fam as u8, sp.weight, sp.italic, (size * 4.0).round() as u16);
        if let Some(i) = self.face_ix.get(&key) { return *i; }
        let file = self.load(candidates(sp.fam, sp.weight, sp.italic));
        let i = self.face_of(file, size);
        self.face_ix.insert(key, i); i
    }
    /// The face for a file at a size, made on first use.
    fn face_of(&mut self, file: u16, size: f32) -> u16 {
        let key = (file, (size * 4.0).round() as u16);
        if let Some(i) = self.file_face.get(&key) { return *i; }
        let (mut a, mut d, mut c) = (size * 0.95, size * 0.25, size * 0.7);
        if let Some(f) = self.files.get(file as usize) {
            if let Some(l) = f.horizontal_line_metrics(size) { a = l.ascent; d = -l.descent; }
            if f.lookup_glyph_index('H') != 0 { c = f.metrics('H', size).bounds.height; }
        }
        self.faces.push(Face { file, size, ascent: a, descent: d, cap: c });
        let i = (self.faces.len() - 1) as u16;
        self.file_face.insert(key, i); i
    }
    pub fn metrics(&mut self, st: TextStyle) -> Metrics {
        let sp = st.spec(); let f = self.face(st); let f = &self.faces[f as usize];
        Metrics { size: sp.size * self.text_scale, line: (sp.line * self.text_scale).round(), ascent: f.ascent, descent: f.descent, cap: f.cap }
    }
    /// Name of the face behind a style (for the notes and tests).
    pub fn face_name(&mut self, st: TextStyle) -> String {
        let f = self.face(st);
        self.files.get(self.faces[f as usize].file as usize).and_then(|f| f.name()).unwrap_or("").to_owned()
    }

    /// The file and glyph that draw `ch`: the style's own file, else the first fallback that has it.
    fn glyph_for(&mut self, own: u16, ch: char) -> (u16, u16) {
        if let Some(f) = self.files.get(own as usize) { let g = f.lookup_glyph_index(ch); if g != 0 { return (own, g); } }
        if ch == ' ' || self.missing.contains(&ch) { return (own, 0); }
        for i in 0..FALLBACKS.len() {
            if !self.fallback_tried[i] { self.fallback_tried[i] = true; let f = self.load(FALLBACKS[i]); self.fallback[i] = (f != NONE).then_some(f); }
            if let Some(file) = self.fallback[i] { let g = self.files[file as usize].lookup_glyph_index(ch); if g != 0 { return (file, g); } }
        }
        if self.missing.len() < 4096 { self.missing.insert(ch); }
        (own, 0)
    }
    fn shape(&mut self, s: &str, face: u16, track: f32) -> u64 {
        let mut h = FxHasher::default(); h.write(s.as_bytes()); h.write_u16(face); h.write_i32((track * 64.0) as i32); let key = h.finish();
        if let Some(e) = self.shaped.get_mut(&key) { e.used = self.frame; return key; }
        let mut out = Shaped { glyphs: Vec::new(), width: 0.0, used: self.frame };
        let (own, size) = { let f = &self.faces[face as usize]; (f.file, f.size) };
        let (mut x, mut prev) = (0.0f32, (NONE, 0u16));
        for ch in s.chars() {
            // Controls, joiners and variation selectors take no room and draw nothing.
            if ch.is_control() || matches!(ch, '\u{200B}'..='\u{200F}' | '\u{2060}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}') { continue; }
            let (file, glyph) = self.glyph_for(own, ch);
            let Some(font) = self.files.get(file as usize) else { x += size * 0.5 + track; continue };
            if prev.0 == file && let Some(k) = font.horizontal_kern_indexed(prev.1, glyph, size) { x += k; }
            let advance = font.metrics_indexed(glyph, size).advance_width;
            let fi = if file == own { face } else { self.face_of(file, size) };
            out.glyphs.push(SGlyph { face: fi, glyph, x, y: 0.0 });
            x += advance + track; prev = (file, glyph);
        }
        out.width = (x - track).max(0.0);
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
            // Whole pixels: fontdue has no sub-pixel offset, and a sharp glyph a quarter pixel off reads better than a soft one.
            let ix = ((x + g.x) * px).round();
            let slot = self.glyph_slot(g.face, g.glyph);
            if slot.w == 0 { continue; }
            let by = base_px - (g.y * px).round();
            self.quads.push(Quad { r: Rect { x: (ix + slot.ox as f32) / px, y: (by - slot.oy as f32) / px, w: slot.w as f32 / px, h: slot.h as f32 / px }, uv: [slot.x, slot.y, slot.w, slot.h] });
        }
        if let Some(s) = self.shaped.get_mut(&key) { s.glyphs = glyphs; }
    }
    fn glyph_slot(&mut self, face: u16, glyph: u16) -> Slot {
        let key = (face as u64) << 32 | (glyph as u64) << 8;
        if let Some(s) = self.slots.get(&key) { return *s; }
        let mut slot = Slot::default();
        let f = &self.faces[face as usize];
        if let Some(font) = self.files.get(f.file as usize) {
            let (m, bitmap) = font.rasterize_indexed(glyph, f.size * self.px);
            if m.width > 0 && m.height > 0 && m.width <= SCRATCH && m.height <= SCRATCH {
                slot = self.store(&bitmap, m.width, m.height);
                slot.ox = m.xmin as i16; slot.oy = (m.ymin + m.height as i32) as i16;
            }
        }
        self.slots.insert(key, slot); slot
    }
    /// Copy a w x h coverage bitmap (top row first) into the atlas.
    fn store(&mut self, bitmap: &[u8], w: usize, h: usize) -> Slot {
        if w == 0 || h == 0 || bitmap.len() < w * h { return Slot::default(); }
        if self.shelf_x + w + 1 > ATLAS { self.shelf_x = 1; self.shelf_y += self.shelf_h + 1; self.shelf_h = 0; }
        if self.shelf_y + h + 1 > ATLAS {
            // Full: start over. Everything still on screen is re-rasterised as it is asked for.
            self.reset_atlas();
        }
        let (ax, ay) = (self.shelf_x, self.shelf_y);
        for r in 0..h { self.atlas[(ay + r) * ATLAS + ax..(ay + r) * ATLAS + ax + w].copy_from_slice(&bitmap[r * w..r * w + w]); }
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
            let mut p = Painter::new(side);
            #[cfg(any(not(target_os = "macos"), feature = "portable-text"))]
            icons::paint(icon, &mut p);
            let slot = self.store(&p.finish(), side, side);
            self.slots.insert(key, slot); slot
        } };
        if slot.w == 0 { return; }
        let (cx, cy) = (((r.x + r.w * 0.5) * px - side as f32 * 0.5).round(), ((r.y + r.h * 0.5) * px - side as f32 * 0.5).round());
        self.quads.push(Quad { r: Rect { x: cx / px, y: cy / px, w: side as f32 / px, h: side as f32 / px }, uv: [slot.x, slot.y, slot.w, slot.h] });
    }
}

// ---------- vector drawing ----------
struct Sub { pts: Vec<[f32; 2]>, closed: bool }
/// Vector drawing for `icons`, with the calls and the meaning of the CoreGraphics one in `text.rs`: a 24 x 24 grid,
/// y down, non-zero fill, round joins, round caps unless `butt(true)`. Curves are flattened; a stroke is the set of
/// pixels within half the line width of the path; a fill is scanned at five sub-lines per pixel row.
pub(crate) struct Painter { side: usize, k: f32, cov: Vec<f32>, tmp: Vec<f32>, subs: Vec<Sub>, width: f32, butt: bool }
impl Painter {
    pub fn new(side: usize) -> Painter {
        Painter { side, k: side as f32 / 24.0, cov: vec![0.0; side * side], tmp: vec![0.0; side * side], subs: Vec::new(), width: crate::icons::STROKE, butt: false }
    }
    /// Coverage, top row first.
    pub fn finish(self) -> Vec<u8> { self.cov.iter().map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8).collect() }

    fn open(&mut self) -> Option<&mut Sub> { self.subs.last_mut().filter(|s| !s.closed) }
    fn push(&mut self, x: f32, y: f32) {
        let p = [x * self.k, y * self.k];
        if self.open().is_none() {
            // After a close the pen is back at the start of that subpath; with no path at all it starts here.
            let start = self.subs.last().and_then(|s| s.pts.first().copied());
            self.subs.push(Sub { pts: start.into_iter().collect(), closed: false });
        }
        if let Some(s) = self.subs.last_mut() { s.pts.push(p); }
    }
    fn pen(&self) -> [f32; 2] {
        let k = self.k;
        self.subs.last().and_then(|s| if s.closed { s.pts.first() } else { s.pts.last() }).map(|p| [p[0] / k, p[1] / k]).unwrap_or([0.0, 0.0])
    }
    fn steps(&self, len: f32, min: usize) -> usize { ((len * self.k / 1.5).ceil() as usize).clamp(min, 96) }

    pub fn m(&mut self, x: f32, y: f32) { self.subs.push(Sub { pts: vec![[x * self.k, y * self.k]], closed: false }); }
    pub fn l(&mut self, x: f32, y: f32) { self.push(x, y); }
    pub fn c(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let [x0, y0] = self.pen();
        let n = self.steps((x1 - x0).hypot(y1 - y0) + (x2 - x1).hypot(y2 - y1) + (x - x2).hypot(y - y2), 4);
        for i in 1..=n {
            let t = i as f32 / n as f32; let u = 1.0 - t;
            let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            self.push(a * x0 + b * x1 + c * x2 + d * x, a * y0 + b * y1 + c * y2 + d * y);
        }
    }
    pub fn q(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let [x0, y0] = self.pen();
        let n = self.steps((cx - x0).hypot(cy - y0) + (x - cx).hypot(y - cy), 4);
        for i in 1..=n {
            let t = i as f32 / n as f32; let u = 1.0 - t;
            self.push(u * u * x0 + 2.0 * u * t * cx + t * t * x, u * u * y0 + 2.0 * u * t * cy + t * t * y);
        }
    }
    pub fn z(&mut self) { if let Some(s) = self.open() { s.closed = true; } }
    /// Degrees, increasing clockwise on screen, 0 = east. Joined to the pen by a straight line when a subpath is open.
    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32) {
        let mut sweep = a1 - a0;
        while sweep < 0.0 { sweep += 360.0; }
        let sweep = sweep.min(360.0).to_radians(); let a0 = a0.to_radians();
        let n = self.steps(sweep * r, 6);
        for i in 0..=n {
            let t = a0 + sweep * i as f32 / n as f32;
            let (x, y) = (cx + r * t.cos(), cy + r * t.sin());
            if i == 0 && self.open().is_none() { self.m(x, y) } else { self.push(x, y) }
        }
    }
    pub fn circle(&mut self, cx: f32, cy: f32, r: f32) { self.m(cx + r, cy); self.arc(cx, cy, r, 0.0, 360.0); self.z(); }
    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
        self.m(x + r, y);
        self.l(x + w - r, y); self.arc(x + w - r, y + r, r, 270.0, 360.0);
        self.l(x + w, y + h - r); self.arc(x + w - r, y + h - r, r, 0.0, 90.0);
        self.l(x + r, y + h); self.arc(x + r, y + h - r, r, 90.0, 180.0);
        self.l(x, y + r); self.arc(x + r, y + r, r, 180.0, 270.0);
        self.z();
    }
    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32) { self.m(x1, y1); self.l(x2, y2); }
    pub fn sw(&mut self, w: f32) { self.width = w; }
    pub fn butt(&mut self, on: bool) { self.butt = on; }
    pub fn dot(&mut self, cx: f32, cy: f32, r: f32) { self.circle(cx, cy, r); self.fill(); }

    /// Paint `tmp` (coverage of the shape just built) over what is there, then forget the path.
    fn composite(&mut self) {
        for (c, a) in self.cov.iter_mut().zip(self.tmp.iter_mut()) { let v = a.clamp(0.0, 1.0); *c += v * (1.0 - *c); *a = 0.0; }
        self.subs.clear();
    }
    pub fn stroke(&mut self) {
        let (side, hw, butt) = (self.side, (self.width * self.k * 0.5).max(0.05), self.butt);
        // `tmp` holds the distance from each pixel centre to the path while the segments are walked.
        self.tmp.fill(f32::INFINITY);
        for s in &self.subs {
            let n = s.pts.len(); if n == 0 { continue; }
            let segs = if s.closed { n } else { n.saturating_sub(1).max(1) };
            for i in 0..segs {
                let (a, b) = (s.pts[i], s.pts[(i + 1) % n]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]); let len2 = dx * dx + dy * dy; let len = len2.sqrt();
                // A butt cap ends the stroke on the line through the end point instead of half a width past it.
                let (cut_a, cut_b) = (butt && !s.closed && i == 0 && len > 0.0, butt && !s.closed && i + 1 == segs && len > 0.0);
                let reach = hw + 1.0;
                let (x0, x1) = (((a[0].min(b[0]) - reach).floor().max(0.0)) as usize, ((a[0].max(b[0]) + reach).ceil().min(side as f32)) as usize);
                let (y0, y1) = (((a[1].min(b[1]) - reach).floor().max(0.0)) as usize, ((a[1].max(b[1]) + reach).ceil().min(side as f32)) as usize);
                for y in y0..y1 { for x in x0..x1 {
                    let (px, py) = (x as f32 + 0.5 - a[0], y as f32 + 0.5 - a[1]);
                    let along = if len > 0.0 { (px * dx + py * dy) / len } else { 0.0 };
                    let t = along.clamp(0.0, len);
                    let (ox, oy) = if len > 0.0 { (px - dx / len * t, py - dy / len * t) } else { (px, py) };
                    let mut d = (ox * ox + oy * oy).sqrt();
                    if cut_a && along < hw { d = d.max(hw - along); }
                    if cut_b && len - along < hw { d = d.max(hw - (len - along)); }
                    let cell = &mut self.tmp[y * side + x];
                    if d < *cell { *cell = d; }
                } }
            }
        }
        for a in self.tmp.iter_mut() { *a = if a.is_finite() { hw + 0.5 - *a } else { 0.0 }; }
        self.composite();
    }
    pub fn fill(&mut self) {
        const SUB: usize = 5;
        let side = self.side;
        let mut edges: Vec<[f32; 4]> = Vec::new();
        for s in &self.subs { let n = s.pts.len(); if n < 3 { continue; } for i in 0..n { let (a, b) = (s.pts[i], s.pts[(i + 1) % n]); if a[1] != b[1] { edges.push([a[0], a[1], b[0], b[1]]); } } }
        let mut xs: Vec<(f32, i32)> = Vec::new();
        for sy in 0..side * SUB {
            let y = (sy as f32 + 0.5) / SUB as f32;
            xs.clear();
            for e in &edges { if (e[1] <= y) != (e[3] <= y) { xs.push((e[0] + (y - e[1]) / (e[3] - e[1]) * (e[2] - e[0]), if e[3] > e[1] { 1 } else { -1 })); } }
            if xs.is_empty() { continue; }
            xs.sort_by(|a, b| a.0.total_cmp(&b.0));
            let row = sy / SUB * side;
            let (mut wind, mut from) = (0, 0.0f32);
            for &(x, dir) in &xs {
                if wind != 0 {
                    let (a, b) = (from.clamp(0.0, side as f32), x.clamp(0.0, side as f32));
                    for cell in a.floor() as usize..(b.ceil() as usize).min(side) { self.tmp[row + cell] += ((b.min(cell as f32 + 1.0) - a.max(cell as f32)).max(0.0)) / SUB as f32; }
                }
                wind += dir; from = x;
            }
        }
        self.composite();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn installed_faces_load_and_measure() {
        let mut f = Fonts::new(); f.begin(2.0, 1.0);
        // A machine with no font files at all still measures (by a rule of thumb) and never panics.
        let have = f.face_name(TextStyle::Body) != "";
        for st in TextStyle::ALL { assert!(f.measure("Wrenfold", st) > 10.0, "{st:?}"); assert!(f.metrics(st).ascent > 4.0); }
        let w = f.measure("A long label that will not fit", TextStyle::Body);
        let used = f.emit("A long label that will not fit", TextStyle::Body, 0.0, 0.0, w * 0.5);
        assert!(used <= w * 0.5 + 0.01);
        f.emit("Hello", TextStyle::Title1, 10.0, 10.0, 1000.0);
        f.emit("\u{2192} \u{4E16}\u{754C} \u{1F600}\u{200D}", TextStyle::Book, 10.0, 60.0, 1000.0);
        if have {
            assert!(used > w * 0.25 && !f.quads.is_empty() && f.take_dirty().is_some());
            assert!(f.measure("Wrenfold", TextStyle::Headline) > f.measure("Wrenfold", TextStyle::Body));
            assert!(f.measure("Wrenfold", TextStyle::BodyEm) >= f.measure("Wrenfold", TextStyle::Body));
            let q = f.quads.iter().find(|q| q.uv[2] > 0).unwrap();
            assert!(q.r.w > 1.0 && q.r.h > 1.0 && q.r.y > 0.0 && q.r.y < 80.0);
            assert!(f.atlas().iter().any(|c| *c > 200), "glyphs reached the atlas");
        }
        assert!(f.measure("", TextStyle::Body) == 0.0);
    }
    #[test]
    fn painter_fills_and_strokes_what_coregraphics_would() {
        let lit = |p: Painter| p.finish().iter().map(|c| *c as f32 / 255.0).sum::<f32>();
        // 96 px for a 24 grid: 4 px per unit.
        let mut p = Painter::new(96); p.dot(12.0, 12.0, 6.0);
        let area = lit(p); let want = std::f32::consts::PI * 24.0 * 24.0;
        assert!((area - want).abs() < want * 0.02, "disc {area} vs {want}");
        // A ring drawn as two circles the same way round would fill solid under the non-zero rule; opposite ways leaves a hole.
        let mut p = Painter::new(96); p.circle(12.0, 12.0, 8.0); p.m(16.0, 12.0); for i in (0..=36).rev() { let t = (i as f32 * 10.0).to_radians(); p.l(12.0 + 4.0 * t.cos(), 12.0 + 4.0 * t.sin()); } p.z(); p.fill();
        let ring = lit(p); let want = std::f32::consts::PI * (32.0 * 32.0 - 16.0 * 16.0);
        assert!((ring - want).abs() < want * 0.03, "ring {ring} vs {want}");
        // A round-capped line: a rectangle plus one disc of the line width.
        let mut p = Painter::new(96); p.sw(2.0); p.line(6.0, 12.0, 18.0, 12.0); p.stroke();
        let round = lit(p); let want = 48.0 * 8.0 + std::f32::consts::PI * 16.0;
        assert!((round - want).abs() < want * 0.03, "round {round} vs {want}");
        let mut p = Painter::new(96); p.sw(2.0); p.butt(true); p.line(6.0, 12.0, 18.0, 12.0); p.stroke();
        let butt = lit(p);
        assert!((butt - 48.0 * 8.0).abs() < 48.0 * 8.0 * 0.03, "butt {butt}");
        // Rounded box outline stays inside the canvas and is symmetric.
        let mut p = Painter::new(48); p.rrect(4.0, 4.0, 16.0, 16.0, 4.0); p.stroke();
        let b = p.finish(); let at = |x: usize, y: usize| b[y * 48 + x];
        assert!(at(24, 8) > 200 && at(8, 24) > 200 && at(39, 24) > 200 && at(24, 39) > 200 && at(24, 24) == 0 && at(1, 1) == 0);
        assert_eq!(at(10, 10), at(37, 37));
        // An arc continues the open subpath with a straight line, like CGContextAddArc.
        let mut p = Painter::new(48); p.m(2.0, 12.0); p.arc(16.0, 12.0, 4.0, 180.0, 0.0); p.stroke();
        let b = p.finish();
        assert!(b[24 * 48 + 12] > 200 && b[16 * 48 + 32] > 200 && b[31 * 48 + 32] == 0);
    }
    /// `TextStyle::spec` lives in two files. This runs on the Mac, where both are compiled.
    #[cfg(all(target_os = "macos", not(feature = "portable-text")))]
    #[test]
    fn styles_match_the_mac_module() {
        assert_eq!(TextStyle::ALL.len(), crate::text::TextStyle::ALL.len());
        for (a, b) in TextStyle::ALL.iter().zip(crate::text::TextStyle::ALL) {
            assert_eq!(format!("{a:?} {:?}", a.spec()), format!("{b:?} {:?}", b.spec()));
        }
    }
}
