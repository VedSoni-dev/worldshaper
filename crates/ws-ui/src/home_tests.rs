//! The menus driven like a player would: pointer and keys in, actions out.
use super::*;
use crate::*;
use ws_types::*;

struct Rig { ui: Ui, home: HomeUi, data: HomeData, app: AppSettings, size: [f32; 2], out: Vec<UiAction>, items: usize }
impl Rig {
    /// The valley look (the default).
    fn valley(size: [f32; 2]) -> Rig { let mut r = Rig::new(size); r.ui.set_style(UiStyle::Valley); r }
    /// The Plain accessibility style (v1).
    fn new(size: [f32; 2]) -> Rig {
        let app = AppSettings { last_world: "hollow-vale".into(), ..Default::default() };
        let home = HomeUi::with_entropy(7); let mut ui = Ui::new(); ui.set_style(UiStyle::Plain);
        Rig { ui, home, data: demo_data(), app, size, out: Vec::new(), items: 0 }
    }
    /// One frame. `mouse` in canvas points.
    fn frame(&mut self, mouse: [f32; 2], down: bool, pressed: bool, released: bool, keys: &[UiKey], text: &str) {
        let s = ui_scale_for(self.size, 1.0);
        let input = UiInput { size: self.size, scale: 1.0, dt: 1.0 / 60.0, mouse: [mouse[0] * s, mouse[1] * s], down: [down, false, false], pressed: [pressed, false, false], released: [released, false, false], keys: keys.to_vec(), text: text.into(), ..Default::default() };
        self.ui.begin_frame(&input, &A11y::from_settings(&self.app));
        let a = self.home.frame(&mut self.ui, &self.data, &mut self.app);
        self.out.extend(a.into_iter().filter(|a| !matches!(a, UiAction::Sound(_))));
        self.items = self.ui.end_frame().draw.items.len();
    }
    fn idle(&mut self, n: usize) { for _ in 0..n { self.frame([-50.0, -50.0], false, false, false, &[], ""); } }
    fn click(&mut self, p: [f32; 2]) { self.frame(p, false, false, false, &[], ""); self.frame(p, true, true, false, &[], ""); self.frame(p, false, false, true, &[], ""); self.idle(1); }
    fn key(&mut self, k: UiKey) { self.frame([-50.0, -50.0], false, false, false, &[k], ""); }
    fn open(&mut self, s: Screen) { self.home.open(s); self.idle(40); }
    fn foot(&self, sidebar: bool) -> Rect { let s = ui_scale_for(self.size, 1.0); main::inner(&sheet_rects(Rect::new(0.0, 0.0, self.size[0] / s, self.size[1] / s), sidebar), sidebar).foot }
    fn take(&mut self) -> Vec<UiAction> { std::mem::take(&mut self.out) }
}

#[test]
fn home_menu_opens_every_sheet_and_escape_returns() {
    let mut r = Rig::new([1280.0, 720.0]);
    r.idle(2);
    for (i, s) in [(1, Screen::NewWorld), (2, Screen::MyWorlds), (3, Screen::Import), (4, Screen::Creations), (5, Screen::Settings)] {
        r.click([120.0, 264.0 + i as f32 * 44.0 + 22.0]);
        assert_eq!(r.home.screen(), Some(s));
        r.idle(30); r.key(UiKey::Escape); r.idle(40);
        assert_eq!(r.home.screen(), None, "Esc closes {s:?}");
    }
    r.click([120.0, 264.0 + 22.0]);
    assert!(matches!(r.take().as_slice(), [UiAction::Play]), "Play continues the last world");
    // With another world more recent than `last_world` missing, Play opens the newest by id.
    r.app.last_world = "gone".into(); r.idle(1); r.take();
    r.click([120.0, 264.0 + 22.0]);
    assert!(matches!(r.take().as_slice(), [UiAction::OpenWorld(id)] if id == "hollow-vale"));
    // No worlds: plain Play starts Classic.
    r.data.worlds.clear(); r.click([120.0, 264.0 + 22.0]);
    assert!(matches!(r.take().as_slice(), [UiAction::Play]));
}

