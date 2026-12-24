//! Help for beginners, the interface half (docs/PEAK.md section 2; the sim half is ws-sim/src/guide.rs).
//!
//! * **Margin notes**: one line in the chronicler's hand on the left edge of the world, with the player's own keys drawn as
//!   key caps (and the mouse as a mouse). They arrive as `RenderEvent::Toast { icon: "guide" }`, are written on, stay a few
//!   seconds, and are ticked off and never shown again once the sim says the player has done the thing.
//! * **"What can I do?"** (`?`, or holding the History key): three ideas from `HudView::ideas`, a recipe helper over the
//!   real recipe graph (`guide_plan.rs`), and a card of the controls. Drawn in `guide_page.rs`.
//! * **The pinned thing**: a scrap under the compass that lists what a chosen thing still needs; `wanted()` lets the pack mark it.
//!
//! What a player has learned belongs to the player, not to a world: `guide.json` in the Worldshaper folder keeps the notes
//! switch (all / few / off), the retired notes and the pin. How to call all this: docs/build/ui-api.md, "Guide".
use crate::draw::*;
use crate::game::tmp;
use crate::guide_plan as plan;
use crate::scribe::Typeface;
use crate::text::TextStyle;
use crate::sketch::Sketch;
use crate::valley::*;
use crate::widgets::*;
use serde::{Deserialize, Serialize};
use std::fmt::Write;
use ws_types::*;

/// How much the chronicler writes in the margin.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Notes { /** every note, in words */ #[default] All, /** only the urgent ones, as a drawing and three words */ Few, Off }
impl Notes { pub const ALL: [Notes; 3] = [Notes::All, Notes::Few, Notes::Off]; pub fn label(self) -> &'static str { match self { Notes::All => "All", Notes::Few => "Few", Notes::Off => "None" } } }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum GuidePage { #[default] Closed, Ideas, Recipes, Keys }

/// What the rest of the interface is showing this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct GuideCtx { /** any overlay of GameUi is open */ pub overlay: bool, pub pack: bool, pub book: bool, pub map: bool, pub talk: bool, /** paused, dead, or the HUD is hidden: draw nothing on the world */ pub quiet: bool }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Profile { notes: Notes, retired: Vec<String>, pinned: Option<Thing>, /** how many of `STEPS` are behind the player */ steps: u8 }

/// The first day, one thing at a time: what to do, how, and the picture beside it. Finishing a later one finishes those before it.
pub(crate) const STEPS: [(&str, &str, &str); 8] = [
    ("Get some wood", "Walk up to a tree and hold {Dig}.", "tree"),
    ("Make planks", "Press {Inventory}, pick Craft, then Plank.", "block:plank"),
    ("Make a bench", "4 planks. Set it down with {Use}.", "block:bench"),
    ("Make a wood pick", "Craft, Tools, top row: 3 planks, 2 sticks.", "item:pick"),
    ("Dig some stone", "Hold the pick, then {Dig} grey rock.", "block:stone"),
    ("Make a stone pick", "Craft, Tools, second row. It digs ore.", "item:pick"),
    ("Make a bedroll", "6 fiber, from tall grass you {Dig}.", "block:bedroll"),
    ("Sleep till morning", "Set it down with {Use}, then {Use} it at night.", "moon"),
];

/// A key cap that is not one of the rebindable actions.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Cap { Act(Action), /** `?` */ Help, /** the mouse, moved */ Look, /** the four walking keys */ Move, /** 1 to 9 */ Slots }
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Run { /** a word; `glue` = no space before it */ Word { s: String, glue: bool }, Key { cap: Cap, glue: bool } }

/// Split a line into words and key caps. `{Dig}` and friends become caps; anything else in braces stays as written.
pub(crate) fn runs(text: &str) -> Vec<Run> {
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        let mut rest = word; let mut glue = false;
        while !rest.is_empty() {
            match (rest.find('{'), rest.find('}')) {
                (Some(a), Some(b)) if a < b => {
                    let name = &rest[a + 1..b];
                    let cap = match name { "Help" => Some(Cap::Help), "Look" => Some(Cap::Look), "Move" => Some(Cap::Move), "Slots" => Some(Cap::Slots), _ => Action::ALL.iter().copied().find(|x| action_name(*x) == name).map(Cap::Act) };
                    match cap {
                        Some(cap) => { if a > 0 { out.push(Run::Word { s: rest[..a].to_string(), glue }); glue = true; } out.push(Run::Key { cap, glue }); glue = true; rest = &rest[b + 1..]; }
                        None => { out.push(Run::Word { s: rest[..=b].to_string(), glue }); glue = true; rest = &rest[b + 1..]; }
                    }
                }
                _ => { out.push(Run::Word { s: rest.to_string(), glue }); rest = ""; }
            }
        }
    }
    out
}
fn action_name(a: Action) -> &'static str {
    use Action::*;
    match a { Forward => "Forward", Back => "Back", Left => "Left", Right => "Right", Jump => "Jump", Sprint => "Sprint", Crouch => "Crouch", Dig => "Dig", Use => "Use", Pick => "Pick", Drop => "Drop", Inventory => "Inventory", Talk => "Talk", Describe => "Describe", Fuse => "Fuse", Cast => "Cast", NextSpell => "NextSpell", History => "History", Map => "Map", Camera => "Camera", HideUi => "HideUi", Screenshot => "Screenshot", Pause => "Pause", Fly => "Fly" }
}

// ------------------------------------------------------------------ the player's real keys

