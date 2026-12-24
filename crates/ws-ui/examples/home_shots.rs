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

/// A bot script (docs/build/app.md) that opens every menu screen and every tab in the real game and takes a picture of each.
/// Positions come from the same layout code the menus use, so it stays right when they move.
fn bot_script(w: f32, h: f32) -> String {
    use std::fmt::Write;
    use ws_ui::home::craft::{journal_pages, words_rects};
    let k = ui_scale_for([w, h], 1.0);
    let mut ui = Ui::new();
    ui.begin_frame(&UiInput { size: [w, h], scale: 1.0, dt: 0.016, ..Default::default() }, &A11y::default());
    let canvas = ui.canvas();
    let boards = signpost_boards(canvas);
    let o = sheet_rects(canvas, false).outer;
    let (lp, rp) = journal_pages(o);
    let mut s = String::new();
    let click = |s: &mut String, p: [f32; 2], wait: f32, shot: &str| { let _ = writeln!(s, "cursor {:.0} {:.0}\nclick\nwait {wait}", p[0] * k, p[1] * k); if !shot.is_empty() { let _ = writeln!(s, "shot {shot}"); } };
    let _ = writeln!(s, "# every menu screen and tab at {w}x{h}; made by `home_shots --bot {w} {h}`\nsize {w} {h}\nworld home\nwait 6\nshot 00_home");
    // New World: six pages, then the three starts, then typed words.
    click(&mut s, boards[1].center(), 1.2, "10_new_basics");
    let mut cells = [Rect::ZERO; 12];
    let pages = ["Basics", "World", "Nature", "People", "Change", "Rules"];
    let n = words_rects(&mut ui, Rect::new(rp.x - 8.0, rp.y, rp.w + 12.0, 28.0), &pages, TextStyle::BookCaption, &mut cells);
    for i in 1..n { click(&mut s, cells[i].center(), 0.6, &format!("1{i}_new_{}", pages[i].to_lowercase())); }
    let _ = writeln!(s, "cursor {:.0} {:.0}\nscroll 8\nwait 0.4\nshot 16_new_rules_more", (rp.x + 100.0) * k, (rp.y + 200.0) * k);
    click(&mut s, cells[0].center(), 0.5, "");
    click(&mut s, [lp.x + 120.0, lp.y + 70.0 + 62.0 + 27.0], 0.6, "17_new_truth");
    click(&mut s, [lp.x + 120.0, lp.y + 70.0 + 124.0 + 27.0], 0.6, "");
    click(&mut s, [rp.x + 140.0, rp.y + 44.0 + 96.0], 0.3, "");
    let _ = writeln!(s, "text a drowned world of storms where villagers worship lighthouses\nwait 0.6\nshot 18_new_describe");
    // Player, by the traveller tag.
    click(&mut s, [lp.x + 100.0, lp.bottom() - 40.0 + 18.0], 1.2, "20_player_body");
    let sheet = Rect::new(o.x + 404.0, o.y, o.w - 404.0, o.h).inset_xy(34.0, 30.0);
    let tabs = ["Body", "Face", "Clothing", "Colours", "Start"];
    let n = words_rects(&mut ui, Rect::new(sheet.x - 8.0, sheet.y + 42.0, sheet.w + 8.0, 28.0), &tabs, TextStyle::BookEm, &mut cells);
    for i in 1..n { click(&mut s, cells[i].center(), 0.6, &format!("2{i}_player_{}", tabs[i].to_lowercase())); }
    let _ = writeln!(s, "tap Esc\nwait 0.8\ntap Esc\nwait 1.0");
    for (b, name) in [(2, "30_my_worlds"), (3, "40_import"), (4, "50_creations")] { click(&mut s, boards[b].center(), 1.2, name); let _ = writeln!(s, "tap Esc\nwait 1.0"); }
    // Settings: seven topics down the left page.
    click(&mut s, boards[5].center(), 1.2, "60_settings_graphics");
    for (i, t) in ["performance", "controls", "audio", "accessibility", "imagination", "general"].iter().enumerate() {
        click(&mut s, [lp.x + 30.0, lp.y + 78.0 + (i + 1) as f32 * 38.0 + 15.0], 0.6, &format!("6{}_settings_{t}", i + 1));
        if *t == "controls" || *t == "imagination" { let _ = writeln!(s, "cursor {:.0} {:.0}\nscroll 8\nwait 0.4\nshot 6{}_settings_{t}_more", (rp.x + 100.0) * k, (rp.y + 200.0) * k, i + 1); }
    }
    let _ = writeln!(s, "tap Esc\nwait 1.0\nshot 70_home_again\nquit");
    ui.end_frame();
    s
}