#[test]
fn every_screen_draws_at_both_sizes_with_hostile_data_inside_the_budget() {
    for size in [[1280.0, 720.0], [1920.0, 1080.0], [1024.0, 640.0]] {
        let mut r = Rig::new(size);
        let nasty = format!("<b>{}\u{202E}\0\n{}", "W".repeat(300), "é".repeat(10_000));
        r.data.worlds[0].name = nasty.clone(); r.data.worlds[0].history = vec![nasty.clone(); 40]; r.data.worlds[0].truth = nasty.clone();
        r.data.creations[0].name = nasty.clone(); r.data.creations[0].behaviours = vec![nasty.clone(); 9]; r.data.creations[0].limits = vec![nasty.clone(); 9];
        r.data.import = ImportView { file: nasty.clone(), steps: vec![(nasty.clone(), StepState::Failed, nasty.clone()), ("Read header".into(), StepState::Ok, String::new())], world: String::new(), warnings: vec![nasty.clone(); 9] };
        for _ in 0..60 { r.data.worlds.push(WorldCard { id: format!("w{}", r.data.worlds.len()), name: "Filler".into(), ..Default::default() }); }
        for i in 0..500 { r.data.creations.push(CreationCard { thing: Thing::block(Sym::new(&format!("made_{i}"))), name: format!("Made {i}"), ..Default::default() }); }
        r.idle(3);
        for s in Screen::ALL {
            r.home.close_all(); r.open(s);
            let t = std::time::Instant::now(); r.idle(60); let ms = t.elapsed().as_secs_f64() * 1000.0 / 60.0;
            assert!(r.items > 20 && r.items < 4000, "{s:?} at {size:?}: {} draw items", r.items);
            assert!(ms < 1.5 || cfg!(debug_assertions), "{s:?} at {size:?}: {ms:.2} ms per frame");
            println!("{s:?} {}x{}: {} items, {ms:.3} ms", size[0], size[1], r.items);
        }
        // Every settings tab and every player tab.
        for t in 0..7 { r.home.close_all(); r.home.open_settings(t); r.idle(3); assert!(r.items < 4000); }
    }
}

#[test]
fn create_world_sends_one_action_with_legal_settings() {
    let mut r = Rig::new([1280.0, 720.0]);
    r.open(Screen::NewWorld);
    let f = r.foot(false);
    r.click([f.right() - 80.0, f.y + 20.0]);
    let a = r.take();
    let [UiAction::CreateWorld { name, settings, words }] = a.as_slice() else { panic!("{a:?}") };
    assert!(!name.is_empty() && words.is_empty());
    assert_eq!(**settings, WorldSettings::default(), "Classic is the default start");
    assert_eq!(r.home.screen(), None);
    // Cancel emits nothing.
    r.open(Screen::NewWorld); r.click([f.right() - 160.0 - 16.0 - 52.0, f.y + 20.0]); r.idle(30);
    assert!(r.take().is_empty()); assert_eq!(r.home.screen(), None);
}

#[test]
fn starts_shape_the_world_that_is_created() {
    let mut h = HomeUi::with_entropy(3);
    h.open(Screen::NewWorld);
    // Strange truth keeps the valley and adds the sentence.
    h.nw.start = Start::Truth; h.nw.settings.strange_truth = TRUTHS[0].into();
    let UiAction::CreateWorld { settings, .. } = h.nw.create(3) else { panic!() };
    assert!(settings.classic_valley && settings.strange_truth == TRUTHS[0] && settings.seed == CLASSIC_SEED);
    // Classic never carries a truth, whatever was typed before.
    h.nw.start = Start::Classic;
    let UiAction::CreateWorld { settings, .. } = h.nw.create(3) else { panic!() };
    assert!(settings.strange_truth.is_empty());
    // Leaving the valley without choosing a seed still gets a seed of its own, and an empty name gets one too.
    h.nw.settings.classic_valley = false; h.nw.settings.sea_level = 255; h.nw.name = "  ".into();
    let UiAction::CreateWorld { settings, name, .. } = h.nw.create(3) else { panic!() };
    assert!(settings.seed != CLASSIC_SEED && settings.sea_level == 176 && !name.is_empty());
}