pub const MOUSE: u16 = 0x200;
/// Key code of an action: the player's own binding, else the default (the same table as ws-app `input.rs`).
pub fn key_code(app: &AppSettings, a: Action) -> u16 {
    use Action::*;
    if let Some(k) = app.keys.iter().rev().find(|k| k.0 == a) { return k.1; }
    match a { Forward => 13, Back => 1, Left => 0, Right => 2, Jump => 49, Sprint => 56, Crouch => 59, Dig => MOUSE, Use => MOUSE + 1, Pick => MOUSE + 2, Drop => 12, Inventory => 14, Talk => 17, Describe => 5, Fuse => 3, Cast => 15, NextSpell => 7, History => 4, Map => 46, Camera => 9, HideUi => 122, Screenshot => 120, Pause => 53, Fly => 6 }
}
/// What is printed on the cap of a key (macOS virtual key codes; mouse buttons are drawn, not named).
pub fn key_name(code: u16) -> &'static str {
    const NAMES: &[(u16, &str)] = &[
        (0, "A"), (1, "S"), (2, "D"), (3, "F"), (4, "H"), (5, "G"), (6, "Z"), (7, "X"), (8, "C"), (9, "V"), (11, "B"), (12, "Q"), (13, "W"), (14, "E"), (15, "R"), (16, "Y"), (17, "T"),
        (18, "1"), (19, "2"), (20, "3"), (21, "4"), (22, "6"), (23, "5"), (24, "="), (25, "9"), (26, "7"), (27, "-"), (28, "8"), (29, "0"), (30, "]"), (31, "O"), (32, "U"), (33, "["), (34, "I"), (35, "P"),
        (36, "Return"), (37, "L"), (38, "J"), (39, "'"), (40, "K"), (41, ";"), (42, "\\"), (43, ","), (44, "/"), (45, "N"), (46, "M"), (47, "."), (48, "Tab"), (49, "Space"), (50, "`"), (51, "Delete"), (53, "Esc"),
        (54, "Cmd"), (55, "Cmd"), (56, "Shift"), (57, "Caps"), (58, "Option"), (59, "Ctrl"), (60, "Shift"), (61, "Option"), (62, "Ctrl"),
        (65, "Pad ."), (67, "Pad *"), (69, "Pad +"), (75, "Pad /"), (76, "Enter"), (78, "Pad -"), (82, "Pad 0"), (83, "Pad 1"), (84, "Pad 2"), (85, "Pad 3"), (86, "Pad 4"), (87, "Pad 5"), (88, "Pad 6"), (89, "Pad 7"), (91, "Pad 8"), (92, "Pad 9"),
        (96, "F5"), (97, "F6"), (98, "F7"), (99, "F3"), (100, "F8"), (101, "F9"), (103, "F11"), (109, "F10"), (111, "F12"), (115, "Home"), (116, "Pg Up"), (117, "Del"), (118, "F4"), (119, "End"), (120, "F2"), (121, "Pg Dn"), (122, "F1"),
        (123, "\u{2190}"), (124, "\u{2192}"), (125, "\u{2193}"), (126, "\u{2191}"),
        (MOUSE, "Click"), (MOUSE + 1, "Right click"), (MOUSE + 2, "Middle click"), (MOUSE + 3, "Mouse 4"), (MOUSE + 4, "Mouse 5"),
    ];
    NAMES.iter().find(|n| n.0 == code).map(|n| n.1).unwrap_or(if code == 0xFFFF { "unbound" } else { "Key" })
}
/// The label of an action's key from the player's real bindings. Use it wherever a key is named.
pub fn key_of(app: &AppSettings, a: Action) -> &'static str { key_name(key_code(app, a)) }

/// How text with key caps is set: a face of the valley, or a style of the Plain interface.
#[derive(Clone, Copy)]
pub(crate) struct Set { pub face: Typeface, pub size: f32, pub line: f32, pub color: Color, pub plain: TextStyle, /** written by hand: letters wobble */ pub hand: bool, /** over the world: a soft shadow under everything */ pub shadow: bool }

