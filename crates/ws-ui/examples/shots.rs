//! Draws every in-game screen to png with the reference rasteriser (`ws_ui::soft`), so the interface can be looked at without the game.
//! Usage: cargo run --release -p ws-ui --example shots -- <out dir> [scale=1] [name filter] [backdrop dir]
//! `backdrop dir` may hold `day.png` (a real frame from ws-render); without it a plain out-of-focus gradient stands in for the world.
use std::sync::Arc;
use ws_types::glam::Vec3;
use ws_types::*;
use ws_ui::soft::{self, Canvas};
use ws_ui::*;

fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn hex(c: u32) -> [f32; 3] { [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0] }
fn mixc(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] { [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)] }

/// What the interface has to sit on: a real 3D frame when one is given, else a soft sky-and-ground gradient like an unfocused photo.
/// `night` darkens it, `bright` pushes it toward white: the two extremes the HUD must survive.
fn backdrop(w: usize, h: usize, night: bool, bright: bool, photo: Option<&(usize, usize, Vec<[f32; 3]>)>) -> Canvas {
    let mut px = vec![[0.0; 3]; w * h];
    for y in 0..h { for x in 0..w {
        let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
        let mut c = match photo {
            Some((pw, ph, data)) => { let (fx, fy) = (u * (*pw as f32 - 1.0), v * (*ph as f32 - 1.0)); let (ix, iy) = (fx as usize, fy as usize); let (tx, ty) = (fx.fract(), fy.fract()); let g = |i: usize, j: usize| data[(iy + j).min(ph - 1) * pw + (ix + i).min(pw - 1)]; mixc(mixc(g(0, 0), g(1, 0), tx), mixc(g(0, 1), g(1, 1), tx), ty) }
            None => { let horizon = 0.58; let n = (soft::fbm(u * 3.0, v * 3.0, 5) - 0.5) * 0.05; let sky = mixc(hex(0x7E9DB8), hex(0xD9D2C0), (v / horizon).min(1.0).powf(1.6)); let ground = mixc(hex(0x8C9478), hex(0x4E5A45), ((v - horizon) / (1.0 - horizon)).clamp(0.0, 1.0).powf(0.7)); let t = ((v - horizon) / 0.06 + 0.5).clamp(0.0, 1.0); let c = mixc(sky, ground, t * t * (3.0 - 2.0 * t)); [c[0] + n, c[1] + n, c[2] + n] }
        };
        if night { c = [c[0] * 0.16 + 0.015, c[1] * 0.19 + 0.02, c[2] * 0.3 + 0.04]; }
        if bright { c = mixc(c, [1.0; 3], 0.62); }
        px[y * w + x] = c;
    } }
    Canvas { w, h, px }
}
fn load_png(path: &str) -> Option<(usize, usize, Vec<[f32; 3]>)> {
    let dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).ok()?)); let mut rd = dec.read_info().ok()?; let mut buf = vec![0; rd.output_buffer_size()?]; let info = rd.next_frame(&mut buf).ok()?;
    let ch = match info.color_type { png::ColorType::Rgba => 4, png::ColorType::Rgb => 3, _ => return None }; let (w, h) = (info.width as usize, info.height as usize);
    Some((w, h, (0..w * h).map(|i| [buf[i * ch] as f32 / 255.0, buf[i * ch + 1] as f32 / 255.0, buf[i * ch + 2] as f32 / 255.0]).collect()))
}
fn save(path: &str, fb: &Canvas) {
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
fn hover(x: f32, y: f32, n: u32) -> Step { Step { mouse: [x, y], frames: n, ..Default::default() } }
fn wait(n: u32) -> Step { Step { mouse: [-10.0, -10.0], frames: n, ..Default::default() } }

struct Scene { name: &'static str, night: bool, bright: bool, setup: Box<dyn Fn(&mut GameUi, &mut HudView, &mut Snapshot, &mut AppSettings)>, steps: Vec<Step> }

fn main() {
    let args: Vec<String> = std::env::args().collect(); let out = args.get(1).cloned().unwrap_or_else(|| "shots".into()); let scale: f32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1.0); let only = args.get(3).cloned().filter(|s| s != "-");
    let photo = args.get(4).and_then(|d| load_png(&format!("{d}/day.png"))); let plain = std::env::var("PLAIN").is_ok();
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
        sc("06_fuse", Box::new(|g, _, _, _| { g.set_offer(Some(ws_ui::Offer { worth: 14, offered: 9, wonder: 3, lines: vec!["Not enough. Five more worth of stone, or something it loves.".into(), "Moss would do instead of the binder.".into()], things: vec![] })); g.open(Overlay::Fuse); }), vec![wait(20), Step { shift: true, ..click(548.0 + 52.0 * 8.0, 396.0) }, at(548.0, 396.0), Step { shift: true, ..click(548.0 + 52.0 * 2.0, 396.0 + 52.0) }, at(548.0, 396.0), wait(20)]),
        sc("07_describe", Box::new(|g, _, _, _| { g.set_offer(Some(ws_ui::Offer { worth: 30, offered: 30, wonder: 8, lines: vec!["Glass for the body, a lantern for the glow. It will take both.".into(), "You have never seen singing. The world guesses: humming.".into()], things: vec![(Thing::block(Sym::new("glass")), 6), (Thing::item(Sym::new("torch")), 1), (Thing::block(Sym::new("stone")), 2)] })); g.open(Overlay::Describe); }), vec![wait(20), click(700.0, 300.0), at(700.0, 300.0), typed("a glass wolf that glows at night, fears fire and sings when the moon is full"), wait(20)]),
        sc("08_describe_empty", open(Overlay::Describe), vec![wait(30)]),
        sc("09_spells", Box::new(|g, h, _, _| { for v in h.gifts.iter_mut() { if v.gift == Gift::Spellcraft { v.level = 2; } } g.open(Overlay::Spells); }), vec![wait(30)]),
        sc("30_spells_quiet", open(Overlay::Spells), vec![wait(30)]),
        sc("31_book_threads", open(Overlay::History), vec![wait(20), click(1109.0, 254.0), at(1109.0, 254.0), wait(40), hover(620.0, 300.0, 4)]),
        sc("31_book_threads_drag", open(Overlay::History), vec![wait(20), click(1109.0, 254.0), at(1109.0, 254.0), wait(30), click(505.0, 290.0), hover(700.0, 380.0, 6)]),
        sc("32_book_errands", open(Overlay::History), vec![wait(20), click(1109.0, 290.0), at(1109.0, 290.0), wait(40)]),
        sc("32_book_errand_story", open(Overlay::History), vec![wait(20), click(1109.0, 290.0), at(1109.0, 290.0), wait(10), click(397.0, 282.0), at(397.0, 282.0), wait(40)]),
        sc("33_book_met", open(Overlay::History), vec![wait(20), click(1109.0, 326.0), at(1109.0, 326.0), wait(40)]),
        sc("33_book_met_things", open(Overlay::History), vec![wait(20), click(1109.0, 326.0), at(1109.0, 326.0), wait(10), click(562.0, 208.0), at(562.0, 208.0), wait(40)]),
        sc("34_making", Box::new(|g, h, _, _| { h.making = Some(MakingView { name: "Glass wolf".into(), words: "a glass wolf that glows at night, fears fire and sings when the moon is full".into(), pct: 62, promises: vec![("is a wolf".into(), Some(true)), ("is made of glass".into(), Some(true)), ("glows at night".into(), Some(true)), ("fears fire".into(), None), ("sings when the moon is full".into(), None)], notes: vec![], done: false, thing: None }); g.open(Overlay::Describe); }), vec![wait(40)]),
        sc("35_making_done", Box::new(|g, h, _, _| { h.making = Some(MakingView { name: "Glass wolf".into(), words: "a glass wolf that glows at night, fears fire and sings when the moon is full".into(), pct: 100, promises: vec![("is a wolf".into(), Some(true)), ("is made of glass".into(), Some(true)), ("glows at night".into(), Some(true)), ("fears fire".into(), Some(true)), ("sings when the moon is full".into(), Some(false))], notes: vec!["It hums. Singing was beyond it. It tried for nine hundred ticks.".into(), "I made it a little smaller so it would stop breaking fences.".into()], done: true, thing: Some(Thing::creature(Sym::new("wolf"))) }); g.open(Overlay::Describe); }), vec![wait(60), click(520.0, 512.0), at(520.0, 512.0), typed("less angry"), wait(4), key(UiKey::Enter), wait(40)]),
        sc("35_making_fuse", Box::new(|g, h, _, _| { h.making = Some(MakingView { name: "Sandhide".into(), words: String::new(), pct: 100, promises: vec![("holds together".into(), Some(true)), ("can be dug".into(), Some(true)), ("does not eat the village".into(), Some(true))], notes: vec!["Nothing to complain of.".into()], done: true, thing: Some(Thing::block(Sym::new("saltglass"))) }); g.open(Overlay::Fuse); }), vec![wait(40)]),
        Scene { name: "36_boss", night: false, bright: false, setup: Box::new(|g, h, _, _| { h.talk = None; h.hint.clear(); h.boss = Some(BossView { who: EntityId(900), name: "The Hollow Stag".into(), epithet: "who was counted and did not answer".into(), hp_pct: 58, phase: 1, phases: 3 }); g.event(&RenderEvent::Title { text: "The Hollow Stag".into(), sub: "who was counted and did not answer".into(), style: Sym::new("boss") }); }), steps: vec![wait(100)] },
        Scene { name: "36_boss_night", night: true, bright: false, setup: Box::new(|g, h, _, _| { h.talk = None; h.hint.clear(); h.boss = Some(BossView { who: EntityId(900), name: "The Hollow Stag".into(), epithet: "who was counted and did not answer".into(), hp_pct: 100, phase: 0, phases: 3 }); g.event(&RenderEvent::Title { text: "The Hollow Stag".into(), sub: "who was counted and did not answer".into(), style: Sym::new("boss") }); }), steps: vec![wait(40)] },
        Scene { name: "37_title_law", night: false, bright: true, setup: Box::new(|g, h, _, _| { h.talk = None; h.hint.clear(); g.event(&RenderEvent::Title { text: "Wolves hunt at night".into(), sub: "because you killed nine of them in the paleleaf wood".into(), style: Sym::new("law") }); }), steps: vec![wait(120)] },
        Scene { name: "38_title_act", night: true, bright: false, setup: Box::new(|g, h, _, _| { h.talk = None; h.hint.clear(); g.event(&RenderEvent::Title { text: "The Nine Leaves".into(), sub: "Act II".into(), style: Sym::new("act") }); }), steps: vec![wait(120)] },
        sc("10_spells_compose", Box::new(|g, h, _, _| { for v in h.gifts.iter_mut() { if v.gift == Gift::Spellcraft { v.level = 2; } } g.open(Overlay::Spells); }), vec![wait(20), click(640.0, 196.0), at(640.0, 196.0), wait(20)]),
        sc("11_talk", open(Overlay::Talk), vec![wait(30)]),
        sc("12_book", open(Overlay::History), vec![wait(30)]),
        sc("13_book_laws", open(Overlay::History), vec![wait(20), click(1108.0, 174.0), at(1108.0, 174.0), wait(4), click(397.0, 328.0), at(397.0, 328.0), wait(40)]),
        sc("14_book_forming", open(Overlay::History), vec![wait(20), click(1107.0, 210.0), at(1107.0, 210.0), wait(30)]),
        sc("14_book_gifts", open(Overlay::History), vec![wait(20), click(1109.0, 398.0), at(1109.0, 398.0), wait(30)]),
        sc("13_book_struck", open(Overlay::History), vec![wait(20), click(1108.0, 174.0), at(1108.0, 174.0), wait(4), click(397.0, 381.0), at(397.0, 381.0), wait(60)]),
        sc("15_book_revert", open(Overlay::History), vec![wait(20), click(1108.0, 174.0), at(1108.0, 174.0), wait(4), click(397.0, 222.0), at(397.0, 222.0), wait(6), click(736.0, 575.0), at(736.0, 575.0), wait(30)]),
        sc("16_map", open(Overlay::Map), vec![wait(30)]),
        sc("17_options", open(Overlay::Options), vec![wait(20), click(200.0, 196.0), at(200.0, 196.0), wait(20)]),
        sc("18_settings", open(Overlay::Settings), vec![wait(30)]),
        sc("19_pause", open(Overlay::Pause), vec![wait(20), key(UiKey::Down), key(UiKey::Down), wait(20)]),
        Scene { name: "20_death", night: true, bright: false, setup: Box::new(|g, _, s, _| { s.player.dead = true; g.open(Overlay::Death); }), steps: vec![wait(30)] },
        sc("24_catalogue", Box::new(|g, h, _, _| { h.mode = GameMode::Creative; g.open(Overlay::Catalogue); }), vec![wait(20), hover(410.0, 350.0, 20)]),
        sc("25_sky", Box::new(|g, h, _, _| { h.mode = GameMode::Creative; g.open(Overlay::Sky); }), vec![wait(30)]),
        sc("26_write_law", Box::new(|g, h, _, _| { h.mode = GameMode::Creative; g.open(Overlay::WriteLaw); }), vec![wait(20), click(700.0, 330.0), at(700.0, 330.0), typed("wolves sleep when the bell rings"), wait(20)]),
        sc("27_fuse_quiet", Box::new(|g, h, _, _| { for v in h.gifts.iter_mut() { if v.gift == Gift::Joining { v.level = 0; v.hint = "The standing stones have an altar. It is asleep. So is this.".into(); } } g.open(Overlay::Fuse); }), vec![wait(30)]),
        sc("28_describe_quiet", Box::new(|g, h, _, _| { for v in h.gifts.iter_mut() { if v.gift == Gift::Imagining { v.level = 0; } } g.open(Overlay::Describe); }), vec![wait(30)]),
        Scene { name: "29_gift_bloom", night: false, bright: false, setup: Box::new(|g, h, _, _| { h.talk = None; g.show_gift(Gift::Kinship, 1); }), steps: vec![wait(170)] },
        Scene { name: "29_gift_bloom_start", night: false, bright: false, setup: Box::new(|g, h, _, _| { h.talk = None; g.show_gift(Gift::Imagining, 1); }), steps: vec![wait(22)] },
        sc("21_pack_high_contrast", Box::new(|g, _, _, a| { a.high_contrast = true; a.large_text = true; g.open(Overlay::Pack); }), vec![wait(30)]),
        Scene { name: "22_hud_high_contrast", night: false, bright: true, setup: Box::new(move |g, h, _, a| { h.talk = None; a.high_contrast = true; a.reduce_motion = true; banner(g); }), steps: vec![wait(20)] },
    ];
    scenes.insert(0, Scene { name: "00_materials", night: false, bright: false, setup: Box::new(|_, _, _, _| {}), steps: vec![wait(3)] });
    scenes.insert(1, Scene { name: "00_scraps", night: false, bright: false, setup: Box::new(|_, _, _, _| {}), steps: vec![wait(3)] });
    scenes.push(Scene { name: "23_widgets", night: false, bright: false, setup: Box::new(|_, _, _, _| {}), steps: vec![wait(20), click(610.0, 331.0), at(610.0, 331.0), wait(20)] });
    let (cw, ch) = (1280.0f32, 720.0f32);
    for scn in scenes {
        if let Some(o) = &only && !scn.name.contains(o.as_str()) { continue; }
        let (mut hud, mut snap) = world(&reg); let mut app = AppSettings { last_world: "Hollow Vale".into(), ..Default::default() };
        let mut ui = Ui::new(); if plain { ui.set_style(UiStyle::Plain); } let mut g = GameUi::new(); g.set_registry(reg.clone());
        (scn.setup)(&mut g, &mut hud, &mut snap, &mut app); app.plain_ui = plain; snap.hud = Arc::new(hud);
        let mut gallery = Gallery::default(); let mut actions = Vec::new(); let t0 = std::time::Instant::now(); let mut frames = 0u32;
        for st in &scn.steps { for f in 0..st.frames.max(1) * if st.click || st.right { 2 } else { 1 } {
            let pressed = (st.click || st.right) && f == 0; let released = (st.click || st.right) && f == 1;
            let input = UiInput { size: [cw, ch], scale, dt: 1.0 / 60.0, mouse: st.mouse, down: [st.click && f == 0, st.right && f == 0, false], pressed: [st.click && pressed, st.right && pressed, false], released: [st.click && released, st.right && released, false], scroll: [0.0; 2], text: if f == 0 { st.text.into() } else { String::new() }, keys: if f == 0 { st.keys.clone() } else { vec![] }, shift: st.shift, cmd: false };
            ui.begin_frame(&input, &A11y::from_settings(&app));
            if scn.name == "23_widgets" { gallery.frame(&mut ui); } else if scn.name == "00_materials" { materials(&mut ui, &reg); } else if scn.name == "00_scraps" { scraps(&mut ui); } else { actions.extend(g.frame(&mut ui, &snap, &app)); }
            ui.end_frame(); frames += 1;
        } }
        let ms = t0.elapsed().as_secs_f64() * 1000.0 / frames as f64;
        let list = ui.draw_list(); let (w, h) = ((cw * list.scale) as usize, (ch * list.scale) as usize);
        let mut fb = backdrop(w, h, scn.night, scn.bright, photo.as_ref()); let bl = soft::blurred(&fb);
        soft::render(&mut fb, &bl, list, ui.atlas(), &reg);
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

/// One of everything the valley is made of.
fn materials(ui: &mut Ui, reg: &Registry) {
    let ink = rgb(0x2B2520);
    let stuffs = [(Stuff::Paper, "Paper"), (Stuff::Leather, "Leather"), (Stuff::Canvas, "Canvas"), (Stuff::Wood, "Wood"), (Stuff::Stone, "Stone"), (Stuff::Hide, "Hide"), (Stuff::Brass, "Brass"), (Stuff::Cloth, "Cloth")];
    for (i, (st, name)) in stuffs.iter().enumerate() {
        let r = Rect::new(30.0 + (i % 4) as f32 * 150.0, 24.0 + (i / 4) as f32 * 118.0, 130.0, 92.0);
        ui.stuff(r, *st).lift(4.0).thick(if i % 2 == 0 { 0.0 } else { 5.0 }).seed(i as u32 + 3).tint(if *st == Stuff::Cloth { rgb(0x8E2F2A) } else { [255; 4] }).curl(if *st == Stuff::Paper { 0.8 } else { 0.0 }).radius(if *st == Stuff::Brass { 8.0 } else { 2.0 }).draw();
        let c = if matches!(st, Stuff::Leather | Stuff::Stone | Stuff::Cloth) { rgb(0xF3ECDB) } else { ink }; ui.write(r.x + 12.0, r.y + 8.0, name, Typeface::Fell, 20.0, c);
    }
    let edges = [(Edge::Straight, "Straight"), (Edge::Deckle, "Deckle"), (Edge::Torn, "Torn"), (Edge::Jagged, "Jagged"), (Edge::Stitched, "Stitched"), (Edge::Chipped, "Chipped"), (Edge::Notched, "Notched"), (Edge::Dotted, "Dotted")];
    for (i, (e, name)) in edges.iter().enumerate() {
        let r = Rect::new(650.0 + (i % 4) as f32 * 152.0, 24.0 + (i / 4) as f32 * 118.0, if *e == Edge::Notched { 30.0 } else { 130.0 }, 92.0);
        let st = match e { Edge::Stitched => Stuff::Leather, Edge::Chipped => Stuff::Stone, Edge::Notched => Stuff::Cloth, _ => Stuff::Paper };
        ui.stuff(r, st).edge(*e).lift(3.0).seed(i as u32 * 5 + 1).tint(if st == Stuff::Cloth { rgb(0x8E2F2A) } else { [255; 4] }).rot(if *e == Edge::Torn { -0.04 } else { 0.0 }).draw();
        ui.write(r.x + if *e == Edge::Notched { 40.0 } else { 12.0 }, r.y + 30.0, name, Typeface::TextItalic, 15.0, if matches!(st, Stuff::Leather | Stuff::Stone) || *e == Edge::Notched { rgb(0xF3ECDB) } else { ink });
    }
    // A page with type, ink and drawings.
    let page = Rect::new(30.0, 270.0, 600.0, 420.0); ui.stuff(page, Stuff::Paper).edge(Edge::Deckle).lift(5.0).thick(6.0).curl(0.6).seed(11).draw();
    ui.write(page.x + 26.0, page.y + 16.0, "Wolves hunt at night", Typeface::Fell, 30.0, ink);
    ui.write(page.x + 26.0, page.y + 56.0, "What you hunted by day now hunts you after dark.", Typeface::Text, 17.0, ink);
    ui.write(page.x + 26.0, page.y + 80.0, "Because you killed nine wolves in the paleleaf wood.", Typeface::TextItalic, 16.0, rgba(0x2B2520, 0.75));
    ui.write(page.x + 26.0, page.y + 104.0, "Laws 17 active", Typeface::FellSc, 14.0, ink); ui.write(page.x + 170.0, page.y + 102.0, "0123456789 Bold face", Typeface::TextBold, 16.0, ink);
    ui.hand(page.x + 330.0, page.y + 150.0, "34 trees. I counted.", Typeface::Note, 24.0, rgba(0x3A2E5C, 0.9), 1.0, 3);
    ui.hand(page.x + 330.0, page.y + 182.0, "Then I will bake tonight.", Typeface::Hand, 17.5, ink, 1.0, 8);
    let kinds = [(InkKind::Ink, "ink"), (InkKind::Pencil, "pencil"), (InkKind::Wet, "wet"), (InkKind::Crayon, "crayon"), (InkKind::Thread, "thread"), (InkKind::Stitch, "stitch"), (InkKind::Gold, "gold"), (InkKind::Carve, "carve")];
    for (i, (k, name)) in kinds.iter().enumerate() {
        let y = page.y + 146.0 + i as f32 * 26.0; let col = match k { InkKind::Thread | InkKind::Stitch => rgb(0x9A2A1F), InkKind::Gold => rgb(0xC9A24A), InkKind::Crayon => rgb(0x3A5C9A), _ => ink };
        let pen = Pen::new(*k, if matches!(k, InkKind::Thread | InkKind::Stitch | InkKind::Crayon) { 3.0 } else { 1.6 }, col).seed(i as u32 + 1);
        ui.stroke_path(&pen, &[[page.x + 30.0, y], [page.x + 80.0, y - 8.0], [page.x + 130.0, y + 6.0], [page.x + 180.0, y - 4.0], [page.x + 230.0, y]]); ui.write(page.x + 244.0, y - 12.0, name, Typeface::TextItalic, 14.0, rgba(0x2B2520, 0.7));
    }
    let wolf = Thing::creature(Sym::new("wolf")); let subjects = [Sketch::of_thing(wolf, reg), Sketch::Tree(TreeShape::Round), Sketch::Moon, Sketch::Block(Shape::Cube), Sketch::of_thing(Thing::creature(Sym::new("fenhen")), reg), Sketch::Flame, Sketch::House, Sketch::of_thing(Thing::item(Sym::new("pick")), reg), Sketch::Tree(TreeShape::Cone), Sketch::Bread];
    for (i, sk) in subjects.iter().enumerate() { let r = Rect::new(page.x + 300.0 + (i % 5) as f32 * 58.0, page.y + 222.0 + (i / 5) as f32 * 92.0, 56.0, 80.0); ui.sketch(r, sk, &Pen::ink(1.2).seed(i as u32 + 2)); }
    ui.sketch(Rect::new(page.x + 40.0, page.y + 356.0 - 0.0 - 0.0 - 0.0, 60.0, 56.0), &Sketch::of_thing(wolf, reg), &Pen::pencil(1.3).progress(0.6));
    // Wax, ribbon, stains, light.
    ui.seal([700.0, 330.0], 22.0, rgb(0x8A2B22), 4, 1.0); ui.seal([770.0, 330.0], 22.0, rgb(0x8A2B22), 9, 0.0); ui.seal([840.0, 330.0], 16.0, rgb(0x27365E), 2, 1.0);
    ui.blot(Rect::new(900.0, 300.0, 90.0, 60.0), rgba(0x9A2A1F, 0.55), 0.2, 3); ui.blot(Rect::new(1010.0, 300.0, 90.0, 60.0), rgba(0x2B2520, 0.5), 0.8, 5); ui.light(Rect::new(1120.0, 290.0, 110.0, 80.0), rgba(0xFFD9A0, 0.6), 0.9, 2);
    // A belt and a board.
    let belt = Rect::new(660.0, 400.0, 580.0, 54.0); ui.stuff(belt, Stuff::Leather).edge(Edge::Stitched).radius(6.0).lift(4.0).thick(3.0).seed(21).draw();
    ui.stuff(Rect::new(1196.0, 408.0, 30.0, 38.0), Stuff::Brass).radius(6.0).lift(2.0).thick(1.5).draw();
    let board = Rect::new(660.0, 490.0, 300.0, 60.0); ui.with_rot(-0.03, board.center(), |ui| { ui.stuff(board, Stuff::Wood).radius(3.0).lift(6.0).thick(5.0).seed(8).draw(); ui.carve(board.x + 24.0, board.y + 10.0, "World History", Typeface::Fell, 28.0, rgb(0x3A2A1C), rgba(0xF6E7C8, 0.55)); });
    let slate = Rect::new(990.0, 480.0, 250.0, 90.0); ui.stuff(slate, Stuff::Stone).edge(Edge::Chipped).radius(4.0).lift(5.0).thick(6.0).seed(5).draw(); ui.carve(slate.x + 20.0, slate.y + 26.0, "Warm Hands", Typeface::Fell, 26.0, rgb(0x2A2E33), rgba(0xDDE3E8, 0.5));
    let roll = Rect::new(660.0, 590.0, 580.0, 100.0); ui.stuff(roll, Stuff::Canvas).edge(Edge::Stitched).radius(4.0).lift(5.0).thick(4.0).seed(13).draw();
    for i in 0..6 { let pr = Rect::new(roll.x + 20.0 + i as f32 * 92.0, roll.y + 22.0, 80.0, 62.0); ui.stuff(pr, Stuff::Canvas).edge(Edge::Stitched).sides(SIDE_LEFT | SIDE_RIGHT | SIDE_BOTTOM).tint(rgb(0xE9E0CC)).seed(40 + i).lift(1.0).draw(); }
}

/// Speech in the world: every mood and kind, near and far, over the villagers of the backdrop.
fn scraps(ui: &mut Ui) {
    let mk = |text: &'static str, mood: Mood, kind: ScrapKind, distance: f32, progress: f32, age: f32, seed: u32| Scrap { text, mood, progress, distance, seed, kind, age, alpha: 1.0 };
    let list = [
        (mk("You were out past the stones again. The wolves are louder this week.", Mood::Content, ScrapKind::Said, 3.0, 1.0, 5.0, 3), [250.0, 300.0]),
        (mk("That was MY bread. Give it back!", Mood::Anger, ScrapKind::Said, 3.0, 1.0, 0.2, 7), [560.0, 250.0]),
        (mk("Something is moving in the paleleaf wood.", Mood::Fear, ScrapKind::Said, 3.0, 1.0, 5.0, 12), [840.0, 280.0]),
        (mk("He did not come back from the fen.", Mood::Sorrow, ScrapKind::Said, 3.0, 1.0, 5.0, 5), [1100.0, 250.0]),
        (mk("The fenhens laid twelve eggs today!", Mood::Joy, ScrapKind::Said, 3.0, 1.0, 0.4, 9), [250.0, 520.0]),
        (mk("The moon is a god. It watches the valley.", Mood::Awe, ScrapKind::Said, 3.0, 1.0, 5.0, 21), [560.0, 500.0]),
        (mk("Warm hands, bright stone, turn", Mood::Curiosity, ScrapKind::Spell, 3.0, 1.0, 0.45, 14), [850.0, 520.0]),
        (mk("I drew a wolf", Mood::Joy, ScrapKind::Child, 3.0, 1.0, 5.0, 2), [1100.0, 500.0]),
        (mk("they say Osk's fire called them", Mood::Content, ScrapKind::Overheard, 8.0, 1.0, 5.0, 6), [250.0, 680.0]),
        (mk("Then I will bake tonight. Osk will laugh at me", Mood::Content, ScrapKind::Said, 3.0, 0.55, 1.0, 8), [560.0, 680.0]),
        (mk("You were out past the stones again, the wolves", Mood::Content, ScrapKind::Said, 11.0, 1.0, 5.0, 3), [860.0, 680.0]),
        (mk("You were out past the stones again", Mood::Content, ScrapKind::Said, 20.0, 1.0, 5.0, 3), [1120.0, 680.0]),
    ];
    for (s, mouth) in list { ui.speech_scrap(&s, mouth); ui.fill(Rect::new(mouth[0] - 2.0, mouth[1] - 2.0, 4.0, 4.0), 2.0, rgba(0xFFFFFF, 0.5)); }
}
