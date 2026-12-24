//! Renders every menu screen to PNG with a small CPU painter, so the menus can be looked at without a GPU.
//! Usage: cargo run --release -p ws-ui --example home_shots -- <out dir> [scene ...]
use ws_types::*;
use ws_ui::home::*;
use ws_ui::*;

struct Img { w: usize, h: usize, px: Vec<[f32; 3]> }
impl Img {
    fn blend(&mut self, x: usize, y: usize, c: [u8; 4], cov: f32) {
        let a = c[3] as f32 / 255.0 * cov; if a <= 0.0 { return; }
        let p = &mut self.px[y * self.w + x];
        for i in 0..3 { p[i] += (c[i] as f32 / 255.0 - p[i]) * a; }
    }
}
fn sd_round(px: f32, py: f32, r: Rect, rad: f32) -> f32 {
    let rad = rad.min(r.w * 0.5).min(r.h * 0.5);
    let (cx, cy) = (r.x + r.w * 0.5, r.y + r.h * 0.5);
    let (qx, qy) = ((px - cx).abs() - r.w * 0.5 + rad, (py - cy).abs() - r.h * 0.5 + rad);
    qx.max(qy).min(0.0) + (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() - rad
}
fn span(r: Rect, clip: Rect, s: f32, img: &Img, grow: f32) -> (usize, usize, usize, usize) {
    let c = Rect::new(clip.x * s, clip.y * s, clip.w * s, clip.h * s);
    let x0 = (r.x - grow).max(c.x).max(0.0).floor() as usize; let y0 = (r.y - grow).max(c.y).max(0.0).floor() as usize;
    let x1 = ((r.right() + grow).min(c.right()).ceil().max(0.0) as usize).min(img.w); let y1 = ((r.bottom() + grow).min(c.bottom()).ceil().max(0.0) as usize).min(img.h);
    (x0, y0, x1, y1)
}
fn boxed(img: &mut Img, r: Rect, rad: f32, fill: [u8; 4], fill2: [u8; 4], border: [u8; 4], bw: f32, clip: Rect, s: f32) {
    let (x0, y0, x1, y1) = span(r, clip, s, img, 1.0);
    for y in y0..y1 { for x in x0..x1 {
        let d = sd_round(x as f32 + 0.5, y as f32 + 0.5, r, rad);
        let cov = (0.5 - d).clamp(0.0, 1.0); if cov <= 0.0 { continue; }
        let t = ((y as f32 - r.y) / r.h.max(1.0)).clamp(0.0, 1.0);
        let f = [0, 1, 2, 3].map(|i| (fill[i] as f32 + (fill2[i] as f32 - fill[i] as f32) * t) as u8);
        if bw > 0.0 && border[3] > 0 { let inner = (0.5 - (d + bw)).clamp(0.0, 1.0); img.blend(x, y, f, inner); img.blend(x, y, border, cov - inner); } else { img.blend(x, y, f, cov); }
    } }
}
fn backdrop(w: usize, h: usize) -> Img {
    // A stand-in for the live valley: dusk sky, far ridge, near hill, water.
    let mut px = vec![[0.0; 3]; w * h];
    for y in 0..h { for x in 0..w {
        let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
        let sky = [0.62 - 0.25 * v, 0.66 - 0.12 * v, 0.72 + 0.02 * v];
        let ridge = 0.46 + 0.05 * (u * 9.0).sin() + 0.03 * (u * 23.0 + 1.0).sin();
        let hill = 0.62 + 0.08 * (u * 4.0 + 2.0).sin() + 0.02 * (u * 31.0).sin();
        let mut c = sky;
        if (u - 0.72).powi(2) + (v - 0.22).powi(2) * 3.0 < 0.0016 { c = [0.98, 0.9, 0.7]; }
        if v > ridge { c = [0.42, 0.5, 0.52]; }
        if v > hill { let n = ((x * 7 + y * 13) % 17) as f32 / 17.0 * 0.03; c = [0.36 + n, 0.47 + n, 0.33]; }
        if v > 0.86 { c = [0.3, 0.42, 0.5]; }
        px[y * w + x] = c;
    } }
    Img { w, h, px }
}
fn glass(img: &mut Img, r: Rect, rad: f32, tint: [u8; 4], clip: Rect, s: f32) {
    let (x0, y0, x1, y1) = span(r, clip, s, img, 0.0); if x1 <= x0 || y1 <= y0 { return; }
    let (bw, bh) = (x1 - x0, y1 - y0); let k = (20.0 * s) as usize;
    let mut buf: Vec<[f32; 3]> = (0..bw * bh).map(|i| img.px[(y0 + i / bw) * img.w + x0 + i % bw]).collect();
    for pass in 0..4 { let horiz = pass % 2 == 0; let (n, m) = if horiz { (bw, bh) } else { (bh, bw) };
        let mut out = buf.clone();
        for j in 0..m { let at = |i: usize| if horiz { j * bw + i } else { i * bw + j }; let mut acc = [0.0f32; 3]; let mut cnt = 0.0;
            for i in 0..n.min(k) { for c in 0..3 { acc[c] += buf[at(i)][c]; } cnt += 1.0; }
            for i in 0..n { if i + k < n { for c in 0..3 { acc[c] += buf[at(i + k)][c]; } cnt += 1.0; }
                if i > k { for c in 0..3 { acc[c] -= buf[at(i - k - 1)][c]; } cnt -= 1.0; } out[at(i)] = [acc[0] / cnt, acc[1] / cnt, acc[2] / cnt]; } }
        buf = out; }
    for y in y0..y1 { for x in x0..x1 {
        let cov = (0.5 - sd_round(x as f32 + 0.5, y as f32 + 0.5, r, rad)).clamp(0.0, 1.0); if cov <= 0.0 { continue; }
        let mut b = buf[(y - y0) * bw + x - x0]; let l = 0.2126 * b[0] + 0.7152 * b[1] + 0.0722 * b[2]; if l > 0.45 { for c in &mut b { *c *= 0.45 / l; } }
        let a = tint[3] as f32 / 255.0; let p = &mut img.px[y * img.w + x];
        for c in 0..3 { let v = b[c] + (tint[c] as f32 / 255.0 - b[c]) * a; p[c] += (v - p[c]) * cov; }
    } }
}
fn hex(c: u32, a: u8) -> [u8; 4] { [(c >> 16) as u8, (c >> 8) as u8, c as u8, a] }

fn paint(list: &DrawList, atlas: &[u8], w: usize, h: usize) -> Img {
    let mut img = backdrop(w, h); let s = list.scale;
    let sc = |r: Rect| Rect::new(r.x * s, r.y * s, r.w * s, r.h * s);
    for d in &list.items { match d {
        Draw::Box { r, radius, fill, fill2, border, border_w, clip } => boxed(&mut img, sc(*r), radius * s, *fill, *fill2, *border, border_w * s, *clip, s),
        Draw::Shadow { r, radius, blur, color, clip } => { let (r, b) = (sc(*r), (blur * s).max(1.0)); let (x0, y0, x1, y1) = span(r, *clip, s, &img, b * 2.0);
            for y in y0..y1 { for x in x0..x1 { let d = sd_round(x as f32 + 0.5, y as f32 + 0.5, r, radius * s); let t = (1.0 - (d + b) / (2.0 * b)).clamp(0.0, 1.0); img.blend(x, y, *color, t * t * (3.0 - 2.0 * t)); } } }
        Draw::Glass { r, radius, tint, clip } => glass(&mut img, sc(*r), radius * s, *tint, *clip, s),
        Draw::Glyph { r, uv, color, clip } => { let r = sc(*r); let (x0, y0, x1, y1) = span(r, *clip, s, &img, 0.0);
            for y in y0..y1 { for x in x0..x1 { let (u, v) = (((x as f32 + 0.5 - r.x) / r.w * uv[2] as f32) as usize, ((y as f32 + 0.5 - r.y) / r.h * uv[3] as f32) as usize);
                if u < uv[2] as usize && v < uv[3] as usize { let a = atlas[(uv[1] as usize + v) * ATLAS + uv[0] as usize + u]; img.blend(x, y, *color, a as f32 / 255.0); } } } }
        Draw::Icon { r, thing, dim, clip } => { let r = sc(*r); let hsh = thing.key.stable_hash(); let base = [0x7E9A5B, 0x8E6B4A, 0x5C8FA3, 0xB58E5E, 0x8F8A80, 0x9B5C6E, 0xD9A441][(hsh % 7) as usize]; let a = if *dim { 110 } else { 255 };
            let b = r.inset(r.w * 0.14); let rad = if thing.kind == ThingKind::Block { r.w * 0.12 } else { r.w * 0.36 };
            boxed(&mut img, b, rad, hex(base, a), hex(base, a), [0, 0, 0, 40], 1.0, *clip, s);
            let top = Rect::new(b.x, b.y, b.w, b.h * 0.34); boxed(&mut img, top, rad, [255, 255, 255, 46], [255, 255, 255, 0], [0; 4], 0.0, *clip, s); }
        Draw::Image { r, id, radius, clip } => { let r = sc(*r); let (x0, y0, x1, y1) = span(r, *clip, s, &img, 0.0); let hue = (*id % 5) as usize;
            let sky = [[0.6, 0.68, 0.76], [0.84, 0.66, 0.5], [0.42, 0.5, 0.64], [0.7, 0.76, 0.7], [0.5, 0.42, 0.5]][hue]; let land = [[0.36, 0.48, 0.34], [0.5, 0.42, 0.3], [0.28, 0.4, 0.42], [0.46, 0.56, 0.36], [0.34, 0.3, 0.36]][hue];
            for y in y0..y1 { for x in x0..x1 { let cov = (0.5 - sd_round(x as f32 + 0.5, y as f32 + 0.5, r, radius * s)).clamp(0.0, 1.0); if cov <= 0.0 { continue; }
                let (u, v) = ((x as f32 - r.x) / r.w, (y as f32 - r.y) / r.h); let hill = 0.55 + 0.12 * (u * 5.0 + *id as f32 % 6.0).sin() + 0.04 * (u * 17.0).sin();
                let c = if v > hill { land } else { [sky[0] - 0.1 * v, sky[1] - 0.06 * v, sky[2]] }; img.blend(x, y, [(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 255], cov); } } }
        Draw::Person { r, look, clip, .. } => { let r = sc(*r); let (cx, hgt) = (r.x + r.w * 0.5, r.h * 0.62 * look.height_pct as f32 / 100.0); let wd = hgt * 0.26 * look.build_pct as f32 / 100.0; let y0 = r.y + (r.h - hgt) * 0.55;
            let part = |img: &mut Img, x: f32, y: f32, w: f32, h: f32, rad: f32, c: u32| boxed(img, Rect::new(x, y, w, h), rad, hex(c, 255), hex(c, 255), [0; 4], 0.0, *clip, s);
            let head = hgt * 0.2; boxed(&mut img, Rect::new(cx - wd * 1.6, y0 + hgt * 0.97, wd * 3.2, hgt * 0.05), hgt, [0, 0, 0, 70], [0, 0, 0, 70], [0; 4], 0.0, *clip, s);
            part(&mut img, cx - wd * 0.48, y0 + hgt * 0.6, wd * 0.44, hgt * 0.34, wd * 0.12, look.bottom); part(&mut img, cx + wd * 0.04, y0 + hgt * 0.6, wd * 0.44, hgt * 0.34, wd * 0.12, look.bottom);
            part(&mut img, cx - wd * 0.52, y0 + hgt * 0.92, wd * 0.5, hgt * 0.06, wd * 0.1, look.shoes); part(&mut img, cx + wd * 0.02, y0 + hgt * 0.92, wd * 0.5, hgt * 0.06, wd * 0.1, look.shoes);
            part(&mut img, cx - wd * 0.86, y0 + hgt * 0.25, wd * 0.3, hgt * 0.36, wd * 0.14, look.top); part(&mut img, cx + wd * 0.56, y0 + hgt * 0.25, wd * 0.3, hgt * 0.36, wd * 0.14, look.top);
            part(&mut img, cx - wd * 0.56, y0 + hgt * 0.22, wd * 1.12, hgt * 0.42, wd * 0.2, look.top); part(&mut img, cx - wd * 0.56, y0 + hgt * 0.54, wd * 1.12, hgt * 0.04, 2.0, look.accent);
            part(&mut img, cx - head * 0.5, y0, head, head, head * 0.36, look.skin); if look.hair_style > 0 { part(&mut img, cx - head * 0.54, y0 - head * 0.08, head * 1.08, head * 0.42, head * 0.3, look.hair); }
            part(&mut img, cx - head * 0.24, y0 + head * 0.5, head * 0.1, head * 0.12, 2.0, look.eyes); part(&mut img, cx + head * 0.14, y0 + head * 0.5, head * 0.1, head * 0.12, 2.0, look.eyes); }
        // The valley materials are painted by the lead's reference rasteriser; this stand-in only knows the v1 primitives.
        _ => {}
    } }
    img
}
fn save(img: &Img, path: &std::path::Path) {
    let bytes: Vec<u8> = img.px.iter().flat_map(|p| [(p[0].clamp(0.0, 1.0) * 255.0) as u8, (p[1].clamp(0.0, 1.0) * 255.0) as u8, (p[2].clamp(0.0, 1.0) * 255.0) as u8]).collect();
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), img.w as u32, img.h as u32); e.set_color(png::ColorType::Rgb); e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&bytes).unwrap();
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(args.next().unwrap_or_else(|| "shots".into()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut want: Vec<String> = args.collect();
    let plain = want.iter().any(|w| w == "--plain"); want.retain(|w| w != "--plain");
    let mut scenes: Vec<String> = ["home", "home_empty", "new", "new_truth", "new_describe", "worlds", "worlds_delete", "import", "import_busy", "import_done", "import_failed", "creations", "creations_delete"].iter().map(|s| s.to_string()).collect();
    for i in 0..5 { scenes.push(format!("new_adv:{i}")); scenes.push(format!("player:{i}")); }
    for i in 0..7 { scenes.push(format!("settings:{i}")); }
    scenes.push("settings_key:5".into());
    for size in [[1280usize, 720usize], [1920, 1080]] {
        for scene in scenes.iter().filter(|s| want.is_empty() || want.iter().any(|w| s.starts_with(w.as_str()))) {
            let (mut ui, mut home, mut data, mut app) = (Ui::new(), HomeUi::with_entropy(11), demo_data(), AppSettings::default());
            home.plain = plain;
            app.last_world = "hollow-vale".into(); app.profile.name = "Vesper".into();
            let step = |n: &str, st: StepState, why: &str| (n.to_string(), st, why.to_string());
            let mut stage = scene.as_str();
            match scene.as_str() {
                "home_empty" => { data.worlds.clear(); data.ai_in_use = AiProvider::Off; }
                "import_busy" => { stage = "import"; data.import = ImportView { file: "salt-reach.world".into(), steps: vec![step("Read header", StepState::Ok, ""), step("Check size limits", StepState::Ok, ""), step("Decompress", StepState::Working, ""), step("Validate laws and content", StepState::Pending, ""), step("Validate chunks", StepState::Pending, ""), step("Build thumbnail", StepState::Pending, "")], ..Default::default() }; }
                "import_done" => { stage = "import"; data.import = ImportView { file: "salt-reach.world".into(), steps: ["Read header", "Check size limits", "Decompress", "Validate laws and content", "Validate chunks", "Build thumbnail"].iter().map(|n| step(n, StepState::Ok, "")).collect(), world: "salt-reach".into(), warnings: vec!["3 laws were clamped to this version's limits".into()] }; }
                "import_failed" => { stage = "import"; data.import = ImportView { file: "huge.world".into(), steps: vec![step("Read header", StepState::Ok, ""), step("Check size limits", StepState::Failed, "History is larger than the 8 MB limit"), step("Decompress", StepState::Pending, "")], ..Default::default() }; }
                "settings_key:5" => { stage = "settings:5"; app.ai_provider = AiProvider::ApiKey; }
                "settings:2" => { data.bindings[4].1 = "W".into(); data.listening = Some(Action::Sprint); }
                _ => {}
            }
            home.stage(stage);
            let mouse = if scene == "home" { [200.0, 372.0] } else { [-99.0, -99.0] };
            let k = ui_scale_for([size[0] as f32, size[1] as f32], 1.0);
            let input = UiInput { size: [size[0] as f32, size[1] as f32], scale: 1.0, dt: 1.0 / 60.0, mouse: [mouse[0] * k, mouse[1] * k], ..Default::default() };
            for _ in 0..90 { ui.begin_frame(&input, &A11y::from_settings(&app)); home.frame(&mut ui, &data, &mut app); ui.end_frame(); }
            ui.begin_frame(&input, &A11y::from_settings(&app)); home.frame(&mut ui, &data, &mut app);
            let out = ui.end_frame();
            let img = paint(out.draw, out.atlas, size[0], size[1]);
            let name = format!("{}_{}.png", scene.replace(':', ""), size[1]);
            save(&img, &dir.join(&name)); println!("{name}: {} items", out.draw.items.len());
        }
    }
}