impl Ui {
    fn g_measure(&mut self, s: &str, set: &Set) -> f32 { if self.valley() { self.face_measure(s, set.face, set.size) } else { self.measure(s, set.plain) } }
    fn g_write(&mut self, x: f32, y: f32, s: &str, set: &Set, seed: u32) -> f32 {
        if !self.valley() { let lh = self.line_h(set.plain); return self.text(x, y + (set.line - lh) * 0.5, s, set.plain, set.color); }
        if set.hand { self.hand(x, y, s, set.face, set.size, set.color, 0.6, seed) } else { self.write(x, y, s, set.face, set.size, set.color) }
    }
    /// A mouse with one button inked in (0 left, 1 right, 2 middle; 3 = none: "move the mouse").
    pub(crate) fn mouse_cap(&mut self, r: Rect, button: u8, color: Color, back: Color) {
        let b = Rect::new(r.x + (r.w - 15.0) * 0.5, r.y + (r.h - 21.0) * 0.5, 15.0, 21.0);
        self.fill(b, 7.0, back); self.stroke(b, 7.0, color, 1.4);
        self.fill(Rect::new(b.x + 1.0, b.y + 8.0, b.w - 2.0, 1.2), 0.0, color);
        match button { 0 => self.fill(Rect::new(b.x + 2.2, b.y + 2.2, 4.8, 5.4), 2.0, color), 1 => self.fill(Rect::new(b.x + 8.0, b.y + 2.2, 4.8, 5.4), 2.0, color), 2 => self.fill(Rect::new(b.x + 6.0, b.y + 1.8, 3.0, 6.0), 1.5, color),
            _ => { self.fill(Rect::new(b.x + 7.0, b.y + 1.2, 1.2, 7.0), 0.0, color); self.fill(Rect::new(b.x - 6.0, b.y + 9.4, 4.0, 1.4), 0.7, color); self.fill(Rect::new(b.right() + 2.0, b.y + 9.4, 4.0, 1.4), 0.7, color); } }
        if button < 2 { self.fill(Rect::new(b.x + 7.0, b.y + 1.2, 1.2, 7.0), 0.0, color); }
    }
    /// Width of one cap as it will be drawn.
    fn cap_w(&mut self, cap: Cap, app: &AppSettings) -> f32 {
        match cap {
            Cap::Look => 28.0, Cap::Help => self.key_cap_w("?"),
            Cap::Slots => self.key_cap_w("1") + self.key_cap_w("9") + 12.0,
            Cap::Move => [Action::Forward, Action::Left, Action::Back, Action::Right].iter().map(|a| self.key_cap_w(key_of(app, *a)) + 3.0).sum::<f32>() - 3.0,
            Cap::Act(a) => { let c = key_code(app, a); if (MOUSE..MOUSE + 3).contains(&c) { 19.0 } else { self.key_cap_w(key_name(c)) } }
        }
    }
    fn cap_draw(&mut self, cap: Cap, app: &AppSettings, x: f32, y: f32, set: &Set) {
        let r = |x: f32, w: f32| Rect::new(x, y + (set.line - 21.0) * 0.5, w, 21.0);
        let back = if set.shadow { rgba(0x1A120A, 0.45) } else { CLEAR };
        match cap {
            Cap::Look => self.mouse_cap(r(x + 4.0, 20.0), 3, set.color, back),
            Cap::Help => { let w = self.key_cap_w("?"); self.key_cap_at(r(x, w), "?"); }
            Cap::Slots => { let (a, b) = (self.key_cap_w("1"), self.key_cap_w("9")); self.key_cap_at(r(x, a), "1"); self.fill(Rect::new(x + a + 3.0, y + set.line * 0.5 - 0.6, 6.0, 1.3), 0.6, set.color); self.key_cap_at(r(x + a + 12.0, b), "9"); }
            Cap::Move => { let mut cx = x; for a in [Action::Forward, Action::Left, Action::Back, Action::Right] { let l = key_of(app, a); let w = self.key_cap_w(l); self.key_cap_at(r(cx, w), l); cx += w + 3.0; } }
            Cap::Act(a) => { let c = key_code(app, a); if (MOUSE..MOUSE + 3).contains(&c) { self.mouse_cap(r(x, 19.0), (c - MOUSE) as u8, set.color, back); } else { let l = key_name(c); let w = self.key_cap_w(l); self.key_cap_at(r(x, w), l); } }
        }
    }
    /// Words and key caps, wrapped to `max_w`. `reveal` = how many runs are written so far (a note being written). Returns (height, width of the widest line).
    /// With `draw` false nothing is drawn: a measurement.
    pub(crate) fn rich(&mut self, x: f32, y: f32, max_w: f32, runs: &[Run], set: &Set, app: &AppSettings, reveal: usize, draw: bool) -> (f32, f32) {
        let space = self.g_measure("n", set) * 0.62; let (mut cx, mut cy, mut widest) = (x, y, 0.0f32);
        for (i, run) in runs.iter().enumerate() {
            let (w, glue) = match run { Run::Word { s, glue } => (self.g_measure(s, set), *glue), Run::Key { cap, glue } => (self.cap_w(*cap, app) + 1.0, *glue) };
            let gap = if glue || cx == x { 0.0 } else if matches!(run, Run::Key { .. }) || i > 0 && matches!(runs[i - 1], Run::Key { .. }) { space + 2.0 } else { space };
            if cx + gap + w > x + max_w && cx > x && !glue { widest = widest.max(cx - x); cx = x; cy += set.line; } else { cx += gap; }
            if draw && i < reveal { match run { Run::Word { s, .. } => { self.g_write(cx, cy, s, set, i as u32 * 7 + 3); } Run::Key { cap, .. } => self.cap_draw(*cap, app, cx, cy, set) } }
            cx += w;
        }
        (cy + set.line - y, widest.max(cx - x))
    }
}

// ------------------------------------------------------------------ state

pub(crate) struct Note { pub key: String, pub runs: Vec<Run>, pub short: Vec<Run>, pub icon: String, pub age: f32, /** seconds it stays */ pub life: f32, /** ticked off: seconds since */ pub done: Option<f32> }

/// One row of the pinned scrap.
pub(crate) struct PinRow { pub thing: Thing, pub name: String, pub have: u16, pub need: u16 }

pub struct Guide {
    profile: Profile, loaded: bool, dirty: f32,
    pub(crate) note: Option<Note>, pub(crate) page: GuidePage, pub(crate) asked: bool, pub(crate) ask_age: f32,
    /// The ideas as last parsed, and the strings they came from.
    pub(crate) ideas: Vec<(String, Vec<Run>)>, pub(crate) ideas_src: Vec<String>,
    // recipe helper
    pub(crate) search: String, pub(crate) results: Vec<Thing>, pub(crate) results_for: Option<String>, pub(crate) sel: Option<Thing>, pub(crate) plan: Option<plan::Plan>, pub(crate) plan_lines: Vec<(Vec<Run>, u8, String)>, pub(crate) plan_sig: u64,
    // the pin
    pub(crate) pin_rows: Vec<PinRow>, pub(crate) pin_next: Vec<Run>, pub(crate) pin_sig: u64, pub(crate) pin_name: String, pub(crate) pin_ready: bool,
    hold: f32, hold_fired: bool, want_close: bool, saw: [bool; 3], /** the page last open: drawn while it folds away */ pub(crate) shown: GuidePage,
    s_guide: Sym, s_done: Sym, /** seconds since the last first step was finished */ step_age: f32, step_day: Option<u32>, /** the line of the step showing, already split into words and keys */ step_runs: (u8, Vec<Run>),
}
impl Default for Guide { fn default() -> Self { Self::new() } }

