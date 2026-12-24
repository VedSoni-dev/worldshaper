//! Draws every in-game screen to png with a small CPU rasteriser, so the interface can be looked at without the game.
//! Usage: cargo run --release -p ws-ui --example shots -- <out dir> [scale=1] [only=name]
//! The rasteriser implements `Draw` the way ws-render must: boxes with gradient and inner border, soft shadows,
//! glass (blurred, darkened backdrop + tint), atlas glyphs, and stand-ins for thing icons, images and people.
use std::sync::Arc;
use ws_types::glam::Vec3;
use ws_types::*;
use ws_ui::*;

struct Fb { w: usize, h: usize, px: Vec<[f32; 3]> }
fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn hex(c: u32) -> [f32; 3] { [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0] }
fn mixc(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] { [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)] }
fn hash(x: i32, y: i32) -> f32 { let mut h = (x as u32).wrapping_mul(0x9E37_79B9) ^ (y as u32).wrapping_mul(0x85EB_CA6B); h ^= h >> 15; h = h.wrapping_mul(0x2C1B_3C6D); h ^= h >> 12; (h & 0xFFFF) as f32 / 65535.0 }

/// A flat painted valley: the kind of picture the HUD has to sit on. `night` makes it dark.
fn backdrop(w: usize, h: usize, night: bool, bright: bool) -> Fb {
    let mut px = vec![[0.0; 3]; w * h];
    let (sky_top, sky_low) = if night { (hex(0x141B2E), hex(0x2B3554)) } else if bright { (hex(0xE9F1F6), hex(0xFFFFFF)) } else { (hex(0x8FB6CF), hex(0xF1DDBB)) };
    let layers: [(f32, f32, f32, u32, u32); 5] = [(0.50, 0.05, 2.1, 0x9DB2B4, 0x27324A), (0.57, 0.06, 3.7, 0x86A08A, 0x202B3C), (0.66, 0.05, 5.3, 0x6F9070, 0x1B2632), (0.76, 0.04, 8.9, 0x5E8259, 0x17212A), (0.88, 0.03, 13.0, 0x4F7350, 0x121A22)];
    for y in 0..h { for x in 0..w {
        let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
        let mut c = mixc(sky_top, sky_low, (v / 0.6).min(1.0).powf(1.3));
        let (sx, sy) = (0.72, 0.3); let d = ((u - sx) * w as f32 / h as f32).hypot(v - sy);
        if night { if d < 0.035 { c = hex(0xE8E6DA); } else if hash(x as i32 / 3, y as i32 / 3) > 0.9985 && v < 0.5 { c = hex(0xC9D2E8); } } else { c = mixc(c, hex(0xFFF3D6), (1.0 - d / 0.25).clamp(0.0, 1.0).powi(2) * 0.8); if d < 0.03 { c = hex(0xFFF8E7); } }
        for (base, amp, f, day, dark) in layers {
            let ridge = base + amp * ((u * f * 3.1 + f).sin() * 0.6 + (u * f * 7.3 + 1.7 * f).sin() * 0.25 + (u * f * 17.0).sin() * 0.08);
            if v > ridge { let n = (hash(x as i32 / 6, y as i32 / 6) - 0.5) * 0.035; let k = hex(if night { dark } else { day }); c = [k[0] + n, k[1] + n, k[2] + n]; if bright { c = mixc(c, [1.0; 3], 0.55); } }
        }
        // A pond and a few blocky trees for some high-contrast detail under the glass.
        if (u - 0.33).abs() < 0.11 && (v - 0.8).abs() < 0.022 { c = if night { hex(0x24304A) } else { hex(0x9FC3CF) }; }
        for (tx, ty, s) in [(0.14, 0.7, 0.05), (0.2, 0.73, 0.035), (0.86, 0.69, 0.055), (0.6, 0.74, 0.03)] { let (dx, dy) = ((u - tx) * w as f32 / h as f32, v - ty); if dx.abs() < s * 0.5 && dy < 0.0 && dy > -s * 1.4 { c = if night { hex(0x101820) } else { hex(0x3E6247) }; }
        if dx.abs() < s * 0.09 && (0.0..s * 0.5).contains(&dy) { c = if night { hex(0x0C1016) } else { hex(0x5A4A3A) }; } }
        px[y * w + x] = c;
    } }
    Fb { w, h, px }
}
/// Quarter-resolution blur with luminance held under 0.45, as the material spec asks.
fn blurred(src: &Fb) -> Fb {
    let (w, h) = (src.w / 4, src.h / 4); let mut a = vec![[0.0f32; 3]; w * h];
    for y in 0..h { for x in 0..w { let mut s = [0.0; 3]; for j in 0..4 { for i in 0..4 { let p = src.px[(y * 4 + j) * src.w + x * 4 + i]; for k in 0..3 { s[k] += p[k] / 16.0; } } } a[y * w + x] = s; } }
    let r = (w / 48).max(4) as i32;
    for _ in 0..3 {
        let mut b = a.clone();
        for y in 0..h { for x in 0..w { let mut s = [0.0; 3]; for i in -r..=r { let p = a[y * w + (x as i32 + i).clamp(0, w as i32 - 1) as usize]; for k in 0..3 { s[k] += p[k]; } } for k in 0..3 { b[y * w + x][k] = s[k] / (2 * r + 1) as f32; } } }
        for y in 0..h { for x in 0..w { let mut s = [0.0; 3]; for i in -r..=r { let p = b[(y as i32 + i).clamp(0, h as i32 - 1) as usize * w + x]; for k in 0..3 { s[k] += p[k]; } } for k in 0..3 { a[y * w + x][k] = s[k] / (2 * r + 1) as f32; } } }
    }
    for p in &mut a { let l = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]; if l > 0.45 { let k = 0.45 / l; for c in p.iter_mut() { *c *= k; } } }
    Fb { w, h, px: a }
}
fn sd_round(px: f32, py: f32, r: Rect, rad: f32) -> f32 {
    let (hx, hy) = (r.w * 0.5, r.h * 0.5); let rad = rad.min(hx).min(hy); let (dx, dy) = ((px - r.x - hx).abs() - hx + rad, (py - r.y - hy).abs() - hy + rad);
    dx.max(dy).min(0.0) + dx.max(0.0).hypot(dy.max(0.0)) - rad
}
fn over(d: &mut [f32; 3], c: [u8; 4], cov: f32) { let a = c[3] as f32 / 255.0 * cov; if a <= 0.0 { return; } for k in 0..3 { d[k] = lerp(d[k], c[k] as f32 / 255.0, a); } }
fn overf(d: &mut [f32; 3], c: [f32; 3], a: f32) { if a <= 0.0 { return; } for k in 0..3 { d[k] = lerp(d[k], c[k], a.min(1.0)); } }

