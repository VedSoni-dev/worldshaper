//! The checks of docs/design/ui.md that apply to the in-game interface, run against a believable world.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use ws_types::*;
use ws_ui::*;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
thread_local! { static COUNT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { if COUNT.try_with(|c| c.get()).unwrap_or(false) { ALLOCS.fetch_add(1, Ordering::Relaxed); }
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { unsafe { System.dealloc(p, l) } }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { if COUNT.try_with(|c| c.get()).unwrap_or(false) { ALLOCS.fetch_add(1, Ordering::Relaxed); }
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator] static A: Counting = Counting;

struct Rig { ui: Ui, g: GameUi, snap: Snapshot, app: AppSettings, actions: Vec<UiAction> }
/// The Plain style is v1, pixel for pixel: the tests that click at fixed places were written against it.
fn rig() -> Rig { rig_in(UiStyle::Plain) }
fn valley() -> Rig { rig_in(UiStyle::Valley) }
fn rig_in(style: UiStyle) -> Rig {
    let reg = Arc::new(ws_content::content().registry.clone()); let (hud, mut snap) = demo::world(&reg); snap.hud = Arc::new(hud);
    let mut g = GameUi::new(); g.set_registry(reg); let mut ui = Ui::new(); ui.set_style(style);
    Rig { ui, g, snap, app: AppSettings { last_world: "Hollow Vale".into(), plain_ui: style == UiStyle::Plain, ..Default::default() }, actions: Vec::new() }
}
const STYLES: [UiStyle; 2] = [UiStyle::Plain, UiStyle::Valley];
fn input(mouse: [f32; 2], down: bool, pressed: bool, released: bool, keys: &[UiKey], text: &str) -> UiInput {
    UiInput { size: [1280.0, 720.0], scale: 2.0, dt: 1.0 / 60.0, mouse, down: [down, false, false], pressed: [pressed, false, false], released: [released, false, false], keys: keys.to_vec(), text: text.into(), ..Default::default() }
}
impl Rig {
    fn step(&mut self, i: &UiInput) { self.ui.begin_frame(i, &A11y::from_settings(&self.app)); let a = self.g.frame(&mut self.ui, &self.snap, &self.app); self.actions.extend(a); self.ui.end_frame(); }
    fn idle(&mut self, n: usize) { let i = input([-10.0, -10.0], false, false, false, &[], ""); for _ in 0..n { self.step(&i); } }
    fn key(&mut self, k: UiKey) { self.step(&input([-10.0, -10.0], false, false, false, &[k], "")); }
    fn click(&mut self, x: f32, y: f32) { self.step(&input([x, y], false, false, false, &[], "")); self.step(&input([x, y], true, true, false, &[], "")); self.step(&input([x, y], false, false, true, &[], "")); self.step(&input([x, y], false, false, false, &[], "")); }
    fn commands(&self) -> Vec<&Command> { self.actions.iter().filter_map(|a| if let UiAction::Command(c) = a { Some(c) } else { None }).collect() }
    fn hud_mut(&mut self, f: impl FnOnce(&mut HudView)) { let mut h = (*self.snap.hud).clone(); f(&mut h); self.snap.hud = Arc::new(h); }
}

#[test]
fn hud_frames_allocate_nothing_and_are_fast() { for style in STYLES {
    let mut r = rig_in(style); r.hud_mut(|h| { h.talk = None; h.breath = Some(140); });
    r.g.event(&RenderEvent::Toast { title: "Wolves hunt at night".into(), text: "because you killed 9 wolves".into(), icon: Sym::new("deed"), entry: EntryId(15) });
    r.g.event(&RenderEvent::Toast { title: "Picked up".into(), text: "3 paleleaf logs".into(), icon: Sym::NONE, entry: EntryId(0) });
    let i = input([640.0, 300.0], false, false, false, &[], ""); let a11y = A11y::from_settings(&r.app);
    for _ in 0..120 { r.step(&i); }
    let before = ALLOCS.load(Ordering::Relaxed); COUNT.with(|c| c.set(true)); let t = std::time::Instant::now(); let mut draws = 0;
    for _ in 0..600 { r.ui.begin_frame(&i, &a11y); let a = r.g.frame(&mut r.ui, &r.snap, &r.app); assert!(a.is_empty()); draws = r.ui.end_frame().draw.items.len(); }
    let ms = t.elapsed().as_secs_f64() * 1000.0 / 600.0; COUNT.with(|c| c.set(false)); let n = ALLOCS.load(Ordering::Relaxed) - before;
    println!("HUD {style:?}: {ms:.4} ms/frame, {draws} draws, {n} allocations in 600 frames");
    assert_eq!(n, 0, "the {style:?} HUD must not allocate after warm-up"); assert!(draws <= 700, "{draws} instances"); assert!(ms < 0.3, "{ms} ms");
} }

#[test]
fn largest_screens_stay_inside_the_budget() {
    for style in STYLES { for o in [Overlay::History, Overlay::Pack, Overlay::Craft, Overlay::Fuse, Overlay::Describe, Overlay::Spells, Overlay::Catalogue, Overlay::Sky, Overlay::WriteLaw, Overlay::Options, Overlay::Map, Overlay::Talk, Overlay::Pause, Overlay::Death] {
        let mut r = rig_in(style); if matches!(o, Overlay::Catalogue | Overlay::Sky | Overlay::WriteLaw) { r.hud_mut(|h| h.mode = GameMode::Creative); }
        r.g.open(o); r.idle(60);
        let i = input([640.0, 300.0], false, false, false, &[], ""); let mut draws = 0;
        // Best of five rounds: a busy machine slows some rounds, a slow screen slows all of them. The budget itself is unchanged.
        let mut ms = f64::MAX;
        for _ in 0..5 {
            let t = std::time::Instant::now();
            for _ in 0..200 { r.ui.begin_frame(&i, &A11y::default()); r.g.frame(&mut r.ui, &r.snap, &r.app); draws = r.ui.end_frame().draw.items.len(); }
            ms = ms.min(t.elapsed().as_secs_f64() * 1000.0 / 200.0);
            if ms < 0.5 { break; }
        }
        println!("{style:?} {o:?}: {ms:.4} ms/frame, {draws} draws");
        // docs/ART_UI.md: each screen under 0.5 ms.
        assert!(ms < 0.5 && draws < 4000, "{style:?} {o:?}: {ms} ms, {draws} draws");
    } }
}

#[test]
fn same_input_twice_draws_the_same_and_reduce_motion_makes_no_springs() {
    for style in STYLES {
    let run = |reduce: bool| -> (String, usize) {
        let mut r = rig_in(style); r.app.reduce_motion = reduce; r.g.open(Overlay::Pack); r.idle(5); r.click(548.0, 396.0); r.key(UiKey::Right); r.idle(3); r.g.open(Overlay::History); r.idle(7); r.key(UiKey::Down); r.idle(4);
        (format!("{:?}", r.ui.draw_list().items), r.ui.spring_count())
    };
    let (a, _) = run(false); let (b, _) = run(false); assert!(a == b, "two identical runs differ");
    let (c, springs) = run(true); let (d, _) = run(true); assert!(c == d); assert_eq!(springs, 0, "Reduce Motion must not create springs");
    }
}

#[test]
fn every_overlay_is_reachable_by_keys_and_escape_leads_out() {
    for style in STYLES { for o in [Overlay::Pause, Overlay::Pack, Overlay::Craft, Overlay::Fuse, Overlay::Describe, Overlay::Spells, Overlay::Catalogue, Overlay::Sky, Overlay::WriteLaw, Overlay::Talk, Overlay::History, Overlay::Map, Overlay::Options, Overlay::Settings] {
        if style == UiStyle::Plain && matches!(o, Overlay::Catalogue | Overlay::Sky | Overlay::WriteLaw) { continue; }
        let mut r = rig_in(style); if matches!(o, Overlay::Catalogue | Overlay::Sky | Overlay::WriteLaw) { r.hud_mut(|h| h.mode = GameMode::Creative); }
        if o == Overlay::Spells { r.hud_mut(|h| for v in h.gifts.iter_mut() { v.level = 2; }); }
        r.g.open(o); r.idle(30);
        r.key(UiKey::Down); r.idle(1);
        let all: Vec<Id> = r.ui.focusables().iter().map(|f| f.0).collect(); assert!(!all.is_empty(), "{o:?} has nothing to focus");
        let mut seen = std::collections::HashSet::new(); let mut seed = 12345u32;
        // A bot with only the four direction keys: sweeps, then wanders.
        // Sweeps as long as the longest list on the screen, then a wander.
        let sweep = all.len() + 20; let plan = [(UiKey::Down, sweep), (UiKey::Right, 8), (UiKey::Down, sweep), (UiKey::Up, sweep), (UiKey::Left, 8), (UiKey::Up, sweep), (UiKey::Right, 8), (UiKey::Down, sweep)];
        let script: Vec<UiKey> = plan.iter().flat_map(|(k, n)| std::iter::repeat_n(*k, *n)).collect();
        for step in 0..script.len() + 800 {
            if r.ui.typing() { r.key(UiKey::Tab); }
            let k = if step < script.len() { script[step] } else { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); [UiKey::Down, UiKey::Right, UiKey::Up, UiKey::Left][(seed >> 24) as usize % 4] };
            r.key(k); seen.insert(r.ui.focused());
        }
        let now: Vec<Id> = r.ui.focusables().iter().map(|f| f.0).collect();
        let missed = now.iter().filter(|id| !seen.contains(id)).count();
        if missed > 0 { for f in r.ui.focusables().iter().filter(|f| !seen.contains(&f.0)) { println!("  unreached {:?}", f.1); } }
        println!("{style:?} {o:?}: {} focusable, {} never reached", now.len(), missed);
        assert!(missed * 12 <= now.len(), "{style:?} {o:?}: {missed} of {} widgets cannot be reached with direction keys", now.len());
        let mut presses = 0; while r.g.overlay() != Overlay::None && presses < 6 { r.key(UiKey::Escape); r.idle(1); presses += 1; }
        assert!(presses <= 4 && r.g.overlay() == Overlay::None, "{style:?} {o:?}: Esc did not lead back to the game in 4 presses");
    } }
}

#[test]
fn the_book_offers_the_right_way_back_for_each_status() {
    // Laws tab lists newest first: Wolves (Active), Glass wolves (Active), Moon (Locked), Paleleaf (Reverted), Water (Locked).
    let law_row = |i: usize| (400.0, 246.0 + 23.0 + 46.0 * i as f32);
    let open_law = |i: usize| { let mut r = rig(); r.g.open(Overlay::History); r.idle(30); r.click(376.0, 178.0); let (x, y) = law_row(i); r.click(x, y); r.idle(4); r };
    // Active: Lock is immediate, Revert asks first.
    let mut r = open_law(0); r.click(810.0, 580.0);
    assert!(r.commands().contains(&&Command::LawStatus { law: LawId(5), status: LawStatus::Locked }), "{:?}", r.commands());
    let mut r = open_law(0); r.click(712.0, 580.0); r.idle(20);
    assert!(r.commands().is_empty(), "Revert must ask before acting");
    r.key(UiKey::Escape); r.idle(10); assert!(r.commands().is_empty()); assert_eq!(r.g.overlay(), Overlay::History, "Esc closes only the question");
    r.click(712.0, 580.0); r.idle(20); r.click(798.0, 390.0); // the Revert button of the modal
    assert_eq!(r.commands(), vec![&Command::LawStatus { law: LawId(5), status: LawStatus::Reverted }]);
    // Locked: Unlock works, Revert is disabled.
    let mut r = open_law(2); r.click(812.0, 580.0); assert!(r.commands().is_empty(), "Revert on a locked law must do nothing: {:?}", r.commands());
    r.click(712.0, 580.0); assert_eq!(r.commands(), vec![&Command::LawStatus { law: LawId(3), status: LawStatus::Active }]);
    // Reverted: Restore.
    let mut r = open_law(3); r.click(712.0, 580.0); assert_eq!(r.commands(), vec![&Command::LawStatus { law: LawId(2), status: LawStatus::Active }]);
}

#[test]
fn reverting_can_take_dependent_laws_along_only_when_ticked() {
    // Glass wolves (entry 12) is a cause of Wolves hunt at night, so reverting it offers that one too.
    let mut r = rig(); r.g.open(Overlay::History); r.idle(30); r.click(376.0, 178.0); r.click(400.0, 246.0 + 23.0 + 46.0); r.idle(4);
    r.click(712.0, 580.0); r.idle(20);
    let toggles: Vec<Rect> = r.ui.focusables().iter().map(|f| f.1).filter(|x| x.w > 300.0 && (x.h - 36.0).abs() < 1.5).collect(); assert_eq!(toggles.len(), 1, "one dependent law is offered");
    let buttons: Vec<Rect> = r.ui.focusables().iter().map(|f| f.1).filter(|x| x.w < 200.0 && (x.h - 36.0).abs() < 1.5).collect(); let revert = buttons.iter().max_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    let c = revert.center(); r.click(c[0], c[1]);
    assert_eq!(r.commands(), vec![&Command::LawStatus { law: LawId(4), status: LawStatus::Reverted }], "unticked dependents stay");
    let mut r = rig(); r.g.open(Overlay::History); r.idle(30); r.click(376.0, 178.0); r.click(400.0, 246.0 + 23.0 + 46.0); r.idle(4); r.click(712.0, 580.0); r.idle(20);
    let t = toggles[0].center(); r.click(t[0], t[1]); r.idle(4);
    let buttons: Vec<Rect> = r.ui.focusables().iter().map(|f| f.1).filter(|x| x.w < 200.0 && (x.h - 36.0).abs() < 1.5).collect(); let c = buttons.iter().max_by(|a, b| a.x.total_cmp(&b.x)).unwrap().center(); r.click(c[0], c[1]);
    assert_eq!(r.commands(), vec![&Command::LawStatus { law: LawId(4), status: LawStatus::Reverted }, &Command::LawStatus { law: LawId(5), status: LawStatus::Reverted }]);
}

#[test]
fn pack_fuse_talk_and_options_emit_the_expected_commands() {
    // Pick up bag slot 9 and put it on bag slot 16 (empty): one MoveStack with the whole stack.
    let mut r = rig(); r.g.open(Overlay::Pack); r.idle(30); r.click(548.0, 396.0); r.click(548.0 + 52.0 * 7.0, 396.0);
    assert_eq!(r.commands(), vec![&Command::MoveStack { from: 9, to: 16, count: 23 }]);
    // Fuse: shift-click two things, then Fuse.
    let mut r = rig(); r.g.open(Overlay::Fuse); r.idle(30);
    for (x, y) in [(548.0 + 52.0 * 8.0, 396.0), (548.0 + 52.0 * 2.0, 448.0)] { let mut i = input([x, y], false, false, false, &[], ""); i.shift = true; r.step(&i); i.down[0] = true; i.pressed[0] = true; r.step(&i); i.down[0] = false; i.pressed[0] = false; i.released[0] = true; r.step(&i); }
    r.idle(4); let fuse = r.ui.focusables().iter().map(|f| f.1).find(|x| x.w == 120.0 && x.h == 36.0).expect("Fuse button"); let c = fuse.center(); r.click(c[0], c[1]);
    assert_eq!(r.commands(), vec![&Command::Fuse { a: 17, b: 20, binder: 255 }]);
    // Talk: typed words go to the villager; a quick reply by its digit.
    let mut r = rig(); r.g.open(Overlay::Talk); r.idle(30); r.click(760.0, 662.0); r.step(&input([760.0, 662.0], false, false, false, &[], "The moon is a god")); r.key(UiKey::Enter);
    assert_eq!(r.commands(), vec![&Command::Say { to: EntityId(40), words: "The moon is a god".into() }]);
    let mut r = rig(); r.g.open(Overlay::Talk); r.idle(30); r.key(UiKey::Digit(4)); assert_eq!(r.commands(), vec![&Command::Say { to: EntityId(40), words: "Goodbye".into() }]);
    // World Options: edits are staged and leave as one batch.
    let mut r = rig(); r.g.open(Overlay::Options); r.idle(30);
    let toggles: Vec<Rect> = r.ui.focusables().iter().map(|f| f.1).filter(|x| x.w > 400.0 && x.h == 36.0).collect(); assert!(toggles.len() >= 3);
    for t in toggles.iter().rev().take(2) { r.click(t.right() - 20.0, t.y + 18.0); }
    assert!(r.commands().is_empty(), "nothing is sent before Apply");
    let apply = r.ui.focusables().iter().map(|f| f.1).find(|x| x.w == 120.0 && x.h == 36.0).expect("Apply"); let c = apply.center(); r.click(c[0], c[1]);
    assert_eq!(r.commands().len(), 1); assert!(matches!(r.commands()[0], Command::SetOptions(s) if ws_ui::game::changed_options(s, &r.snap.hud.settings) == 2));
}

#[test]
fn hostile_text_cannot_break_a_screen() {
    let evil = format!("<b>{}\u{202E}\u{0}\n\t{{markup}} [link](x) %s {}", "W".repeat(6000), "\u{1F43A}\u{0301}".repeat(1200));
    for style in STYLES { for o in [Overlay::None, Overlay::Pack, Overlay::Craft, Overlay::Fuse, Overlay::Describe, Overlay::Talk, Overlay::History, Overlay::Map, Overlay::Pause, Overlay::Death, Overlay::Spells] {
        let mut r = rig_in(style); r.app.last_world = evil.clone(); r.app.captions = true; r.g.set_offer(Some(Offer { worth: u32::MAX, offered: 0, wonder: u16::MAX, lines: vec![evil.clone(); 9], things: vec![(Thing::block(Sym::new("no-such-thing")), u16::MAX); 40] }));
        r.hud_mut(|h| { h.target_name = evil.clone(); h.target_note = evil.clone(); h.hint = evil.clone(); h.biome = evil.clone();
            if let Some(t) = &mut h.talk { t.name = evil.clone(); t.job = evil.clone(); t.lines.push((false, evil.clone())); t.chips = vec![evil.clone(); 9]; t.beliefs.push((evil.clone(), 255)); }
            let mut hist = (*h.history).clone(); for e in &mut hist { e.title = evil.clone(); e.text = evil.clone(); e.cause.line = evil.clone(); e.cause.actor = evil.clone(); e.cause.counts.push((evil.clone(), u32::MAX)); e.cause.from.push(EntryId(9999)); } h.history = Arc::new(hist);
            for l in &mut h.laws { l.name = evil.clone(); l.text = evil.clone(); } for p in &mut h.pressures { p.title = evil.clone(); p.hint = evil.clone(); p.pct = 255; }
            for s in &mut h.spells { s.name = evil.clone(); s.lore = evil.clone(); } for v in h.gifts.iter_mut() { v.level = 3; v.can = evil.clone(); v.hint = evil.clone(); } h.wonder = u16::MAX; h.slots.truncate(3); h.selected = 200; h.spell = 99; h.hp_max = 0; h.food_max = 0; h.sway_max = 0; });
        r.g.event(&RenderEvent::Toast { title: evil.clone(), text: evil.clone(), icon: Sym::new("deed"), entry: EntryId(4) }); r.g.event(&RenderEvent::Toast { title: evil.clone(), text: evil.clone(), icon: Sym::NONE, entry: EntryId(0) }); r.g.event(&RenderEvent::Bubble { who: EntityId(3), text: evil.clone(), mood: Mood::Anger });
        r.g.open(o); r.g.show_gift(Gift::Voice, 3); r.idle(20); r.click(400.0, 300.0); r.click(712.0, 580.0); r.step(&input([640.0, 330.0], false, false, false, &[], &evil[..400])); r.idle(5);
        let items = &r.ui.draw_list().items; let glyphs = items.iter().filter(|d| matches!(d, Draw::Glyph { .. })).count();
        // Where do the glyphs sit? Runaway text shows up as one very long row.
        let mut rows = std::collections::BTreeMap::new(); for d in items.iter() { if let Draw::Glyph { r, .. } = d { *rows.entry((r.y / 8.0) as i32).or_insert(0usize) += 1; } }
        let worst = rows.iter().max_by_key(|x| *x.1).map(|x| (*x.0 * 8, *x.1));
        println!("{style:?} {o:?} (now {:?}): {} draws, {glyphs} glyphs, busiest row {worst:?}", r.g.overlay(), items.len());
        assert!(items.len() < 9000, "{style:?} {o:?}: {} draws", items.len());
    } }
}

// ---------- The valley style ----------
fn is_material(d: &Draw) -> bool { matches!(d, Draw::Sheet { .. } | Draw::Ink { .. } | Draw::Blot { .. } | Draw::Seal { .. } | Draw::Mark { .. } | Draw::Vignette { .. }) }
fn buttons(r: &Rig, min_y: f32) -> Vec<Rect> { let mut v: Vec<Rect> = r.ui.focusables().iter().map(|f| f.1).filter(|x| x.h > 33.0 && x.h < 45.0 && x.y > min_y && x.w < 260.0).collect(); v.sort_by(|a, b| a.x.total_cmp(&b.x)); v }

#[test]
fn plain_is_the_old_vocabulary_and_the_valley_is_made_of_things() {
    for o in [Overlay::None, Overlay::Pack, Overlay::History, Overlay::Talk, Overlay::Pause, Overlay::Map] {
        let mut p = rig(); p.g.open(o); p.idle(30); assert!(!p.ui.draw_list().items.iter().any(is_material), "Plain {o:?} must draw with the v1 items only");
        let mut v = valley(); v.g.open(o); v.idle(30); let items = &v.ui.draw_list().items;
        let sheets = items.iter().filter(|d| matches!(d, Draw::Sheet { .. })).count(); let ink = items.iter().filter(|d| matches!(d, Draw::Ink { .. })).count();
        println!("valley {o:?}: {sheets} sheets, {ink} ink strokes"); assert!(ink > 10 && (sheets > 0 || o == Overlay::None || o == Overlay::Pause), "{o:?}: {sheets} sheets, {ink} strokes");
        assert!(ink <= INK_FRAME_CURVES);
    }
    // Switching while playing swaps the atlas whole.
    let mut r = valley(); r.g.open(Overlay::History); r.idle(10); r.app.plain_ui = true; r.idle(2); assert!(!r.ui.draw_list().items.iter().any(is_material));
    r.app.plain_ui = false; r.idle(2); assert!(r.ui.draw_list().items.iter().any(is_material));
}

#[test]
fn the_valley_book_seals_and_strikes_laws() {
    // Ribbons hang off the right edge; the Laws one is second. Rows are 53 pt apart.
    let open_law = |i: usize| { let mut r = valley(); r.g.open(Overlay::History); r.idle(40); r.click(1108.0, 174.0); r.idle(4); r.click(397.0, 222.0 + 53.0 * i as f32); r.idle(8); r };
    let mut r = open_law(0); let b = buttons(&r, 520.0); assert!(b.len() >= 3, "strike, seal, pin: {b:?}");
    let c = b[1].center(); r.click(c[0], c[1]); assert_eq!(r.commands(), vec![&Command::LawStatus { law: LawId(5), status: LawStatus::Locked }]);
    let mut r = open_law(0); let c = buttons(&r, 520.0)[0].center(); r.click(c[0], c[1]); r.idle(20); assert!(r.commands().is_empty(), "striking a law out must ask first");
    r.key(UiKey::Escape); r.idle(10); assert!(r.commands().is_empty()); assert_eq!(r.g.overlay(), Overlay::History);
    // A sealed law: the seal can be broken, and it cannot be struck while sealed.
    let mut r = open_law(2); let b = buttons(&r, 520.0); let c = b[1].center(); r.click(c[0], c[1]); assert!(r.commands().is_empty(), "{:?}", r.commands());
    let c = b[0].center(); r.click(c[0], c[1]); assert_eq!(r.commands(), vec![&Command::LawStatus { law: LawId(3), status: LawStatus::Active }]);
    // A struck law can be written back.
    let mut r = open_law(3); let c = buttons(&r, 520.0)[0].center(); r.click(c[0], c[1]); assert_eq!(r.commands(), vec![&Command::LawStatus { law: LawId(2), status: LawStatus::Active }]);
}

#[test]
fn gifts_gate_the_making_pages_quietly_and_creative_has_everything() {
    // Not earned: the page is there, nothing on it can be pressed, and nothing is sent.
    for (o, g) in [(Overlay::Fuse, Gift::Joining), (Overlay::Describe, Gift::Imagining), (Overlay::Spells, Gift::Spellcraft)] {
        let mut r = valley(); r.hud_mut(|h| for v in h.gifts.iter_mut() { if v.gift == g { v.level = 0; } }); r.g.open(o); r.idle(30);
        let n = buttons(&r, 150.0).iter().filter(|b| b.y < 600.0 && b.w > 60.0).count(); assert_eq!(n, 0, "{o:?} before its gift has {n} buttons");
        for (x, y) in [(640.0, 300.0), (700.0, 250.0), (880.0, 560.0), (560.0, 240.0)] { r.click(x, y); } r.step(&input([640.0, 300.0], false, false, false, &[UiKey::Enter], "a glass wolf")); r.idle(3);
        assert!(r.commands().iter().all(|c| !matches!(c, Command::Fuse { .. } | Command::Describe { .. } | Command::Cast { .. } | Command::LearnSpell { .. })), "{o:?}: {:?}", r.commands());
        assert_eq!(r.g.overlay(), o, "the quiet page stays open");
    }
    // Earned: describing sends the words.
    let mut r = valley(); r.g.open(Overlay::Describe); r.idle(30); r.click(600.0, 262.0); r.step(&input([600.0, 262.0], false, false, false, &[], "a glass wolf")); r.idle(3);
    let b = buttons(&r, 500.0); let c = b.last().expect("Make it").center(); r.click(c[0], c[1]); assert_eq!(r.commands(), vec![&Command::Describe { words: "a glass wolf".into() }]);
    // Creative: the tray gives one, or a stack with Shift; the sky and a law are yours.
    let creative = |o: Overlay| { let mut r = valley(); r.hud_mut(|h| h.mode = GameMode::Creative); r.g.open(o); r.idle(30); r };
    let mut r = creative(Overlay::Catalogue); r.click(307.0, 222.0); assert!(matches!(r.commands()[..], [Command::CreativeGive { count: 1, .. }]), "{:?}", r.commands());
    let mut i = input([362.0, 222.0], false, false, false, &[], ""); i.shift = true; r.step(&i); i.down[0] = true; i.pressed[0] = true; r.step(&i); i.down[0] = false; i.pressed[0] = false; i.released[0] = true; r.step(&i);
    assert!(matches!(r.commands()[..], [Command::CreativeGive { count: 1, .. }, Command::CreativeGive { count: 64, .. }]), "{:?}", r.commands());
    let mut r = creative(Overlay::WriteLaw); r.click(640.0, 250.0); r.step(&input([640.0, 250.0], false, false, false, &[], "wolves sleep when the bell rings")); r.idle(3);
    let c = buttons(&r, 400.0).last().expect("write it").center(); r.click(c[0], c[1]); assert_eq!(r.commands(), vec![&Command::WriteLaw { words: "wolves sleep when the bell rings".into() }]); assert_eq!(r.g.overlay(), Overlay::History);
    let mut r = creative(Overlay::Sky); let seg = r.ui.focusables().iter().map(|f| f.1).filter(|x| x.y > 380.0 && x.y < 470.0 && x.w < 120.0).max_by(|a, b| a.x.total_cmp(&b.x)).expect("weather words"); let c = seg.center(); r.click(c[0], c[1]);
    assert!(matches!(r.commands()[..], [Command::SetWeather(WeatherKind::Fog)]), "{:?}", r.commands());
    // In survival those pages do not exist.
    let mut r = valley(); r.g.open(Overlay::Pack); r.idle(20); let words = r.ui.focusables().len(); let mut c = creative(Overlay::Pack); c.idle(5); assert!(c.ui.focusables().len() > words, "creative adds its pages to the strip");
}

#[test]
fn a_gift_blooms_once_and_any_key_ends_it() {
    let big = |r: &Rig| r.ui.draw_list().items.iter().filter(|d| matches!(d, Draw::Blot { r, .. } if r.w > 900.0)).count();
    let mut r = valley(); r.hud_mut(|h| h.talk = None); r.idle(10); assert_eq!(big(&r), 0);
    r.hud_mut(|h| for v in h.gifts.iter_mut() { if v.gift == Gift::Kinship { v.level = 2; } }); r.idle(40); assert!(big(&r) > 0, "a gift rising must bloom");
    r.key(UiKey::Space); r.idle(70); assert_eq!(big(&r), 0, "a key ends it within a second or so");
    r.idle(30); assert_eq!(big(&r), 0, "and it does not come back");
    // Left alone it lasts about six seconds.
    let mut r = valley(); r.g.show_gift(Gift::Imagining, 1); r.idle(200); assert!(big(&r) > 0); r.idle(200); assert_eq!(big(&r), 0);
    // Wonder shows only when it changes.
    let jar = |r: &Rig| r.ui.draw_list().items.iter().filter(|d| matches!(d, Draw::Blot { add: true, .. })).count();
    let mut r = valley(); r.hud_mut(|h| { h.talk = None; h.sway = h.sway_max; }); r.idle(600); let quiet = jar(&r); r.hud_mut(|h| h.wonder += 3); r.idle(20); assert!(jar(&r) > quiet, "the jar of light appears when wonder changes");
}

#[test]
fn a_speech_scrap_is_one_function_for_the_world_and_the_page() {
    let mut s = Scribe::new(); s.begin(2.0); let mut out = Vec::new();
    for (mood, kind, distance) in [(Mood::Content, ScrapKind::Said, 0.0), (Mood::Anger, ScrapKind::Said, 4.0), (Mood::Fear, ScrapKind::Said, 0.0), (Mood::Sorrow, ScrapKind::Said, 12.0), (Mood::Awe, ScrapKind::Said, 0.0), (Mood::Joy, ScrapKind::Child, 0.0), (Mood::Content, ScrapKind::Overheard, 20.0), (Mood::Content, ScrapKind::Spell, 0.0)] {
        out.clear(); let scrap = Scrap { text: "The moon is a god. It watches the valley, and it has always watched the valley.", mood, progress: 0.6, distance, seed: 7, kind, age: 0.4, alpha: 1.0 };
        let r = s.speech_scrap(&scrap, [640.0, 360.0], [1280.0, 720.0], &mut out);
        assert!(r.x >= 0.0 && r.y >= 0.0 && r.right() <= 1280.0 && r.bottom() <= 720.0 && r.w > 40.0, "{mood:?}: {r:?}");
        assert!(matches!(out.first(), Some(Draw::Transform { .. })) && matches!(out.last(), Some(Draw::Transform { m }) if *m == IDENTITY), "a scrap resets the transform it sets");
        assert!(out.iter().filter(|d| matches!(d, Draw::Sheet { .. })).count() >= 2, "paper and its sliver"); assert!(out.len() < 400, "{} items", out.len());
        let first = format!("{out:?}"); out.clear(); s.speech_scrap(&scrap, [640.0, 360.0], [1280.0, 720.0], &mut out); assert_eq!(first, format!("{out:?}"), "same scrap, same drawing");
    }
    // Words write themselves: more progress, more marks. Far away, fewer letters survive.
    let marks = |s: &mut Scribe, progress: f32, distance: f32| { let mut out = Vec::new(); s.speech_scrap(&Scrap { text: "You were out past the fence again", mood: Mood::Content, progress, distance, seed: 3, kind: ScrapKind::Said, age: 2.0, alpha: 1.0 }, [600.0, 400.0], [1280.0, 720.0], &mut out); out.iter().filter(|d| matches!(d, Draw::Mark { .. })).count() };
    assert!(marks(&mut s, 0.3, 0.0) < marks(&mut s, 1.0, 0.0)); assert!(marks(&mut s, 1.0, 30.0) < marks(&mut s, 1.0, 0.0));
    // Hostile text stays a small scrap.
    let evil = format!("{}\u{202E}\n{}", "W".repeat(5000), "\u{1F43A}".repeat(900)); let mut out = Vec::new(); let r = s.speech_scrap(&Scrap { text: &evil, mood: Mood::Anger, progress: 1.0, distance: 0.0, seed: 1, kind: ScrapKind::Said, age: 0.1, alpha: 1.0 }, [10.0, 10.0], [1280.0, 720.0], &mut out);
    assert!(out.len() < 600 && r.w <= 1280.0 && r.h < 300.0, "{} items, {r:?}", out.len());
}

#[test]
fn enter_wakes_the_dead_without_a_focused_button() { for style in STYLES {
    let mut r = rig_in(style); r.snap.player.dead = true; r.g.event(&RenderEvent::Died);
    // the hand is on the mouse: no button has the focus
    let still = input([300.0, 300.0], false, false, false, &[], ""); for _ in 0..240 { r.step(&still); }
    r.step(&input([300.0, 300.0], false, false, false, &[UiKey::Enter], ""));
    assert!(r.actions.iter().any(|a| matches!(a, UiAction::Command(Command::Respawn))), "{style:?}: Enter does nothing on the death page");
} }