fn main() {
    let raw: Vec<String> = std::env::args().collect();
    if raw.get(1).map(|s| s.as_str()) == Some("--bot") { let n = |i: usize, d: f32| raw.get(i).and_then(|s| s.parse().ok()).unwrap_or(d); print!("{}", bot_script(n(2, 1280.0), n(3, 720.0))); return; }
    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(args.next().unwrap_or_else(|| "shots".into()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut want: Vec<String> = args.collect();
    let plain = want.iter().any(|w| w == "--plain"); want.retain(|w| w != "--plain");
    let mut scenes: Vec<String> = ["home", "home_empty", "new", "new_truth", "new_describe", "worlds", "worlds_delete", "import", "import_busy", "import_done", "import_failed", "creations", "creations_delete", "creations_bring", "first", "howto", "loading", "new_bundle"].iter().map(|s| s.to_string()).collect();
    for i in 0..5 { scenes.push(format!("new_adv:{i}")); scenes.push(format!("player:{i}")); }
    for i in 0..7 { scenes.push(format!("settings:{i}")); }
    scenes.push("settings_key:5".into()); scenes.push("settings_agent:5".into()); scenes.push("settings_server:5".into());
    for size in [[1280usize, 720usize], [1920, 1080]] {
        for scene in scenes.iter().filter(|s| want.is_empty() || want.iter().any(|w| s.starts_with(w.as_str()))) {
            let (mut ui, mut home, mut data, mut app) = (Ui::new(), HomeUi::with_entropy(11), demo_data(), AppSettings::default());
            if plain { ui.set_style(UiStyle::Plain); }
            app.last_world = "hollow-vale".into(); app.profile.name = "Vesper".into();
            let step = |n: &str, st: StepState, why: &str| (n.to_string(), st, why.to_string());
            let mut stage = scene.as_str();
            match scene.as_str() {
                "first" => { data.first_run = true; data.worlds.clear(); app.profile.name.clear(); }
                "new_bundle" => { data.presets.push(("Long dusk".into(), WorldSettings { day_minutes: 60, ..Default::default() })); }
                "home_empty" => { data.worlds.clear(); data.ai_in_use = AiProvider::Off; }
                "import_busy" => { stage = "import"; data.import = ImportView { file: "salt-reach.world".into(), steps: vec![step("Read header", StepState::Ok, ""), step("Check size limits", StepState::Ok, ""), step("Decompress", StepState::Working, ""), step("Validate laws and content", StepState::Pending, ""), step("Validate chunks", StepState::Pending, ""), step("Build thumbnail", StepState::Pending, "")], ..Default::default() }; }
                "import_done" => { stage = "import"; data.import = ImportView { file: "salt-reach.world".into(), steps: ["Read header", "Check size limits", "Decompress", "Validate laws and content", "Validate chunks", "Build thumbnail"].iter().map(|n| step(n, StepState::Ok, "")).collect(), world: "salt-reach".into(), warnings: vec!["3 laws were clamped to this version's limits".into()] }; }
                "import_failed" => { stage = "import"; data.import = ImportView { file: "huge.world".into(), steps: vec![step("Read header", StepState::Ok, ""), step("Check size limits", StepState::Failed, "History is larger than the 8 MB limit"), step("Decompress", StepState::Pending, "")], ..Default::default() }; }
                "settings_key:5" => { stage = "settings:5"; app.ai_provider = AiProvider::ApiKey; }
                "settings_agent:5" => { stage = "settings:5"; app.ai_provider = AiProvider::Agent; app.ai_target = "gemini --acp".into(); data.ai_test = AiTest { state: TestState::Passed, provider: AiProvider::Agent, millis: 1840, line: "A lantern that hums when wolves are near.".into() }; }
                "settings_server:5" => { stage = "settings:5"; app.ai_provider = AiProvider::Server; data.ai_test = AiTest { state: TestState::Failed, provider: AiProvider::Server, millis: 0, line: "Nothing is listening at that address.".into() }; }
                "settings:2" => { data.bindings[4].1 = "W".into(); data.listening = Some(Action::Sprint); }
                _ => {}
            }
            home.stage(stage);
            let mouse = if scene == "home" { [200.0, 372.0] } else { [-99.0, -99.0] };
            let k = ui_scale_for([size[0] as f32, size[1] as f32], 1.0);
            let input = UiInput { size: [size[0] as f32, size[1] as f32], scale: 1.0, dt: 1.0 / 60.0, mouse: [mouse[0] * k, mouse[1] * k], ..Default::default() };
            let lv = LoadingView { name: "Hollow Vale", thumb: data.worlds.first().map_or(0, |w| w.thumb), line: "The paleleaf woods fear axes. I did warn them.", progress: 0.62 };
            let draw = |ui: &mut Ui, home: &mut HomeUi, app: &mut AppSettings| { if scene == "loading" { loading(ui, &lv); } else { home.frame(ui, &data, app); } };
            for _ in 0..90 { ui.begin_frame(&input, &A11y::from_settings(&app)); draw(&mut ui, &mut home, &mut app); ui.end_frame(); }
            ui.begin_frame(&input, &A11y::from_settings(&app)); draw(&mut ui, &mut home, &mut app);
            let out = ui.end_frame();
            let mut img = backdrop(size[0], size[1]); let blur = soft::blurred(&img);
            soft::render(&mut img, &blur, out.draw, out.atlas, &ws_content::content().registry);
            let name = format!("{}_{}.png", scene.replace(':', ""), size[1]);
            save(&img, &dir.join(&name)); println!("{name}: {} items", out.draw.items.len());
        }
    }
}