fn raster(fb: &mut Fb, blur: &Fb, list: &DrawList, atlas: &[u8], reg: &Registry) {
    let s = list.scale; let (w, h) = (fb.w as f32, fb.h as f32);
    let sc = |r: Rect| Rect::new(r.x * s, r.y * s, r.w * s, r.h * s);
    let bounds = |r: Rect, clip: Rect, grow: f32| -> (usize, usize, usize, usize) { let c = sc(clip); let x0 = (r.x - grow).max(c.x).max(0.0).floor(); let y0 = (r.y - grow).max(c.y).max(0.0).floor(); let x1 = (r.right() + grow).min(c.right()).min(w).ceil(); let y1 = (r.bottom() + grow).min(c.bottom()).min(h).ceil(); (x0 as usize, y0 as usize, x1.max(x0) as usize, y1.max(y0) as usize) };
    for d in &list.items {
        match d {
            Draw::Box { r, radius, fill, fill2, border, border_w, clip } => {
                let r = sc(*r); let rad = radius * s; let bw = border_w * s; let (x0, y0, x1, y1) = bounds(r, *clip, 1.0);
                for y in y0..y1 { for x in x0..x1 {
                    let dist = sd_round(x as f32 + 0.5, y as f32 + 0.5, r, rad); let outer = (0.5 - dist).clamp(0.0, 1.0); if outer <= 0.0 { continue; }
                    let inner = if border[3] > 0 && bw > 0.0 { (0.5 - (dist + bw)).clamp(0.0, 1.0) } else { outer };
                    let t = ((y as f32 + 0.5 - r.y) / r.h.max(1.0)).clamp(0.0, 1.0); let f = [lerp(fill[0] as f32, fill2[0] as f32, t) as u8, lerp(fill[1] as f32, fill2[1] as f32, t) as u8, lerp(fill[2] as f32, fill2[2] as f32, t) as u8, lerp(fill[3] as f32, fill2[3] as f32, t) as u8];
                    let p = &mut fb.px[y * fb.w + x]; over(p, f, inner); over(p, *border, outer - inner);
                } }
            }
            Draw::Shadow { r, radius, blur: b, color, clip } => {
                let r = sc(*r); let b = (b * s).max(0.5); let (x0, y0, x1, y1) = bounds(r, *clip, b * 2.0);
                for y in y0..y1 { for x in x0..x1 { let dist = sd_round(x as f32 + 0.5, y as f32 + 0.5, r, radius * s); let t = (0.5 - dist / (2.0 * b)).clamp(0.0, 1.0); over(&mut fb.px[y * fb.w + x], *color, t * t * (3.0 - 2.0 * t)); } }
            }
            Draw::Glass { r, radius, tint, clip } => {
                let r = sc(*r); let (x0, y0, x1, y1) = bounds(r, *clip, 1.0);
                for y in y0..y1 { for x in x0..x1 {
                    let cov = (0.5 - sd_round(x as f32 + 0.5, y as f32 + 0.5, r, radius * s)).clamp(0.0, 1.0); if cov <= 0.0 { continue; }
                    let (bx, by) = ((x as f32 / 4.0 - 0.5).clamp(0.0, blur.w as f32 - 1.001), (y as f32 / 4.0 - 0.5).clamp(0.0, blur.h as f32 - 1.001)); let (ix, iy, fx, fy) = (bx as usize, by as usize, bx.fract(), by.fract());
                    let g = |i: usize, j: usize| blur.px[(iy + j).min(blur.h - 1) * blur.w + (ix + i).min(blur.w - 1)];
                    let mut c = mixc(mixc(g(0, 0), g(1, 0), fx), mixc(g(0, 1), g(1, 1), fx), fy); over(&mut c, *tint, 1.0);
                    overf(&mut fb.px[y * fb.w + x], c, cov * (tint[3] as f32 / 255.0).max(0.02).powf(0.0));
                } }
            }
            Draw::Glyph { r, uv, color, clip } => {
                let r = sc(*r); let (x0, y0, x1, y1) = bounds(r, *clip, 0.0); let (kx, ky) = (uv[2] as f32 / r.w.max(0.01), uv[3] as f32 / r.h.max(0.01));
                for y in y0..y1 { for x in x0..x1 {
                    let (u, v) = ((x as f32 + 0.5 - r.x) * kx - 0.5, (y as f32 + 0.5 - r.y) * ky - 0.5); if u < -0.5 || v < -0.5 || u > uv[2] as f32 - 0.5 || v > uv[3] as f32 - 0.5 { continue; }
                    let (ix, iy) = (u.floor(), v.floor()); let (fx, fy) = (u - ix, v - iy);
                    let t = |i: f32, j: f32| -> f32 { let (a, b) = (ix + i, iy + j); if a < 0.0 || b < 0.0 || a >= uv[2] as f32 || b >= uv[3] as f32 { 0.0 } else { atlas[(uv[1] as usize + b as usize) * ATLAS + uv[0] as usize + a as usize] as f32 / 255.0 } };
                    let cov = lerp(lerp(t(0.0, 0.0), t(1.0, 0.0), fx), lerp(t(0.0, 1.0), t(1.0, 1.0), fx), fy); over(&mut fb.px[y * fb.w + x], *color, cov);
                } }
            }
            Draw::Icon { r, thing, dim, clip } => {
                let r = sc(*r); let (x0, y0, x1, y1) = bounds(r, *clip, 0.0); let look = reg.look(*thing); let (base, acc) = (hex(look.base), hex(look.accent)); let top = if look.top != 0 { hex(look.top) } else { mixc(base, [1.0; 3], 0.18) };
                let a = if *dim { 0.35 } else { 1.0 };
                for y in y0..y1 { for x in x0..x1 {
                    let (u, v) = ((x as f32 + 0.5 - r.x) / r.w * 2.0 - 1.0, (y as f32 + 0.5 - r.y) / r.h * 2.0 - 1.0); let aa = 2.0 / r.w.max(1.0);
                    let (col, cov) = match thing.kind {
                        ThingKind::Block => { // a small cube seen from above the corner
                            let ax = u.abs(); let inside = v > -0.92 + ax * 0.5 && v < 0.92 - ax * 0.5 && ax < 0.84;
                            let topf = v < -0.08 - ax * 0.5 + 0.0 + 0.0 || v < 0.0 - ax * 0.5 + 0.0; let c = if topf && v < -0.02 - ax * 0.5 + 0.5 * 0.0 { top } else if u < 0.0 { base } else { mixc(base, acc, 0.55) };
                            let n = (hash((u * 6.0).floor() as i32 + thing.key.as_str().len() as i32, (v * 6.0).floor() as i32) - 0.5) * 0.05 * look.contrast as f32 / 50.0; ([c[0] + n, c[1] + n, c[2] + n], if inside { 1.0 } else { 0.0 })
                        }
                        ThingKind::Creature => { let body = ((u / 0.78).powi(2) + ((v - 0.2) / 0.5).powi(2)).sqrt(); let head = ((u + 0.45) / 0.36).hypot((v + 0.3) / 0.36); let eye = (u + 0.56).hypot(v + 0.36) < 0.07; (if eye { [0.08; 3] } else if head < 1.0 { mixc(base, acc, 0.3) } else { base }, ((1.0 - body.min(head)) / aa).clamp(0.0, 1.0)) }
                        ThingKind::Spell => { let d = (u.abs().powf(0.6) + v.abs().powf(0.6)).powf(1.0 / 0.6); (base, ((0.85 - d) / aa).clamp(0.0, 1.0)) }
                        _ => { // items: a tilted rounded bar with a darker grip, enough to read as "a thing"
                            let k = std::f32::consts::FRAC_1_SQRT_2; let (p, q) = ((u + v) * k, (u - v) * k); let d = (p.abs() - 0.78).max(0.0).hypot((q.abs() - 0.02).max(0.0)) - 0.2; let round = u.hypot(v) - 0.62; let tool = thing.key.as_str().len() % 2 == 0;
                            if tool { (if p > 0.25 { acc } else { base }, ((-d) / aa).clamp(0.0, 1.0)) } else { (mixc(base, acc, ((u - v) * 0.5 + 0.5).clamp(0.0, 1.0) * 0.6), ((-round) / aa).clamp(0.0, 1.0)) }
                        }
                    };
                    overf(&mut fb.px[y * fb.w + x], col, cov * a);
                } }
            }
            Draw::Image { r, id, radius, clip } => {
                let r = sc(*r); let (x0, y0, x1, y1) = bounds(r, *clip, 1.0);
                for y in y0..y1 { for x in x0..x1 { let cov = (0.5 - sd_round(x as f32 + 0.5, y as f32 + 0.5, r, radius * s)).clamp(0.0, 1.0); let v = (y as f32 - r.y) / r.h; let u = (x as f32 - r.x) / r.w;
                    let hill = 0.6 + 0.08 * ((u * 7.0 + *id as f32).sin()); let c = if v > hill { hex(0x6F9070) } else { mixc(hex(0x8FB6CF), hex(0xF1DDBB), v / hill) }; overf(&mut fb.px[y * fb.w + x], c, cov); } }
            }
            Draw::Person { r, look, clip, .. } => {
                let r = sc(*r); let (x0, y0, x1, y1) = bounds(r, *clip, 0.0); let (cx, sx) = (r.x + r.w * 0.5, r.h.min(r.w * 2.0));
                for y in y0..y1 { for x in x0..x1 { let (u, v) = ((x as f32 + 0.5 - cx) / sx, (y as f32 + 0.5 - (r.y + r.h * 0.5)) / sx);
                    let head = u.hypot(v + 0.27) - 0.085; let torso = sd_round(u, v, Rect::new(-0.11, -0.17, 0.22, 0.27), 0.05); let legs = sd_round(u, v, Rect::new(-0.09, 0.1, 0.18, 0.26), 0.04); let hair = u.hypot(v + 0.3) - 0.09;
                    let aa = 1.0 / sx; let p = &mut fb.px[y * fb.w + x];
                    overf(p, hex(look.bottom), (-legs / aa).clamp(0.0, 1.0)); overf(p, hex(look.top), (-torso / aa).clamp(0.0, 1.0)); if v < -0.3 { overf(p, hex(look.hair), (-hair / aa).clamp(0.0, 1.0)); } overf(p, hex(look.skin), (-head / aa).clamp(0.0, 1.0)); } }
            }
        }
    }
}
fn save(path: &str, fb: &Fb) {
    let mut out = Vec::with_capacity(fb.w * fb.h * 3); for p in &fb.px { for c in p { out.push((c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8); } }
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), fb.w as u32, fb.h as u32); e.set_color(png::ColorType::Rgb); e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&out).unwrap();
}