/// Only the game itself keeps the player's progress; tests and screenshot tools must never write to their library.
pub static KEEP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn home_dir() -> Option<std::path::PathBuf> {
    if !KEEP.load(std::sync::atomic::Ordering::Relaxed) { return None; }
    if let Some(h) = std::env::var_os("WORLDSHAPER_HOME") && !h.is_empty() { return Some(h.into()); }
    if cfg!(windows) { std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("Worldshaper")) } else { std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join("Library/Application Support/Worldshaper")) }
}

/// Changes when what the player carries or stands near changes: the plans are worked out again only then.
pub(crate) fn pack_sig(hud: &HudView, reg_version: u32) -> u64 {
    let mut h = 0x9E37_79B9_7F4A_7C15u64 ^ reg_version as u64;
    for s in hud.slots.iter().take(ARMOR_AT) { if s.count > 0 { h = (h ^ s.thing.key.stable_hash() ^ ((s.count as u64) << 48) ^ ((s.thing.kind as u64) << 60)).wrapping_mul(0x100_0000_01B3); } else { h = h.wrapping_mul(31).wrapping_add(7); } }
    for s in &hud.stations { h = (h ^ *s as u64).wrapping_mul(0x100_0000_01B3); }
    h ^ hud.known_recipes.len() as u64
}

impl Guide {
    pub fn new() -> Guide {
        Guide { profile: Profile::default(), loaded: false, dirty: 0.0, note: None, page: GuidePage::Closed, asked: false, ask_age: 0.0, ideas: Vec::new(), ideas_src: Vec::new(),
            search: String::new(), results: Vec::new(), results_for: None, sel: None, plan: None, plan_lines: Vec::new(), plan_sig: 0,
            pin_rows: Vec::new(), pin_next: Vec::new(), pin_sig: 0, pin_name: String::new(), pin_ready: false, hold: 0.0, hold_fired: false, want_close: false, saw: [false; 3], shown: GuidePage::Ideas, s_guide: Sym::new("guide"), s_done: Sym::new("guide_done"), step_age: 9.0, step_day: None, step_runs: (255, Vec::new()) }
    }
    fn load(&mut self) {
        self.loaded = true;
        if let Some(p) = home_dir() && let Ok(text) = std::fs::read_to_string(p.join("guide.json")) && let Ok(pr) = serde_json::from_str::<Profile>(&text) { self.profile = pr; self.profile.retired.truncate(256); }
    }
    fn save(&mut self) { if let Some(p) = home_dir() && let Ok(text) = serde_json::to_string_pretty(&self.profile) { let _ = std::fs::create_dir_all(&p); let _ = std::fs::write(p.join("guide.json"), text); } }
    fn touch(&mut self) { if self.dirty <= 0.0 { self.dirty = 1.5; } }

    // ---------- for GameUi
    /// Feed every `RenderEvent`. True = it was a guide event: do not show it as a whisper.
    pub fn event(&mut self, e: &RenderEvent) -> bool {
        let RenderEvent::Toast { title, text, icon, .. } = e else { return false };
        if *icon == self.s_guide { self.offer(title, text); true } else if *icon == self.s_done { self.retire(title); true } else { false }
    }
    /// How much is written in the margin, and the switch for it.
    pub fn notes(&self) -> Notes { self.profile.notes }
    pub fn set_notes(&mut self, n: Notes) { if self.profile.notes != n { self.profile.notes = n; if n == Notes::Off { self.note = None; } self.touch(); } }
    /// The first steps are still going: the smaller notes hold their tongue so there is one thing to read at a time.
    pub fn teaching(&self) -> bool { self.loaded && self.profile.notes != Notes::Off && (self.profile.steps as usize) < STEPS.len() }
    /// See how far along the first day is from what the player carries and stands by.
    fn walk_steps(&mut self, hud: &HudView, reg: &Registry, day: u32) {
        if !self.teaching() || hud.mode == GameMode::Creative { return; }
        let has = |f: &dyn Fn(&ItemStack) -> bool| hud.slots.iter().any(|s| !s.is_empty() && f(s)); let block = |k: &'static str| Thing::block(Sym::new(k));
        let trunk = Sym::new("trunk"); let pick = Sym::new("pick"); let wood = Sym::new("plank");
        let mut n = self.profile.steps;
        if has(&|s| reg.tags(s.thing).contains(&trunk)) { n = n.max(1); }
        if has(&|s| s.thing == block("plank")) { n = n.max(2); }
        if hud.stations.contains(&StationKind::Bench) && n >= 1 { n = n.max(3); }
        if has(&|s| s.thing == Thing::item(pick)) { n = n.max(4); }
        if n >= 4 && has(&|s| reg.is_rock(s.thing)) { n = n.max(5); }
        if has(&|s| s.thing == Thing::item(pick) && s.material.is_some() && s.material != wood) { n = n.max(6); }
        if n >= 6 && has(&|s| s.thing == block("bedroll")) { n = n.max(7); }
        // the last one is done when a new day comes up
        if n == 7 { match self.step_day { None => self.step_day = Some(day), Some(d) if day > d => n = 8, _ => {} } }
        if n != self.profile.steps { self.profile.steps = n; self.step_age = 0.0; self.touch(); }
    }
    /// Show every note again (Settings: "Teach me again").
    pub fn forget(&mut self) { self.profile.steps = 0; self.profile.retired.clear(); self.touch(); }
    pub fn page(&self) -> GuidePage { self.page }
    /// The help page is up: the pointer should be free and other overlays should stay shut.
    pub fn is_open(&self) -> bool { self.page != GuidePage::Closed }
    pub fn open(&mut self, p: GuidePage) { if p != GuidePage::Closed && self.page == GuidePage::Closed { self.asked = false; } self.page = p; }
    pub fn close(&mut self) { self.page = GuidePage::Closed; }
    /// `?` was pressed (ws-app, while the mouse steers the world; with the page open the page hears `?` itself).
    pub fn press_help(&mut self) { if self.is_open() { self.close(); } else { self.open(GuidePage::Ideas); self.want_close = true; } }
    /// Open the help page from a menu: `want_close` makes it dismiss whatever overlay is up (the pause menu).
    pub fn open_help(&mut self, page: GuidePage) { let page = if page == GuidePage::Closed { GuidePage::Ideas } else { page }; if self.page == GuidePage::Closed { self.asked = false; } self.page = page; self.want_close = true; }
    /// Tell it every frame whether the History key is down: half a second of holding opens the page.
    pub fn hold_help(&mut self, held: bool, dt: f32) {
        if !held { self.hold = 0.0; self.hold_fired = false; return; }
        self.hold += dt;
        if self.hold >= 0.45 && !self.hold_fired { self.hold_fired = true; self.open(GuidePage::Ideas); self.want_close = true; }
    }
    /// Call at the top of `GameUi::keys`. True = the page is open and has the keyboard: open nothing else.
    pub fn keys(&mut self, ui: &mut Ui) -> bool {
        if !self.is_open() { return false; }
        if !ui.typing() && (ui.key(UiKey::Escape) | ui.key(UiKey::Action(Action::Pause)) | ui.input().text.contains('?')) { self.close(); ui.sound("close"); return true; }
        // the other pages of the game still open from here, and take over
        for a in [Action::Inventory, Action::History, Action::Map, Action::Fuse, Action::Describe] { if !ui.typing() && ui.has_key(UiKey::Action(a)) && !(a == Action::History && self.hold_fired) { self.close(); return false; } }
        true
    }
    /// The thing being worked toward, if any, and what the pack should mark for it: (have, need) of a thing the plan uses.
    pub fn pinned(&self) -> Option<Thing> { self.profile.pinned }
    pub fn pin(&mut self, t: Option<Thing>) { if self.profile.pinned != t { self.profile.pinned = t; self.pin_sig = 0; self.touch(); } }
    pub fn wanted(&self, t: Thing) -> Option<(u16, u16)> { self.pin_rows.iter().find(|r| r.thing == t).map(|r| (r.have, r.need)) }
    /// Things the pinned plan still lacks entirely (not in the pack at all): draw these as empty, ringed pockets.
    pub fn lacking(&self) -> impl Iterator<Item = (Thing, u16)> + '_ { self.pin_rows.iter().filter(|r| r.have < r.need).map(|r| (r.thing, r.need - r.have)) }