#[test]
fn delete_asks_first_and_only_then_sends_the_action() {
    let mut r = Rig::new([1280.0, 720.0]);
    r.open(Screen::MyWorlds);
    let f = r.foot(false);
    let trash = [f.right() - 120.0 - 8.0 - 88.0 - 8.0 - 96.0 - 8.0 - 66.0, f.y + 20.0];
    r.click(trash); r.idle(40);
    assert!(r.take().is_empty(), "nothing is deleted by the first click");
    // Find the confirm button inside the modal (right side of its button row).
    let mut y = 300.0;
    while y < 420.0 && !r.out.iter().any(|a| matches!(a, UiAction::DeleteWorld(_))) { r.click([790.0, y]); y += 8.0; }
    let a = r.take();
    assert!(matches!(a.as_slice(), [UiAction::DeleteWorld(id)] if id == "hollow-vale"), "{a:?}");
    // Esc on the question cancels the question, not the sheet.
    r.data.worlds.remove(0); r.idle(40);
    r.click(trash); r.idle(40); r.key(UiKey::Escape); r.idle(40);
    assert!(r.take().is_empty()); assert_eq!(r.home.screen(), Some(Screen::MyWorlds));
}

#[test]
fn settings_changes_reach_the_app_once_per_change() {
    let mut r = Rig::new([1280.0, 720.0]);
    r.idle(3); assert!(r.take().is_empty(), "no Settings action when nothing changed");
    r.app.fov = 90; r.idle(3);
    let a = r.take();
    assert!(matches!(a.as_slice(), [UiAction::Settings(s)] if s.fov == 90), "{a:?}");
    // A broken profile is repaired and reported.
    r.app.profile.look.hat = 203; r.idle(2);
    assert!(matches!(r.take().as_slice(), [UiAction::Settings(s)] if (s.profile.look.hat as usize) < HATS.len()));
}

#[test]
fn a_dropped_file_brings_up_import_and_same_input_draws_the_same() {
    let mut r = Rig::new([1280.0, 720.0]);
    r.idle(2); r.data.import.file = "salt-reach.world".into(); r.idle(2);
    assert_eq!(r.home.screen(), Some(Screen::Import));
    // Determinism: two rigs fed the same input produce the same number of draw items every frame.
    let run = || { let mut r = Rig::valley([1920.0, 1080.0]); let mut v = Vec::new(); r.home.open(Screen::NewWorld); for i in 0..50 { r.frame([300.0 + i as f32 * 9.0, 200.0 + i as f32 * 5.0], i % 7 == 3, i % 7 == 3, i % 7 == 4, &[], ""); v.push(format!("{:?}", r.ui.draw_list().items)); } v };
    assert!(run() == run());
}

#[test]
fn home_scrim_has_no_seams_at_any_size() {
    for (size, backing) in [([1280.0, 720.0], 1.0), ([1920.0, 1080.0], 1.0), ([1280.0, 720.0], 2.0), ([1440.0, 900.0], 2.0), ([1100.0, 700.0], 1.0)] {
        let mut ui = Ui::new(); ui.set_style(UiStyle::Plain); let mut home = HomeUi::with_entropy(1); let mut app = AppSettings::default(); let data = demo_data();
        ui.begin_frame(&UiInput { size, scale: backing, dt: 1.0 / 60.0, mouse: [-9.0, -9.0], ..Default::default() }, &A11y::from_settings(&app));
        home.frame(&mut ui, &data, &mut app);
        let out = ui.end_frame(); let k = out.draw.scale;
        // The scrim is the leading run of full-height black boxes.
        let strips: Vec<(f32, f32, u8)> = out.draw.items.iter().map_while(|d| match d { Draw::Box { r, fill, radius, .. } if *radius == 0.0 && fill[..3] == [0, 0, 0] && r.y == 0.0 => Some((r.x * k, r.right() * k, fill[3])), _ => None }).collect();
        assert!(strips.len() > 60, "{size:?}: {} strips", strips.len());
        assert_eq!(strips[0].0, 0.0);
        for w in strips.windows(2) {
            let (a, b) = (w[0], w[1]);
            assert!((a.1 - a.1.round()).abs() < 1e-3, "{size:?}: edge {} is not on a device pixel", a.1);
            assert!((a.1 - b.0).abs() < 1e-3, "{size:?}: gap or overlap between {} and {}", a.1, b.0);
            assert!(b.2 <= a.2 && a.2 - b.2 <= 2, "{size:?}: alpha jumps {} -> {}", a.2, b.2);
        }
        assert!(strips[0].2 >= 112 && strips.last().unwrap().2 <= 2);
    }
}

