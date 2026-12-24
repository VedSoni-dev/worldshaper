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
fn rig() -> Rig {
    let reg = Arc::new(ws_content::content().registry.clone()); let (hud, mut snap) = demo::world(&reg); snap.hud = Arc::new(hud);
    let mut g = GameUi::new(); g.set_registry(reg);
    Rig { ui: Ui::new(), g, snap, app: AppSettings { last_world: "Hollow Vale".into(), ..Default::default() }, actions: Vec::new() }
}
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
fn hud_frames_allocate_nothing_and_are_fast() {
    let mut r = rig(); r.hud_mut(|h| h.talk = None);
    r.g.event(&RenderEvent::Toast { title: "Wolves hunt at night".into(), text: "because you killed 9 wolves".into(), icon: Sym::new("deed"), entry: EntryId(15) });
    r.g.event(&RenderEvent::Toast { title: "Picked up".into(), text: "3 paleleaf logs".into(), icon: Sym::NONE, entry: EntryId(0) });
    let i = input([640.0, 300.0], false, false, false, &[], ""); let a11y = A11y::from_settings(&r.app);
    for _ in 0..120 { r.step(&i); }
    let before = ALLOCS.load(Ordering::Relaxed); COUNT.with(|c| c.set(true)); let t = std::time::Instant::now(); let mut draws = 0;
    for _ in 0..600 { r.ui.begin_frame(&i, &a11y); let a = r.g.frame(&mut r.ui, &r.snap, &r.app); assert!(a.is_empty()); draws = r.ui.end_frame().draw.items.len(); }
    let ms = t.elapsed().as_secs_f64() * 1000.0 / 600.0; COUNT.with(|c| c.set(false)); let n = ALLOCS.load(Ordering::Relaxed) - before;
    println!("HUD: {ms:.4} ms/frame, {draws} draws, {n} allocations in 600 frames");
    assert_eq!(n, 0, "the HUD must not allocate after warm-up"); assert!(draws <= 600, "{draws} instances"); assert!(ms < 0.3, "{ms} ms");
}

#[test]
fn largest_screens_stay_inside_the_budget() {
    for o in [Overlay::History, Overlay::Pack, Overlay::Options, Overlay::Map, Overlay::Talk] {
        let mut r = rig(); r.g.open(o); r.idle(60);
        let i = input([640.0, 300.0], false, false, false, &[], ""); let t = std::time::Instant::now(); let mut draws = 0;
        for _ in 0..200 { r.ui.begin_frame(&i, &A11y::default()); r.g.frame(&mut r.ui, &r.snap, &r.app); draws = r.ui.end_frame().draw.items.len(); }
        let ms = t.elapsed().as_secs_f64() * 1000.0 / 200.0; println!("{o:?}: {ms:.4} ms/frame, {draws} draws");
        assert!(ms < 1.5 && draws < 4000, "{o:?}: {ms} ms, {draws} draws");
    }
}

#[test]
fn same_input_twice_draws_the_same_and_reduce_motion_makes_no_springs() {
    let run = |reduce: bool| -> (String, usize) {
        let mut r = rig(); r.app.reduce_motion = reduce; r.g.open(Overlay::Pack); r.idle(5); r.click(548.0, 396.0); r.key(UiKey::Right); r.idle(3); r.g.open(Overlay::History); r.idle(7); r.key(UiKey::Down); r.idle(4);
        (format!("{:?}", r.ui.draw_list().items), r.ui.spring_count())
    };
    let (a, _) = run(false); let (b, _) = run(false); assert!(a == b, "two identical runs differ");
    let (c, springs) = run(true); let (d, _) = run(true); assert!(c == d); assert_eq!(springs, 0, "Reduce Motion must not create springs");
}