    fn offer(&mut self, key: &str, packed: &str) {
        if !self.loaded { self.load(); }
        let mut parts = packed.split('\u{1F}'); let text = parts.next().unwrap_or(""); let short = parts.next().unwrap_or(""); let icon = parts.next().unwrap_or(""); let pri: u8 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(50);
        if text.is_empty() || self.profile.notes == Notes::Off || self.profile.retired.iter().any(|r| r == key) { return; }
        if (self.profile.notes == Notes::Few || self.teaching()) && pri < 80 { return; }
        let words = text.split_whitespace().count() as f32;
        self.note = Some(Note { key: key.to_string(), runs: runs(text), short: runs(if short.is_empty() { text } else { short }), icon: icon.to_string(), age: 0.0, life: 6.5 + words * 0.32, done: None });
    }
    fn retire(&mut self, key: &str) {
        if !self.loaded { self.load(); }
        if let Some(n) = &mut self.note && n.key == key && n.done.is_none() { n.done = Some(0.0); }
        if !self.profile.retired.iter().any(|r| r == key) && self.profile.retired.len() < 256 { self.profile.retired.push(key.to_string()); self.touch(); }
    }

    /// Once a frame, after the HUD. Draws the margin note and the pinned scrap on the world, and the help page above everything.
    /// True = the page has just been opened by key: close whatever overlay GameUi has up.
    pub fn frame(&mut self, ui: &mut Ui, snap: &Snapshot, app: &AppSettings, reg: &Registry, ctx: GuideCtx) -> bool {
        if !self.loaded { self.load(); }
        let dt = ui.dt(); let hud = &snap.hud;
        if self.dirty > 0.0 { self.dirty -= dt; if self.dirty <= 0.0 { self.save(); } }
        // things only the interface sees answer their notes
        for (i, (on, keys)) in [(ctx.pack, &["pack", "station"][..]), (ctx.book, &["book", "p_law"][..]), (ctx.map, &["map"][..])].into_iter().enumerate() { if on && !self.saw[i] { for k in keys { self.retire(k); } } self.saw[i] = on; }
        if self.is_open() && ctx.overlay && !self.want_close { self.close(); }
        let close_others = std::mem::take(&mut self.want_close) && self.is_open();
        // the pin: worked out again when the pack changes
        let sig = pack_sig(hud, reg.version) ^ self.profile.pinned.map(|t| t.key.stable_hash()).unwrap_or(1);
        if sig != self.pin_sig { self.pin_sig = sig; self.refresh_pin(hud, reg); }
        self.walk_steps(hud, reg, snap.sky.day as u32); self.step_age += dt;
        if let Some(n) = &mut self.note { n.age += dt; if let Some(d) = &mut n.done { *d += dt; } if n.age > n.life + 0.6 || n.done.is_some_and(|d| d > 1.4) { self.note = None; } }
        if !ctx.quiet && !ctx.talk && !self.is_open() {
            if !ctx.overlay { self.draw_note(ui, app, reg); }
            if !ctx.book && !ctx.map { if self.profile.pinned.is_some() { self.draw_pin(ui, app, reg, ctx.overlay); } else if hud.mode != GameMode::Creative { self.draw_step(ui, app, reg, ctx.overlay); } }
        }
        self.draw_page(ui, snap, app, reg);
        close_others
    }