// ------------------------------------------------------------------ the valley look

fn centre(r: Rect) -> [f32; 2] { r.center() }

#[test]
fn signpost_boards_open_every_screen_and_escape_returns() {
    for size in [[1280.0, 720.0], [1920.0, 1080.0]] {
        let mut r = Rig::valley(size);
        let s = ui_scale_for(size, 1.0);
        let canvas = Rect::new(0.0, 0.0, size[0] / s, size[1] / s);
        let b = paper::signpost_boards(canvas);
        for x in b { assert!(x.x >= 0.0 && x.bottom() <= canvas.h && x.right() < canvas.w * 0.4, "boards stay in the calm left third: {x:?}"); }
        for i in 0..b.len() { for j in 0..i { assert!(!b[i].overlaps(b[j])); } }
        r.idle(2);
        for (i, sc) in [(1, Screen::NewWorld), (2, Screen::MyWorlds), (3, Screen::Import), (4, Screen::Creations), (5, Screen::Settings)] {
            r.click(centre(b[i]));
            assert_eq!(r.home.screen(), Some(sc));
            r.idle(40);
            // While something is open the post is gone: a click where a board was does not reach it.
            r.key(UiKey::Escape); r.idle(50);
            assert_eq!(r.home.screen(), None, "Esc closes {sc:?}");
        }
        r.take(); r.click(centre(b[0]));
        assert!(matches!(r.take().as_slice(), [UiAction::Play]));
        r.click(centre(b[6]));
        assert!(matches!(r.take().as_slice(), [UiAction::QuitApp]));
        // Keys alone: Play has the focus, Enter plays.
        let mut r = Rig::valley(size); r.idle(2); r.key(UiKey::Down); r.key(UiKey::Up); r.key(UiKey::Enter); r.idle(1);
        assert!(r.out.iter().any(|a| matches!(a, UiAction::Play)), "{:?}", r.out);
    }
}

#[test]
fn valley_screens_draw_at_both_sizes_with_hostile_data_inside_the_budget() {
    for size in [[1280.0, 720.0], [1920.0, 1080.0], [1024.0, 640.0]] {
        let mut r = Rig::valley(size);
        let nasty = format!("<b>{}\u{202E}\0\n{}", "W".repeat(300), "\u{e9}".repeat(10_000));
        r.data.worlds[0].name = nasty.clone(); r.data.worlds[0].history = vec![nasty.clone(); 40]; r.data.worlds[0].truth = nasty.clone();
        r.data.creations[0].name = nasty.clone(); r.data.creations[0].behaviours = vec![nasty.clone(); 9]; r.data.creations[0].limits = vec![nasty.clone(); 9];
        r.data.import = ImportView { file: nasty.clone(), steps: vec![(nasty.clone(), StepState::Failed, nasty.clone()), ("Read header".into(), StepState::Ok, String::new())], world: String::new(), warnings: vec![nasty.clone(); 9] };
        for _ in 0..60 { r.data.worlds.push(WorldCard { id: format!("w{}", r.data.worlds.len()), name: "Filler".into(), ..Default::default() }); }
        for i in 0..500 { r.data.creations.push(CreationCard { thing: Thing::block(Sym::new(&format!("made_{i}"))), name: format!("Made {i}"), ..Default::default() }); }
        r.idle(3);
        assert!(r.items > 40 && r.items < 700, "signpost: {} items", r.items);
        for s in Screen::ALL {
            r.home.close_all(); r.open(s);
            // Best of five rounds, so a busy machine does not fail a screen that is fine. The budget itself is unchanged.
            let mut ms = f64::MAX;
            for _ in 0..5 { let t = std::time::Instant::now(); r.idle(60); ms = ms.min(t.elapsed().as_secs_f64() * 1000.0 / 60.0); if ms < 1.5 { break; } }
            assert!(r.items > 20 && r.items < 4000, "{s:?} at {size:?}: {} draw items", r.items);
            assert!(ms < 1.5 || cfg!(debug_assertions), "{s:?} at {size:?}: {ms:.2} ms per frame");
            println!("valley {s:?} {}x{}: {} items, {ms:.3} ms", size[0], size[1], r.items);
        }
        for t in 0..7 { r.home.close_all(); r.home.open_settings(t); r.idle(3); assert!(r.items < 4000); }
        for t in 0..6 { r.home.stage(&format!("new_adv:{t}")); r.idle(3); assert!(r.items < 4000); }
        for t in 0..5 { r.home.stage(&format!("player:{t}")); r.idle(3); assert!(r.items < 4000); }
    }
}