#[test]
fn every_overlay_is_reachable_by_keys_and_escape_leads_out() {
    for o in [Overlay::Pause, Overlay::Pack, Overlay::Craft, Overlay::Fuse, Overlay::Describe, Overlay::Spells, Overlay::Talk, Overlay::History, Overlay::Map, Overlay::Options, Overlay::Settings] {
        let mut r = rig(); r.g.open(o); r.idle(30);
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
        println!("{o:?}: {} focusable, {} never reached", now.len(), missed);
        assert!(missed * 12 <= now.len(), "{o:?}: {missed} of {} widgets cannot be reached with direction keys", now.len());
        let mut presses = 0; while r.g.overlay() != Overlay::None && presses < 6 { r.key(UiKey::Escape); r.idle(1); presses += 1; }
        assert!(presses <= 4 && r.g.overlay() == Overlay::None, "{o:?}: Esc did not lead back to the game in 4 presses");
    }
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
    let toggles: Vec<Rect> = r.ui.focusables().iter().map(|f| f.1).filter(|x| x.w > 300.0 && x.h == 36.0).collect(); assert_eq!(toggles.len(), 1, "one dependent law is offered");
    let buttons: Vec<Rect> = r.ui.focusables().iter().map(|f| f.1).filter(|x| x.w < 200.0 && x.h == 36.0).collect(); let revert = buttons.iter().max_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    let c = revert.center(); r.click(c[0], c[1]);
    assert_eq!(r.commands(), vec![&Command::LawStatus { law: LawId(4), status: LawStatus::Reverted }], "unticked dependents stay");
    let mut r = rig(); r.g.open(Overlay::History); r.idle(30); r.click(376.0, 178.0); r.click(400.0, 246.0 + 23.0 + 46.0); r.idle(4); r.click(712.0, 580.0); r.idle(20);
    let t = toggles[0].center(); r.click(t[0], t[1]); r.idle(4);
    let buttons: Vec<Rect> = r.ui.focusables().iter().map(|f| f.1).filter(|x| x.w < 200.0 && x.h == 36.0).collect(); let c = buttons.iter().max_by(|a, b| a.x.total_cmp(&b.x)).unwrap().center(); r.click(c[0], c[1]);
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
    for o in [Overlay::None, Overlay::Pack, Overlay::Talk, Overlay::History, Overlay::Map, Overlay::Pause, Overlay::Death, Overlay::Spells] {
        let mut r = rig(); r.app.last_world = evil.clone(); r.app.captions = true;
        r.hud_mut(|h| { h.target_name = evil.clone(); h.target_note = evil.clone(); h.hint = evil.clone(); h.biome = evil.clone();
            if let Some(t) = &mut h.talk { t.name = evil.clone(); t.job = evil.clone(); t.lines.push((false, evil.clone())); t.chips = vec![evil.clone(); 9]; t.beliefs.push((evil.clone(), 255)); }
            let mut hist = (*h.history).clone(); for e in &mut hist { e.title = evil.clone(); e.text = evil.clone(); e.cause.line = evil.clone(); e.cause.actor = evil.clone(); e.cause.counts.push((evil.clone(), u32::MAX)); e.cause.from.push(EntryId(9999)); } h.history = Arc::new(hist);
            for l in &mut h.laws { l.name = evil.clone(); l.text = evil.clone(); } for p in &mut h.pressures { p.title = evil.clone(); p.hint = evil.clone(); p.pct = 255; }
            for s in &mut h.spells { s.name = evil.clone(); s.lore = evil.clone(); } h.slots.truncate(3); h.selected = 200; h.spell = 99; h.hp_max = 0; h.food_max = 0; h.sway_max = 0; });
        r.g.event(&RenderEvent::Toast { title: evil.clone(), text: evil.clone(), icon: Sym::new("deed"), entry: EntryId(4) }); r.g.event(&RenderEvent::Toast { title: evil.clone(), text: evil.clone(), icon: Sym::NONE, entry: EntryId(0) }); r.g.event(&RenderEvent::Bubble { who: EntityId(3), text: evil.clone(), mood: Mood::Anger });
        r.g.open(o); r.idle(20); r.click(400.0, 300.0); r.click(712.0, 580.0); r.idle(5);
        let items = &r.ui.draw_list().items; let glyphs = items.iter().filter(|d| matches!(d, Draw::Glyph { .. })).count();
        // Where do the glyphs sit? Runaway text shows up as one very long row.
        let mut rows = std::collections::BTreeMap::new(); for d in items.iter() { if let Draw::Glyph { r, .. } = d { *rows.entry((r.y / 8.0) as i32).or_insert(0usize) += 1; } }
        let worst = rows.iter().max_by_key(|x| *x.1).map(|x| (*x.0 * 8, *x.1));
        println!("{o:?} (now {:?}): {} draws, {glyphs} glyphs, busiest row {worst:?}", r.g.overlay(), items.len());
        assert!(items.len() < 9000, "{o:?}: {} draws", items.len());
    }
}
