//! Renders every menu screen to PNG with the reference rasteriser (`ws_ui::soft`), so the menus can be looked at without a GPU.
//! Usage: cargo run --release -p ws-ui --example home_shots -- <out dir> [scene ...]
use ws_types::*;
use ws_ui::home::*;
use ws_ui::*;

use ws_ui::soft::{self, Canvas};

/// A stand-in for the live valley behind the menus: evening sky, far ridge, near hill, water.
fn backdrop(w: usize, h: usize) -> Canvas {
    let mut px = vec![[0.0; 3]; w * h];
    for y in 0..h { for x in 0..w {
        let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
        let n = (soft::fbm(u * 5.0, v * 5.0, 3) - 0.5) * 0.04;
        let mut c = [0.66 - 0.2 * v + n, 0.7 - 0.1 * v + n, 0.74 + 0.02 * v];
        let d = ((u - 0.72) * w as f32 / h as f32).hypot(v - 0.24);
        let glow = (1.0 - d / 0.3).clamp(0.0, 1.0).powi(2) * 0.5; c = [c[0] + glow * 0.3, c[1] + glow * 0.24, c[2] + glow * 0.1];
        if d < 0.03 { c = [1.0, 0.95, 0.82]; }
        let ridge = 0.5 + 0.05 * (u * 9.0).sin() + 0.03 * (u * 23.0 + 1.0).sin();
        let hill = 0.64 + 0.07 * (u * 4.0 + 2.0).sin() + 0.02 * (u * 31.0).sin();
        if v > ridge { c = [0.5 + n, 0.58 + n, 0.58]; }
        if v > hill { let g = (soft::fbm(u * 60.0, v * 40.0, 9) - 0.5) * 0.06; c = [0.4 + g, 0.5 + g, 0.34 + g * 0.5]; }
        if v > 0.88 { c = [0.34, 0.46, 0.52]; }
        px[y * w + x] = c;
    } }
    Canvas { w, h, px }
}
fn save(img: &Canvas, path: &std::path::Path) {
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
            if plain { ui.set_style(UiStyle::Plain); }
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
            let mut img = backdrop(size[0], size[1]); let blur = soft::blurred(&img);
            soft::render(&mut img, &blur, out.draw, out.atlas, &ws_content::content().registry);
            let name = format!("{}_{}.png", scene.replace(':', ""), size[1]);
            save(&img, &dir.join(&name)); println!("{name}: {} items", out.draw.items.len());
        }
    }
}