    fn refresh_pin(&mut self, hud: &HudView, reg: &Registry) {
        self.pin_rows.clear(); self.pin_next.clear(); self.pin_name.clear(); self.pin_ready = false;
        let Some(t) = self.profile.pinned else { return };
        if !reg.exists(t) { return; }
        let p = plan::plan(reg, plan::Have { slots: &hud.slots, stations: &hud.stations, known: &hud.known_recipes }, t, 1);
        self.pin_name = reg.name(t).to_string(); self.pin_ready = p.can_now;
        for (thing, have, need) in p.wanted.iter().take(6) { self.pin_rows.push(PinRow { thing: *thing, name: plan::noun(reg, *thing), have: *have, need: *need }); }
        let next = p.steps.iter().find(|s| match s { plan::Step::Get { need, have, .. } => need > have, plan::Step::Station { here, .. } => !here, plan::Step::Make { ready, .. } => *ready }).or(p.steps.last());
        if let Some(s) = next { self.pin_next = runs(&plan::step_line(reg, s)); }
    }

    fn icon_sketch<'a>(icon: &str, reg: &'a Registry) -> Sketch<'a> {
        match icon.split_once(':') {
            Some(("item", k)) => Sketch::of_thing(Thing::item(Sym::new(k)), reg), Some(("block", k)) => Sketch::of_thing(Thing::block(Sym::new(k)), reg), Some(("creature", k)) => Sketch::of_thing(Thing::creature(Sym::new(k)), reg),
            _ => match icon { "person" => Sketch::Person, "eye" => Sketch::Eye, "moon" => Sketch::Moon, "sun" => Sketch::Sun, "star" => Sketch::Star, "book" => Sketch::Book, "bread" => Sketch::Bread, "house" | "village" => Sketch::House, "stone" => Sketch::Stone, "water" => Sketch::Water, "spell" => Sketch::Spell, "bell" => Sketch::Bell, "tree" => Sketch::Tree(TreeShape::Round), "pack" => Sketch::Item(ItemRole::Curio, ToolClass::None), "" => Sketch::Unknown, w => Sketch::of_words(w, reg) },
        }
    }
    pub(crate) fn sketch_of<'a>(icon: &str, reg: &'a Registry) -> Sketch<'a> { Self::icon_sketch(icon, reg) }

    /// The margin: one line in the chronicler's hand, written on as you watch, ticked when you have done it.
    /// The lowest point a margin note reaches while one is up: slips of paper stay below it.
    pub fn note_floor(&self, c: Rect) -> f32 { if self.note.is_some() { (c.h * 0.60).round() + 84.0 } else { 0.0 } }
    fn draw_note(&mut self, ui: &mut Ui, app: &AppSettings, reg: &Registry) {
        let Some(n) = &self.note else { return };
        let c = ui.canvas(); let few = self.profile.notes == Notes::Few; let calm = ui.a11y().reduce_motion;
        let fade_in = (n.age / 0.25).min(1.0); let fade_out = ((n.life + 0.6 - n.age) / 0.6).clamp(0.0, 1.0); let done_out = n.done.map(|d| (1.0 - (d - 0.8) / 0.6).clamp(0.0, 1.0)).unwrap_or(1.0);
        let alpha = fade_in * fade_out * done_out; if alpha <= 0.01 { return; }
        let runs = if few { &n.short } else { &n.runs };
        let reveal = if calm { runs.len() } else { ((n.age - 0.15) * 16.0).max(0.0) as usize + 1 };
        let paper = ui.valley(); let ink = if paper { rgb(INK) } else { rgb(CREAM) };
        let set = Set { face: Typeface::Note, size: 29.0, line: 31.0, color: ink, plain: TextStyle::BodyEm, hand: true, shadow: !paper };
        let (x, y) = (30.0, (c.h * 0.60).round()); let max_w = (c.w * 0.31).clamp(300.0, 400.0); let tx = x + 42.0;
        let key = n.key.len() as u32;
        ui.with_alpha(alpha, |ui| {
            // on a torn scrap, so it reads on snow, leaves and noon sky alike
            let (h, w) = ui.rich(tx, y, max_w - 42.0, runs, &set, app, 0, false);
            if paper { let r = Rect::new(x - 14.0, y - 9.0, w + 42.0 + if n.done.is_some() { 62.0 } else { 32.0 }, h + 20.0); ui.with_rot(-0.012, r.center(), |ui| ui.stuff(r, Stuff::Paper).edge(Edge::Torn).lift(4.0).curl(0.4).seed(11 + key).tint(rgb(0xF4ECDA)).draw()); } else { ui.surface(Rect::new(x - 8.0, y - 6.0, w + 42.0 + 20.0, h + 12.0), 12.0, Material::Thin); }
            let sk = Self::icon_sketch(&n.icon, reg);
            let pen = Pen::new(InkKind::Ink, 1.5, ink).seed(key).progress(if calm { 1.0 } else { (n.age / 0.7).min(1.0) });
            let show = |ui: &mut Ui| { ui.sketch(Rect::new(x, y - 3.0, 34.0, 34.0), &sk, &pen); ui.rich(tx, y, max_w - 42.0, runs, &set, app, reveal, true); }; if paper { show(ui) } else { ui.with_text_shadow(show); }
            // done: a tick in red ink
            if let Some(d) = n.done { let p = if calm { 1.0 } else { (d / 0.3).min(1.0) }; let (ax, ay) = (tx + w + 10.0, y + 8.0); ui.stroke_path(&Pen::new(InkKind::Ink, 2.6, rgb(0xE8573F)).wobble(0.4).seed(3).progress(p), &[[ax, ay + 9.0], [ax + 6.0, ay + 16.0], [ax + 18.0, ay - 2.0]]); }
        });
    }

    /// The first steps: one plain card under the day, with the thing to do now, how to do it, and how many are left.
    fn draw_step(&mut self, ui: &mut Ui, app: &AppSettings, reg: &Registry, in_overlay: bool) {
        if !self.teaching() { return; }
        let i = self.profile.steps as usize; let (title, how, icon) = STEPS[i]; let valley = ui.valley();
        // beside an open page the card is narrower, and hidden where there is no room for it at all
        let room = if in_overlay { (ui.canvas().w - 800.0) * 0.5 - 22.0 } else { 292.0 }; if room < 200.0 { return; }
        let r = Rect::new(22.0, 66.0, room.min(292.0), if room < 290.0 { 122.0 } else { 96.0 }); let (ink, soft) = if valley { (rgb(INK), rgba(INK, 0.78)) } else { (ui.th.ink1, ui.th.ink2) };
        if self.step_runs.0 != self.profile.steps { self.step_runs = (self.profile.steps, runs(how)); } let how = std::mem::take(&mut self.step_runs.1); let a = if ui.a11y().reduce_motion { 1.0 } else { (self.step_age / 0.35).clamp(0.0, 1.0) };
        if valley { ui.stuff(r, Stuff::Paper).radius(4.0).lift(4.0).seed(43).tint(rgb(0xFBF5E6)).draw(); } else { ui.surface(r, 12.0, Material::Thin); }
        ui.with_alpha(a, |ui| {
            let pic = Rect::new(r.x + 12.0, r.y + 14.0, 42.0, 42.0);
            match icon.split_once(':') { Some(("block", k)) => ui.thing(pic, Thing::block(Sym::new(k)), false), Some(("item", k)) => ui.thing(pic, Thing::item(Sym::new(k)), false), _ => ui.sketch(pic, &Self::icon_sketch(icon, reg), &Pen::new(InkKind::Ink, 1.6, ink).seed(4)) }
            let x = r.x + 66.0; let w = r.right() - 12.0 - x;
            if valley { ui.write_max(x, r.y + 8.0, title, Typeface::Fell, 20.0, ink, w); } else { ui.text_max(x, r.y + 10.0, title, TextStyle::CalloutEm, ink, w); }
            let set = Set { face: Typeface::Text, size: 15.0, line: 20.0, color: soft, plain: TextStyle::Caption, hand: false, shadow: false };
            ui.rich(x, r.y + 34.0, w, &how, &set, app, usize::MAX, true);
        });
        self.step_runs.1 = how;
        let done = if valley { rgb(0x3F6B2E) } else { ui.th.good }; let left = if valley { rgba(INK, 0.2) } else { ui.th.fill0 };
        for k in 0..STEPS.len() { ui.fill(Rect::new(r.x + 14.0 + k as f32 * (r.w - 24.0) / 8.0, r.bottom() - 12.0, (r.w - 24.0) / 8.0 - 4.0, 4.0), 2.0, if k < i { done } else { left }); }
    }

    /// The pinned thing: a scrap under the compass. With the pack open it sits beside the roll and lists everything.
    fn draw_pin(&mut self, ui: &mut Ui, app: &AppSettings, reg: &Registry, in_overlay: bool) {
        if self.profile.pinned.is_none() || self.pin_name.is_empty() { return; }
        let few = self.profile.notes == Notes::Few; let valley = ui.valley();
        let rows = self.pin_rows.len().min(if in_overlay { 6 } else { 4 }); let w = 214.0;
        let set = Set { face: Typeface::TextItalic, size: 14.5, line: 19.0, color: if valley { rgba(INK, 0.82) } else { ui.th.ink2 }, plain: TextStyle::Caption, hand: false, shadow: false };
        let next_h = if few || self.pin_next.is_empty() { 0.0 } else { ui.rich(0.0, 0.0, w - 28.0, &self.pin_next, &set, app, 0, false).0 + 6.0 };
        let h = 40.0 + rows as f32 * 21.0 + next_h + 8.0;
        let r = Rect::new(22.0, 66.0, w, h); let ink = if valley { rgb(INK) } else { ui.th.ink1 }; let red = if valley { rgb(RED_INK) } else { ui.th.bad };
        let draw = |ui: &mut Ui, s: &Guide| {
            if valley { ui.stuff(r, Stuff::Paper).edge(Edge::Torn).sides(SIDE_BOTTOM | SIDE_RIGHT).lift(4.0).curl(0.4).seed(41).draw(); ui.seal([r.x + 16.0, r.y + 6.0], 4.2, rgb(BRASS_PIN), 5, 1.0); } else { ui.surface(r, 12.0, Material::Thin); }
            let title = Set { face: Typeface::Fell, size: 19.0, line: 24.0, color: ink, plain: TextStyle::CalloutEm, hand: false, shadow: false };
            if valley { ui.write_max(r.x + 14.0, r.y + 12.0, &s.pin_name, Typeface::Fell, 19.0, ink, w - 28.0); } else { ui.text_max(r.x + 14.0, r.y + 12.0, &s.pin_name, title.plain, ink, w - 28.0); }
            let mut y = r.y + 40.0;
            for row in s.pin_rows.iter().take(rows) {
                let ok = row.have >= row.need;
                ui.thing(Rect::new(r.x + 12.0, y, 18.0, 18.0), row.thing, false);
                let count = tmp!("{} / {}", row.have.min(row.need), row.need); let col = if ok { fade(ink, 0.55) } else { red };
                let cw = if valley { ui.face_measure(&count, Typeface::TextBold, 14.0) } else { ui.measure(&count, TextStyle::Caption) };
                if valley { ui.write(r.right() - 14.0 - cw, y, &count, Typeface::TextBold, 14.0, col); if !few { ui.write_max(r.x + 36.0, y - 1.0, &row.name, Typeface::Text, 15.0, if ok { fade(ink, 0.55) } else { ink }, w - 58.0 - cw); } }
                else { ui.text(r.right() - 14.0 - cw, y + 1.0, &count, TextStyle::Caption, col); if !few { ui.text_max(r.x + 36.0, y + 1.0, &row.name, TextStyle::Caption, if ok { fade(ink, 0.55) } else { ink }, w - 58.0 - cw); } }
                // have it: struck through. missing: ringed in red.
                if valley { if ok { ui.stroke_line(&Pen::new(InkKind::Ink, 1.1, fade(ink, 0.6)).seed(row.need as u32).wobble(0.5), [r.x + 34.0, y + 10.0], [r.right() - 12.0, y + 9.0]); } else { ui.stroke_ellipse(&Pen::new(InkKind::Ink, 1.2, red).seed(row.need as u32 + 9).wobble(0.6), Rect::new(r.right() - 20.0 - cw, y - 2.0, cw + 12.0, 21.0)); } }
                y += 21.0;
            }
            if next_h > 0.0 { ui.rich(r.x + 14.0, y + 4.0, w - 28.0, &s.pin_next, &set, app, usize::MAX, true); }
        };
        if valley { ui.with_rot(-0.012, [r.x, r.y], |ui| draw(ui, self)); } else { draw(ui, self); }
        let _ = reg;
    }
}
pub(crate) const BRASS_PIN: u32 = 0xB08A3C;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines_split_into_words_and_caps() {
        let r = runs("Hold {Dig} until it gives up.");
        assert_eq!(r.len(), 6); assert_eq!(r[1], Run::Key { cap: Cap::Act(Action::Dig), glue: false });
        let r = runs("Press ({Help}), then {Nonsense} {Move}.");
        assert_eq!(r[1], Run::Word { s: "(".into(), glue: false }); assert_eq!(r[2], Run::Key { cap: Cap::Help, glue: true }); assert_eq!(r[3], Run::Word { s: "),".into(), glue: true });
        assert!(matches!(&r[5], Run::Word { s, .. } if s == "{Nonsense}")); assert_eq!(r[6], Run::Key { cap: Cap::Move, glue: false });
        for a in Action::ALL { assert_eq!(runs(&format!("{{{}}}", action_name(*a))), vec![Run::Key { cap: Cap::Act(*a), glue: false }], "{a:?}"); assert_eq!(format!("{a:?}"), action_name(*a)); }
    }
    #[test]
    fn caps_follow_the_players_bindings() {
        let mut app = AppSettings::default();
        assert_eq!(key_of(&app, Action::Inventory), "E"); assert_eq!(key_of(&app, Action::History), "H"); assert_eq!(key_code(&app, Action::Dig), MOUSE);
        app.keys.push((Action::Inventory, 34)); app.keys.push((Action::Dig, 40));
        assert_eq!(key_of(&app, Action::Inventory), "I"); assert_eq!(key_of(&app, Action::Dig), "K");
        for a in Action::ALL { assert_eq!(crate::key_label(*a) == "Click" || crate::key_label(*a).contains("click"), key_code(&AppSettings::default(), *a) >= MOUSE, "{a:?}"); }
    }
    #[test]
    fn notes_are_shown_once_and_retired_for_good() {
        let mut g = Guide::new(); g.loaded = true; assert!(g.teaching());
        let toast0 = |key: &str| RenderEvent::Toast { title: key.into(), text: "Run.\u{1F}run\u{1F}\u{1F}40".into(), icon: Sym::new("guide"), entry: EntryId(0) };
        g.event(&toast0("sprint")); assert!(g.note.is_none(), "small notes wait for the first steps");
        g.profile.steps = STEPS.len() as u8;
        let toast = |icon: &str, key: &str, text: &str| RenderEvent::Toast { title: key.into(), text: text.into(), icon: Sym::new(icon), entry: EntryId(0) };
        assert!(!g.event(&toast("law", "x", "y")));
        assert!(g.event(&toast("guide", "dig_wood", "That's wood. Hold {Dig}.\u{1F}hold {Dig}\u{1F}tree\u{1F}75")));
        assert_eq!(g.note.as_ref().map(|n| n.key.as_str()), Some("dig_wood")); assert_eq!(g.note.as_ref().unwrap().short.len(), 2);
        assert!(g.event(&toast("guide_done", "dig_wood", "")));
        assert!(g.note.as_ref().unwrap().done.is_some());
        g.note = None;
        g.event(&toast("guide", "dig_wood", "That's wood.\u{1F}\u{1F}\u{1F}75")); assert!(g.note.is_none(), "a retired note came back");
        g.set_notes(Notes::Few); g.event(&toast("guide", "sprint", "Run.\u{1F}run\u{1F}\u{1F}40")); assert!(g.note.is_none());
        g.event(&toast("guide", "hungry", "Eat.\u{1F}eat\u{1F}bread\u{1F}90")); assert!(g.note.is_some());
        g.set_notes(Notes::Off); assert!(g.note.is_none()); g.event(&toast("guide", "hungry", "Eat.\u{1F}eat\u{1F}bread\u{1F}90")); assert!(g.note.is_none());
        g.forget(); g.set_notes(Notes::All); assert!(g.teaching()); g.profile.steps = STEPS.len() as u8; g.event(&toast("guide", "dig_wood", "That's wood.\u{1F}\u{1F}\u{1F}75")); assert!(g.note.is_some());
    }
}