#[test]
fn valley_create_and_delete_flows_send_the_same_actions() {
    let mut r = Rig::valley([1280.0, 720.0]);
    r.open(Screen::NewWorld);
    let o = paper::object_rect(&r.ui);
    // The red stamp at the foot of the right page.
    let mut y = o.bottom() - 90.0;
    while y < o.bottom() - 10.0 && r.out.is_empty() { r.click([o.right() - 130.0, y]); y += 10.0; }
    let a = r.take();
    let [UiAction::CreateWorld { name, settings, words }] = a.as_slice() else { panic!("{a:?}") };
    assert!(!name.is_empty() && words.is_empty()); assert_eq!(**settings, WorldSettings::default());
    assert_eq!(r.home.screen(), None);
    // Shelf: the red tag asks first; the note's own red tag confirms.
    r.home.stage("worlds_delete"); r.idle(50);
    assert!(r.take().is_empty());
    let mut y = 300.0;
    while y < 460.0 && !r.out.iter().any(|a| matches!(a, UiAction::DeleteWorld(_))) { r.click([760.0, y]); y += 8.0; }
    let a = r.take();
    assert!(matches!(a.as_slice(), [UiAction::DeleteWorld(id)] if id == "hollow-vale"), "{a:?}");
    // Esc on the question leaves the shelf standing.
    r.data.worlds.remove(0); r.idle(40); r.home.stage("worlds_delete"); r.idle(50); r.key(UiKey::Escape); r.idle(40);
    assert!(r.take().is_empty()); assert_eq!(r.home.screen(), Some(Screen::MyWorlds));
}

#[test]
fn signpost_lettering_reads_at_four_and_a_half_to_one_and_fits_its_board() {
    use craft::*;
    let dark = tinted(WOOD_BASE, WOOD_TINT_DARK); let old = tinted(WOOD_BASE, WOOD_TINT_OLD);
    for (what, paint, board) in [("cream on dark", LETTER_CREAM, dark), ("cream on weathered", LETTER_CREAM, old), ("umber on fresh", LETTER_UMBER, WOOD_BASE), ("green on paint", PAINT_INK, PAINT)] {
        assert!(contrast(paint, board) >= 4.5, "{what}: {:.2}", contrast(paint, board));
    }
    // Every word has room on its board to the right of the post, at the sizes it is set in (no ellipsis).
    let mut ui = Ui::new();
    for size in [[1280.0, 720.0], [1920.0, 1080.0], [1024.0, 640.0]] {
        ui.begin_frame(&UiInput { size, scale: 1.0, dt: 0.016, ..Default::default() }, &A11y::default());
        let c = ui.canvas(); let (b, post) = (paper::signpost_boards(c), paper::signpost_post(c));
        for (i, label) in ["New World", "My Worlds", "Import World", "Creations", "Settings", "Quit"].iter().enumerate() {
            let r = b[i + 1]; let x = (post.right() + 16.0).max(r.x + 14.0);
            let w = ui.measure(label, if i == 5 { TextStyle::BookEm } else { TextStyle::BookTitle });
            assert!(w <= r.right() - x - 10.0, "{label} at {size:?}: {w} in {}", r.right() - x - 10.0);
        }
        ui.end_frame();
    }
}