use ws_ui::demo::world;

#[derive(Clone, Default)] struct Step { mouse: [f32; 2], click: bool, right: bool, shift: bool, text: &'static str, keys: Vec<UiKey>, frames: u32 }
fn at(x: f32, y: f32) -> Step { Step { mouse: [x, y], frames: 1, ..Default::default() } }
fn click(x: f32, y: f32) -> Step { Step { mouse: [x, y], click: true, frames: 1, ..Default::default() } }
fn key(k: UiKey) -> Step { Step { mouse: [-10.0, -10.0], keys: vec![k], frames: 1, ..Default::default() } }
fn typed(t: &'static str) -> Step { Step { mouse: [-10.0, -10.0], text: t, frames: 1, ..Default::default() } }
fn wait(n: u32) -> Step { Step { mouse: [-10.0, -10.0], frames: n, ..Default::default() } }

struct Scene { name: &'static str, night: bool, bright: bool, setup: Box<dyn Fn(&mut GameUi, &mut HudView, &mut Snapshot, &mut AppSettings)>, steps: Vec<Step> }

fn main() {
    let args: Vec<String> = std::env::args().collect(); let out = args.get(1).cloned().unwrap_or_else(|| "shots".into()); let scale: f32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1.0); let only = args.get(3).cloned();
    std::fs::create_dir_all(&out).unwrap();
    let reg = Arc::new(ws_content::content().registry.clone());
    let banner = |g: &mut GameUi| g.event(&RenderEvent::Toast { title: "Wolves hunt at night".into(), text: "because you killed 9 wolves in the paleleaf wood".into(), icon: Sym::new("deed"), entry: EntryId(15) });
    let sc = |name: &'static str, setup: Box<dyn Fn(&mut GameUi, &mut HudView, &mut Snapshot, &mut AppSettings)>, steps: Vec<Step>| Scene { name, night: false, bright: false, setup, steps };
    let open = |o: Overlay| -> Box<dyn Fn(&mut GameUi, &mut HudView, &mut Snapshot, &mut AppSettings)> { Box::new(move |g, _, _, _| g.open(o)) };
    // Bag slot i sits at (524 + (i % 9) * 52, 372 + (i / 9) * 52) on the 1280 x 720 canvas.
    let mut scenes = vec![
        sc("01_hud", Box::new(|g, h, _, _| { h.talk = None; g.event(&RenderEvent::Toast { title: "Picked up".into(), text: "3 paleleaf logs".into(), icon: Sym::NONE, entry: EntryId(0) }); g.event(&RenderEvent::Toast { title: "The fenhens no longer scatter".into(), text: String::new(), icon: Sym::new("deed"), entry: EntryId(0) }); g.event(&RenderEvent::Forming { at: Vec3::ZERO, size: 1.0, kind: ThingKind::Creature, ticks: 400, color: 0 }); g.set_view(0.8, 0.0); }), vec![wait(40)]),
        Scene { name: "02_hud_law_night", night: true, bright: false, setup: Box::new(move |g, h, s, a| { h.talk = None; h.hint.clear(); h.target_name = "Wolf".into(); h.target_note = "hunts at night, unafraid".into(); h.breath = Some(180); s.sky.time = 0.71; s.sky.weather = WeatherKind::Rain; a.captions = true; banner(g); g.event(&RenderEvent::Bubble { who: EntityId(40), text: "Maren: Then I will bake tonight.".into(), mood: Mood::Joy }); g.event(&RenderEvent::Sound { at: Vec3::new(200.0, 97.0, -40.0), sound: Sym::new("howl"), gain: 1.0, pitch: 1.0 }); g.set_view(3.6, 0.0); }), steps: vec![wait(50)] },
        Scene { name: "03_hud_bright", night: false, bright: true, setup: Box::new(move |g, h, _, _| { h.talk = None; banner(g); let mut s = (*h.settings).clone(); s.rules.show_coordinates = true; h.settings = Arc::new(s); g.set_view(5.1, 0.0); }), steps: vec![wait(50)] },
        sc("04_pack", open(Overlay::Pack), vec![wait(30), at(548.0, 396.0), at(548.0, 396.0), wait(6)]),
        sc("05_craft", open(Overlay::Craft), vec![wait(30)]),
        sc("06_fuse", open(Overlay::Fuse), vec![wait(20), Step { shift: true, ..click(548.0 + 52.0 * 8.0, 396.0) }, at(548.0, 396.0), Step { shift: true, ..click(548.0 + 52.0 * 2.0, 396.0 + 52.0) }, at(548.0, 396.0), wait(20)]),
        sc("07_describe", open(Overlay::Describe), vec![wait(20), click(700.0, 300.0), at(700.0, 300.0), typed("a glass wolf that glows at night, fears fire and sings when the moon is full"), wait(20)]),
        sc("08_describe_empty", open(Overlay::Describe), vec![wait(30)]),
        sc("09_spells", open(Overlay::Spells), vec![wait(30)]),
        sc("10_spells_compose", open(Overlay::Spells), vec![wait(20), click(670.0, 200.0), at(670.0, 200.0), wait(20)]),
        sc("11_talk", open(Overlay::Talk), vec![wait(30)]),
        sc("12_book", open(Overlay::History), vec![wait(30)]),
        sc("13_book_laws", open(Overlay::History), vec![wait(20), click(376.0, 178.0), at(376.0, 178.0), wait(4), click(400.0, 300.0), at(400.0, 300.0), wait(20)]),
        sc("14_book_forming", open(Overlay::History), vec![wait(20), click(480.0, 178.0), at(480.0, 178.0), wait(20)]),
        sc("15_book_revert", open(Overlay::History), vec![wait(20), click(376.0, 178.0), at(376.0, 178.0), wait(4), click(400.0, 250.0), at(400.0, 250.0), wait(6), click(712.0, 580.0), at(712.0, 580.0), wait(30)]),
        sc("16_map", open(Overlay::Map), vec![wait(30)]),
        sc("17_options", open(Overlay::Options), vec![wait(20), click(200.0, 196.0), at(200.0, 196.0), wait(20)]),
        sc("18_settings", open(Overlay::Settings), vec![wait(30)]),
        sc("19_pause", open(Overlay::Pause), vec![wait(20), key(UiKey::Down), key(UiKey::Down), wait(20)]),
        Scene { name: "20_death", night: true, bright: false, setup: Box::new(|g, _, s, _| { s.player.dead = true; g.open(Overlay::Death); }), steps: vec![wait(30)] },
        sc("21_pack_high_contrast", Box::new(|g, _, _, a| { a.high_contrast = true; a.large_text = true; g.open(Overlay::Pack); }), vec![wait(30)]),
        Scene { name: "22_hud_high_contrast", night: false, bright: true, setup: Box::new(move |g, h, _, a| { h.talk = None; a.high_contrast = true; a.reduce_motion = true; banner(g); }), steps: vec![wait(20)] },
    ];
    scenes.push(Scene { name: "23_widgets", night: false, bright: false, setup: Box::new(|_, _, _, _| {}), steps: vec![wait(20), click(610.0, 331.0), at(610.0, 331.0), wait(20)] });
    let (cw, ch) = (1280.0f32, 720.0f32);
    for scn in scenes {
        if let Some(o) = &only && !scn.name.contains(o.as_str()) { continue; }
        let (mut hud, mut snap) = world(&reg); let mut app = AppSettings { last_world: "Hollow Vale".into(), ..Default::default() };
        let mut ui = Ui::new(); let mut g = GameUi::new(); g.set_registry(reg.clone());
        (scn.setup)(&mut g, &mut hud, &mut snap, &mut app); snap.hud = Arc::new(hud);
        let mut gallery = Gallery::default(); let mut actions = Vec::new(); let t0 = std::time::Instant::now(); let mut frames = 0u32;
        for st in &scn.steps { for f in 0..st.frames.max(1) * if st.click || st.right { 2 } else { 1 } {
            let pressed = (st.click || st.right) && f == 0; let released = (st.click || st.right) && f == 1;
            let input = UiInput { size: [cw, ch], scale, dt: 1.0 / 60.0, mouse: st.mouse, down: [st.click && f == 0, st.right && f == 0, false], pressed: [st.click && pressed, st.right && pressed, false], released: [st.click && released, st.right && released, false], scroll: [0.0; 2], text: if f == 0 { st.text.into() } else { String::new() }, keys: if f == 0 { st.keys.clone() } else { vec![] }, shift: st.shift, cmd: false };
            ui.begin_frame(&input, &A11y::from_settings(&app));
            if scn.name == "23_widgets" { gallery.frame(&mut ui); } else { actions.extend(g.frame(&mut ui, &snap, &app)); }
            ui.end_frame(); frames += 1;
        } }
        let ms = t0.elapsed().as_secs_f64() * 1000.0 / frames as f64;
        let list = ui.draw_list(); let (w, h) = ((cw * list.scale) as usize, (ch * list.scale) as usize);
        let mut fb = backdrop(w, h, scn.night, scn.bright); let bl = blurred(&fb);
        raster(&mut fb, &bl, list, ui.atlas(), &reg);
        save(&format!("{out}/{}.png", scn.name), &fb);
        let glyphs = list.items.iter().filter(|d| matches!(d, Draw::Glyph { .. })).count();
        println!("{:<24} {:>5} draws ({} glyphs)  {:.3} ms/frame  actions: {}", scn.name, list.items.len(), glyphs, ms, actions.iter().filter(|a| !matches!(a, UiAction::Sound(_))).map(|a| format!("{a:?}").chars().take(60).collect::<String>()).collect::<Vec<_>>().join(" | "));
    }
}

/// Every control once, for a look at the kit that Home is built from.
#[derive(Default)] struct Gallery { on: bool, off: bool, v: f32, n: i32, seg: usize, dd: usize, chips: u64, color: u32, name: String, key: String, notes: String, init: bool }
impl Gallery {
    fn frame(&mut self, ui: &mut Ui) {
        if !self.init { *self = Gallery { on: true, off: false, v: 100.0, n: 12, seg: 1, dd: 2, chips: 0b10110, color: 0x54718A, name: "Hollow Vale".into(), key: "sk-ant-123456".into(), notes: "a drowned world where villagers worship lighthouses".into(), init: true }; }
        let th = ui.th; let c = ui.canvas(); ui.fill(c, 0.0, rgba(0x000000, 0.35));
        let r = Rect::new(80.0, 48.0, 1120.0, 624.0); ui.surface(r, 20.0, Material::Thick);
        ui.text(r.x + 24.0, r.y + 14.0, "Controls", TextStyle::Title1, th.ink1); ui.hline(r.x, r.y + 56.0, r.w, th.hairline);
        ui.area(Rect::new(r.x + 32.0, r.y + 64.0, 500.0, 540.0), |ui| {
            ui.section("TOGGLES AND VALUES"); ui.toggle("Seasons", &mut self.on); ui.toggle("Keep your pack when you die", &mut self.off);
            ui.slider("Change speed", &mut self.v, 0.0..=400.0, 5.0, Fmt::Named(&[(0.0, "Still"), (25.0, "Slow"), (75.0, "Normal"), (150.0, "Fast"), (300.0, "Feverish")])); ui.stepper("Villagers", &mut self.n, 0..=64);
            ui.segmented("Mode", &mut self.seg, &["Survival", "Creative", "Peaceful"]); ui.dropdown("Storyteller", &mut self.dd, &["Storyteller", "Gentle", "Trickster", "Tragedian", "Warden"]);
            ui.swatches("Shirt", &mut self.color, &[0x54718A, 0x8A5A54, 0x5E8259, 0xD9A441, 0x4A4640, 0xC9C3B4, 0x7A5A8A], true);
            ui.section("BIOMES"); ui.chips("", &mut self.chips, &["Home valley", "Paleleaf wood", "Pinehold", "Fen", "Dry steppe", "Saltflat", "Highcrag", "Snowfell", "Shore"], 2);
            ui.section("PROGRESS"); ui.progress("Validating chunks", Some(0.62)); ui.progress("Forming", None);
        });
        ui.area(Rect::new(r.x + 580.0, r.y + 64.0, 500.0, 540.0), |ui| {
            ui.section("TEXT"); ui.text_field("name", &mut self.name, "World name", 32, false); ui.text_field("key", &mut self.key, "API key", 64, true); ui.text_area("notes", &mut self.notes, "Describe a world", 400, 3);
            ui.section("BUTTONS"); ui.row(8.0, |ui| { ui.button("Create World", ButtonKind::Primary); ui.button("Cancel", ButtonKind::Normal); ui.button("Reset tab", ButtonKind::Quiet); ui.hold_button("Delete", 1.0, ButtonKind::Danger); ui.icon_button(Icon::Dice, "Shuffle"); });
            ui.row(8.0, |ui| { ui.chip("Day 41", Some(Icon::Sun), false); ui.chip("Survival", None, true); ui.key_hint(Action::Inventory); ui.key_cap("Esc"); });
            ui.section("ROWS"); ui.list_row("r1", Some(Icon::Globe), "Hollow Vale", "Day 41 \u{00B7} 17 laws \u{00B7} 6 h", "Survival"); ui.sidebar_row("Graphics", Some(Icon::Sun), true); ui.sidebar_row("Accessibility", Some(Icon::Eye), false);
            ui.section("PROPERTIES"); ui.prop_bars(&[(Prop::Flammable, 80), (Prop::Fearful, 55), (Prop::Glow, 30)]);
        });
        ui.put(Rect::new(r.x + 860.0, r.y + 420.0, 208.0, 173.0)).card("card", Some(7), "Hollow Vale", "Day 41 \u{00B7} 17 laws \u{00B7} 6 h", true);
    }
}