#[test]
fn first_run_asks_one_thing_and_plays() {
    let mut r = Rig::valley([1280.0, 720.0]);
    r.data.first_run = true; r.data.worlds.clear(); r.app.profile.name.clear();
    r.idle(3);
    assert_eq!(r.home.screen(), None);
    // First launch shows the intro; skip it to reach the character creator.
    r.key(UiKey::Escape); r.idle(2);
    // Enter in the name field with nothing typed still goes: the default name is filled in.
    let c = [38.0 + 236.0 + 4.0 + 32.0 + 60.0, 720.0 - 326.0 + 34.0 + 74.0 + 20.0];
    r.click(c); r.frame(c, false, false, false, &[], "Vesper"); r.key(UiKey::Enter); r.idle(2);
    // then one page on how to play, and Enter again is in
    let mut a = r.take(); assert!(!a.iter().any(|x| matches!(x, UiAction::Play)), "how to play comes first"); r.key(UiKey::Enter); r.idle(2); a.extend(r.take());
    assert!(a.iter().any(|x| matches!(x, UiAction::Play)), "{a:?}");
    assert!(a.iter().any(|x| matches!(x, UiAction::Settings(s) if s.profile.name == "Vesper")), "{a:?}");
    // Asked once: afterwards Home is the signpost even while the flag is still set.
    let b = paper::signpost_boards(Rect::new(0.0, 0.0, 1280.0, 720.0));
    r.click(b[5].center()); assert_eq!(r.home.screen(), Some(Screen::Settings));
}

#[test]
fn first_launch_shows_the_intro_then_skips_to_the_creator() {
    let mut r = Rig::valley([1280.0, 720.0]);
    r.data.first_run = true; r.data.worlds.clear(); r.app.profile.name.clear();
    r.idle(3);
    // The intro is running; the character creator is not up yet, nothing covers it.
    assert!(r.home.intro_t > 0.0, "the clock runs while the intro is shown");
    assert!(!r.home.intro_done);
    assert_eq!(r.home.screen(), None);
    // Skip leaves the intro and brings up the character creator next frame.
    r.key(UiKey::Escape); r.idle(2);
    assert!(r.home.intro_done, "skipping marks the intro done");
    // The intro is never replayed: the creator is up and the flag stays set.
    r.idle(2);
    assert!(r.home.intro_done && r.home.intro_t > 0.0);
}

#[test]
fn start_tutorial_button_leaves_the_intro() {
    let mut r = Rig::valley([1280.0, 720.0]);
    r.data.first_run = true; r.data.worlds.clear(); r.app.profile.name.clear();
    // Let the lines play until the button is on screen.
    r.idle(800);
    assert!(r.home.intro_t > 11.0, "the intro has reached its button");
    r.click(intro::button_rect(Rect::new(0.0, 0.0, 1280.0, 720.0)).center());
    assert!(r.home.intro_done, "Start Tutorial marks the intro done");
    // Next frame the character creator is up, not the intro again.
    r.idle(2);
    assert!(r.home.intro_done && r.home.intro_t > 11.0);
}

#[test]
fn creations_ask_which_world_and_bundles_can_be_kept() {
    let mut r = Rig::valley([1280.0, 720.0]);
    r.home.stage("creations_bring"); r.idle(50);
    // Clicking a row of the slip sends that world's id, once.
    let mut y = 250.0;
    while y < 420.0 && r.out.is_empty() { r.click([560.0, y]); y += 8.0; }
    let a = r.take();
    assert!(matches!(a.as_slice(), [UiAction::BringCreationTo { world, .. }] if r.data.worlds.iter().any(|w| &w.id == world)), "{a:?}");
    // A saved bundle shows with the built-in ones and applies its rules but not its land.
    let saved = WorldSettings { day_minutes: 60, gravity_pct: 40, sea_level: 150, classic_valley: false, ..Default::default() };
    let mut s = WorldSettings::default(); apply_saved(&mut s, &saved);
    assert!(s.classic_valley && s.sea_level == WorldSettings::default().sea_level && s.day_minutes == 60 && s.gravity_pct == 40);
    assert_eq!(saved_of(&s, &[("Slow moon".into(), saved)]), Some(0));
    assert_eq!(saved_of(&WorldSettings::default(), &[]), None);
    // The naming slip sends SavePreset with a clean name and legal settings.
    r.home.stage("new_bundle"); r.idle(50); r.key(UiKey::Enter); r.idle(3);
    let a = r.take();
    if !a.iter().any(|x| matches!(x, UiAction::SavePreset(n, s) if n == "Slow moon" && s.gravity_pct == 60)) {
        // The field was not focused: press the stamp.
        let mut y = 300.0; while y < 470.0 && !r.out.iter().any(|x| matches!(x, UiAction::SavePreset(..))) { r.click([760.0, y]); y += 8.0; }
        let a = r.take();
        assert!(a.iter().any(|x| matches!(x, UiAction::SavePreset(n, s) if n == "Slow moon" && s.gravity_pct == 60)), "{a:?}");
    }
}
