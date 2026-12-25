//! `HomeUi`: the screen stack, the Home menu, New World and Player.
use super::{library::Library, model::*, options::*, settings::SettingsEd};
use crate::*;
use ws_types::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen { NewWorld, Player, MyWorlds, Import, Creations, Settings }
impl Screen {
    pub const ALL: [Screen; 6] = [Screen::NewWorld, Screen::Player, Screen::MyWorlds, Screen::Import, Screen::Creations, Screen::Settings];
}

/// Sheet geometry shared by every menu: content inset 24 from the sheet, 16 under the header, 40 pt footer row.
pub(super) struct Inner { pub body: Rect, pub side: Rect, pub foot: Rect }
pub(super) fn inner(rc: &SheetRects, sidebar: bool) -> Inner {
    let o = rc.outer;
    let top = rc.header.bottom() + 16.0;
    let h = rc.footer.y - 16.0 - top;
    let side = Rect::new(rc.sidebar.x + 12.0, top, (rc.sidebar.w - 24.0).max(0.0), h);
    let x = if sidebar { rc.sidebar.right() + 24.0 } else { o.x + 24.0 };
    Inner { body: Rect::new(x, top, o.right() - 24.0 - x, h), side, foot: Rect::new(o.x + 24.0, rc.footer.y + 12.0, o.w - 48.0, 40.0) }
}

/// A selectable tile: quiet fill, accent hairline and a faint accent wash when chosen, 0.97 press.
/// `draw` gets the tile rect and paints the content. Returns true on click.
pub(super) fn tile(ui: &mut Ui, key: &str, r: Rect, selected: bool, radius: f32, draw: impl FnOnce(&mut Ui, Rect, bool)) -> Response {
    let id = ui.id(key);
    let resp = ui.interact(id, r);
    let th = ui.th;
    let press = ui.spring(key, if resp.held { 0.97 } else { 1.0 }, 0.12, 0.8);
    if ui.on_paper {
        // On a page nothing is a filled box: the chosen one is ringed in ink, the rest sit on a faint rule.
        ui.with_scale(press, [r.x + r.w * 0.5, r.y + r.h * 0.5], |ui| {
            if selected { super::craft::ink_ring(ui, r, super::craft::INK, 1.0); }
            else { let a = if resp.hovered || resp.focused { 0.4 } else { 0.14 }; ui.fill(Rect::new(r.x + 10.0, r.bottom() - 1.0, r.w - 20.0, 1.0), 0.0, rgba(super::craft::INK, a)); }
            draw(ui, r, selected);
        });
        return resp;
    }
    ui.with_scale(press, [r.x + r.w * 0.5, r.y + r.h * 0.5], |ui| {
        let fill = if selected { fade(th.accent, 0.13) } else if resp.held { th.fill_press } else if resp.hovered || resp.focused { th.fill_hover } else { th.fill0 };
        let (border, bw) = if selected { (th.accent, 1.5) } else { (th.hairline, 1.0) };
        ui.boxed(r, radius, fill, border, bw);
        draw(ui, r, selected);
    });
    resp
}

/// A wrapping row of small pick tiles for "one of N" choices with short names. Returns true when `v` changed.
pub(super) fn pick_grid(ui: &mut Ui, key: &str, v: &mut u8, names: &[&str], cols: usize) -> bool {
    let a = ui.avail();
    let gap = 8.0;
    let cw = ((a.w - gap * (cols as f32 - 1.0)) / cols as f32).floor();
    let rows = names.len().div_ceil(cols);
    let r = ui.alloc(a.w, rows as f32 * 32.0 + (rows as f32 - 1.0) * gap);
    let mut changed = false;
    for (i, n) in names.iter().enumerate() {
        let cell = Rect::new(r.x + (i % cols) as f32 * (cw + gap), r.y + (i / cols) as f32 * (32.0 + gap), cw, 32.0);
        let sel = *v as usize == i;
        ui.push_id((key, i), |ui| {
            let resp = tile(ui, n, cell, sel, 8.0, |ui, r, sel| {
                let c = if sel { ui.th.ink1 } else { ui.th.ink2 };
                let st = if ui.on_paper { TextStyle::BookCaption } else { TextStyle::Callout };
                ui.text_in(r.inset_xy(8.0, 0.0), n, st, c, Align::Center);
            });
            if resp.clicked && !sel { *v = i as u8; changed = true; }
        });
    }
    changed
}

/// Lays out pills left to right, wrapping. `f(index)` gives (text, on). Returns the clicked index.
pub(super) fn chip_flow(ui: &mut Ui, n: usize, text: impl Fn(usize) -> (String, bool)) -> Option<usize> {
    let a = ui.avail();
    let (mut x, mut y, h, gap) = (0.0f32, 0.0f32, 28.0f32, 8.0f32);
    // Two passes over the same measurements: height first, so the area can be claimed before drawing.
    let width = |ui: &mut Ui, i: usize| (ui.measure(&text(i).0, TextStyle::Callout) + 28.0).min(a.w);
    for i in 0..n { let w = width(ui, i); if x > 0.0 && x + w > a.w { x = 0.0; y += h + gap; } x += w + gap; }
    let r = ui.alloc(a.w, y + h);
    let (mut x, mut y) = (0.0f32, 0.0f32);
    let mut hit = None;
    for i in 0..n {
        let w = width(ui, i);
        if x > 0.0 && x + w > a.w { x = 0.0; y += h + gap; }
        let (t, on) = text(i);
        ui.push_id(i, |ui| { if ui.put(Rect::new(r.x + x, r.y + y, w, h)).chip(&t, None, on).clicked { hit = Some(i); } });
        x += w + gap;
    }
    hit
}

/// The Home scrim: black 45% at the left edge easing to nothing at `w`. `Draw::Box` only grades vertically, so
/// this is a run of strips that each cover whole device pixels and never overlap: no seams at any scale.
/// The strip width is chosen so neighbouring strips differ by at most one 8-bit alpha step.
fn scrim(ui: &mut Ui, w: f32) {
    let h = ui.canvas().h;
    let px = ui.hair();                       // one device pixel in points
    let total = (w / px).round().max(1.0);    // device pixels to cover
    let strip = (total / 128.0).floor().max(1.0);
    let n = (total / strip).ceil() as u32;
    for i in 0..n {
        let (x0, x1) = (i as f32 * strip, ((i + 1) as f32 * strip).min(total));
        let t = (x0 + x1) * 0.5 / total;
        let a = 0.45 * (1.0 - t).powf(1.6);
        if a < 0.002 { break; }
        ui.fill(Rect::new(x0 * px, 0.0, (x1 - x0) * px, h), 0.0, rgba(0x000000, a));
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Start { #[default] Classic, Truth, Describe }

/// State of the New World sheet.
pub struct NewWorld {
    pub start: Start,
    pub name: String,
    pub settings: WorldSettings,
    pub editor: OptionEditor,
    pub(super) deal: u32,
    /// 0..3 = one of the dealt truths, None = own words or nothing yet.
    pub(super) pick: Option<usize>,
    pub(super) own_truth: String,
    pub(super) words: String,
    pub(super) read_words: String,
    pub(super) chips: Vec<Chip>,
    pub(super) names: u64,
    /// Naming a bundle of notes to keep (the save-preset slip).
    pub(super) naming: bool,
    pub(super) bundle_name: String,
    /// Every option is showing; otherwise only a name and how to play.
    pub more: bool,
}

pub struct PlayerEd { pub(super) tab: usize, pub(super) rolls: u64 }

pub struct HomeUi {
    /// Open sheets, top last. Empty = the Home menu itself.
    pub(super) stack: Vec<Screen>,
    /// Sheets that are still on screen (open or animating out).
    pub(super) alive: [bool; 6],
    pub(super) entropy: u64,
    pub nw: NewWorld,
    pub(super) player: PlayerEd,
    pub(super) lib: Library,
    pub(super) set: SettingsEd,
    pub(super) biomes: Vec<String>,
    pub(super) summary: String,
    pub(super) summary_for: Option<WorldSettings>,
    pub(super) last_app: Option<AppSettings>,
    pub(super) last_import: String,
    pub(super) buf: String,
    /// The first-run moment has been answered (or skipped) in this run.
    pub(super) met: bool,
    /// First run: the name is given and the how-to-play page is up.
    pub(super) briefed: bool,
    /// First launch: the intro has been answered (or skipped) in this run.
    pub(super) intro_done: bool,
    /// Seconds the intro has been on screen; drives its lines and button.
    pub(super) intro_t: f32,
}

impl Default for HomeUi { fn default() -> Self { Self::new() } }

impl HomeUi {
    pub fn new() -> Self {
        // The menus are not the simulation: the clock only varies rolled seeds and suggested names.
        let entropy = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
        Self::with_entropy(entropy)
    }
    /// Fixed entropy: for tests and screenshots, every roll is repeatable.
    pub fn with_entropy(entropy: u64) -> Self {
        let biomes = ws_content::content().registry.biomes.iter().map(|b| if b.name.is_empty() { b.key.as_str().replace('_', " ") } else { b.name.clone() }).collect();
        let mut s = HomeUi {
            stack: Vec::with_capacity(4), alive: [false; 6], entropy,
            nw: NewWorld { start: Start::Classic, name: String::new(), settings: WorldSettings::default(), editor: OptionEditor::default(), deal: 0, pick: None, own_truth: String::new(), words: String::new(), read_words: String::new(), chips: Vec::new(), names: 0, naming: false, bundle_name: String::new(), more: false },
            player: PlayerEd { tab: 0, rolls: 0 }, lib: Library::default(), set: SettingsEd::default(), biomes, summary: String::new(), summary_for: None, last_app: None, last_import: String::new(), buf: String::new(), met: false, briefed: false, intro_done: false, intro_t: 0.0,
        };
        s.reset_new_world();
        s
    }

    /// The sheet on top, None on the Home menu.
    pub fn intro_done(&self) -> bool { self.intro_done }
    /// The first-run card has not been answered yet and nothing covers it.
    pub fn greeting(&self) -> bool { !self.met && self.stack.is_empty() }
    pub fn screen(&self) -> Option<Screen> { self.stack.last().copied() }
    /// Open a sheet on top of whatever is showing (max depth 4; opening one that is already in the stack returns to it).
    pub fn open(&mut self, s: Screen) {
        if let Some(i) = self.stack.iter().position(|x| *x == s) { self.stack.truncate(i + 1); return; }
        if self.stack.len() >= 4 { self.stack.remove(0); }
        if s == Screen::NewWorld { self.reset_new_world(); }
        self.stack.push(s);
    }
    /// Close the top sheet.
    pub fn back(&mut self) { self.stack.pop(); }
    /// Back to the bare Home menu.
    pub fn close_all(&mut self) { self.stack.clear(); }
    /// The open sheet for a settings tab (used by Pause -> Settings).
    pub fn open_settings(&mut self, tab: usize) { self.set.tab = tab; self.open(Screen::Settings); }

    /// Put the menus into a named state. For screenshots and tests only: real players get there by clicking.
    #[doc(hidden)]
    pub fn stage(&mut self, scene: &str) {
        self.close_all();
        let (name, arg) = scene.split_once(':').unwrap_or((scene, ""));
        let n: usize = arg.parse().unwrap_or(0);
        match name {
            "first" => { self.met = false; self.briefed = false; }
            "howto" => { self.met = false; self.briefed = true; }
            "intro" => { self.met = false; self.briefed = false; self.intro_done = false; self.intro_t = 0.0; }
            "new_bundle" => { self.open(Screen::NewWorld); self.nw.more = true; self.nw.name = "Far Crossing".into(); self.nw.settings.gravity_pct = 60; self.nw.settings.day_minutes = 40; self.nw.naming = true; self.nw.bundle_name = "Slow moon".into(); }
            "creations_bring" => { self.open(Screen::Creations); self.lib.bring = true; }
            "new" => { self.open(Screen::NewWorld); self.nw.name = "Hollow Vale".into(); }
            "new_truth" => { self.open(Screen::NewWorld); self.nw.more = true; self.nw.name = "Lantern Fen".into(); self.nw.pick = Some(1); self.nw.set_start(Start::Truth); }
            "new_describe" => { self.open(Screen::NewWorld); self.nw.more = true; self.nw.name = "Salt Reach".into(); self.nw.words = "a drowned world of storms where villagers worship lighthouses".into(); self.nw.set_start(Start::Describe); self.nw.reread(); }
            "new_adv" => { self.open(Screen::NewWorld); self.nw.more = true; self.nw.name = "Far Crossing".into(); self.nw.editor.advanced = true; self.nw.editor.tab = n; if n == 0 { self.nw.settings.classic_valley = false; self.nw.settings.seed = 4_815_162_342; self.nw.settings.terrain = TerrainStyle::Archipelago; self.nw.settings.sea_level = 112; } }
            "player" => { self.open(Screen::Player); self.player.tab = n; }
            "worlds" => self.open(Screen::MyWorlds),
            "worlds_delete" => { self.open(Screen::MyWorlds); self.lib.stage_delete(false); }
            "import" => self.open(Screen::Import),
            "creations" => self.open(Screen::Creations),
            "creations_delete" => { self.open(Screen::Creations); self.lib.stage_delete(true); }
            "settings" => self.open_settings(n),
            _ => {}
        }
    }

    fn reset_new_world(&mut self) {
        let n = &mut self.nw;
        n.names += 1;
        n.start = Start::Classic; n.settings = WorldSettings::default(); n.name = world_name(self.entropy ^ n.names);
        n.editor = OptionEditor::default(); n.editor.entropy = self.entropy;
        n.more = false; n.naming = false; n.bundle_name.clear(); n.pick = None; n.own_truth.clear(); n.words.clear(); n.read_words.clear(); n.chips.clear();
    }

    /// Draw the menus. `app` is edited in place; every change is also sent as `UiAction::Settings`.
    pub fn frame(&mut self, ui: &mut Ui, data: &HomeData, app: &mut AppSettings) -> Vec<UiAction> {
        if self.last_app.is_none() { self.last_app = Some(app.clone()); }
        // A file dropped on the window (ws-app starts reading it) brings up Import.
        if data.import.file != self.last_import {
            self.last_import.clone_from(&data.import.file);
            if !data.import.file.is_empty() && self.screen() != Some(Screen::Import) { self.open(Screen::Import); }
        }
        // `UiStyle::Plain` (Accessibility) keeps the v1 sheets; the valley style is the default.
        let plain = ui.style() == UiStyle::Plain;
        if !data.in_game {
            if plain { self.home(ui, data, app); }
            else if data.first_run && !self.met && self.stack.is_empty() && !self.intro_done { super::intro::intro(self, ui); }
            else if data.first_run && !self.met && self.stack.is_empty() { super::paper::first_run(self, ui, data, app); }
            else { super::paper::signpost(self, ui, data, app); }
        }
        for s in Screen::ALL {
            let open = self.screen() == Some(s);
            let i = s as usize;
            if !open && !self.alive[i] { continue; }
            let resp = if !plain { match s {
                Screen::NewWorld => super::paper::new_world(self, ui, data, app, open),
                Screen::Player => super::paper::player(self, ui, app, open),
                Screen::Settings => super::paper::settings(self, ui, data, app, open),
                Screen::MyWorlds => super::shelf::my_worlds(self, ui, data, app, open),
                Screen::Import => super::shelf::import(self, ui, data, open),
                Screen::Creations => super::shelf::creations(self, ui, data, app, open),
            } } else { match s {
                Screen::NewWorld => self.new_world(ui, data, app, open),
                Screen::Player => self.player(ui, app, open),
                Screen::MyWorlds => super::library::my_worlds(self, ui, data, app, open),
                Screen::Import => super::library::import(self, ui, data, open),
                Screen::Creations => super::library::creations(self, ui, data, app, open),
                Screen::Settings => super::settings::settings(self, ui, data, app, open),
            } };
            self.alive[i] = resp.visible;
            if open && resp.close { self.back(); ui.sound("close"); }
        }
        sanitize_look(&mut app.profile.look);
        if self.last_app.as_ref() != Some(app) {
            if let Some(l) = &mut self.last_app { l.clone_from(app); }
            ui.emit(UiAction::Settings(Box::new(app.clone())));
        }
        ui.take_actions()
    }

    // ------------------------------------------------------------ Home

    fn home(&mut self, ui: &mut Ui, data: &HomeData, app: &AppSettings) {
        let c = ui.canvas();
        let th = ui.th;
        scrim(ui, 520.0);
        ui.text(64.0, 96.0, "Worldshaper", TextStyle::Display, th.ink1);
        let last = data.worlds.iter().find(|w| w.id == app.last_world).or_else(|| data.worlds.iter().max_by_key(|w| w.last_played));
        self.buf.clear();
        match last {
            Some(w) => { use std::fmt::Write; let _ = write!(self.buf, "{} · Day {} · {} {}", safe(&w.name, 32), w.day.max(1), w.laws, if w.laws == 1 { "law" } else { "laws" }); }
            None => self.buf.push_str("A valley that changes because of you"),
        }
        ui.text_in(Rect::new(64.0, 148.0, 400.0, 18.0), &self.buf, TextStyle::Callout, th.ink2, Align::Left);
        self.buf.clear();
        match last { Some(w) => { self.buf.push_str("Play "); self.buf.push_str(&safe(&w.name, 24)); } None => self.buf.push_str("Play") }
        let rows: [(&str, Option<Screen>); 6] = [(&self.buf, None), ("New World", Some(Screen::NewWorld)), ("My Worlds", Some(Screen::MyWorlds)), ("Import World", Some(Screen::Import)), ("Creations", Some(Screen::Creations)), ("Settings", Some(Screen::Settings))];
        let mut go = None;
        for (i, (label, to)) in rows.iter().enumerate() {
            let r = Rect::new(64.0, 264.0 + i as f32 * 44.0, 320.0, 44.0);
            let mut clicked = false;
            ui.push_id(("home_row", i), |ui| { clicked = ui.put(r).menu_row(label).clicked; });
            if clicked {
                match to {
                    Some(s) => go = Some(*s),
                    None => match last { Some(w) if w.id != app.last_world => ui.emit(UiAction::OpenWorld(w.id.clone())), _ => ui.emit(UiAction::Play) },
                }
            }
        }
        if let Some(s) = go { self.open(s); ui.sound("open"); }
        if ui.put(Rect::new(48.0, c.h - 52.0, 80.0, 28.0)).button("Quit", ButtonKind::Quiet).clicked { ui.emit(UiAction::QuitApp); }
        // AI status and version: a dot, a word, never colour alone.
        self.buf.clear();
        self.buf.push_str(data.ai_line());
        if !data.version.is_empty() { self.buf.push_str("  ·  "); self.buf.push_str(&data.version); }
        let w = ui.measure(&self.buf, TextStyle::Caption);
        let r = Rect::new(c.w - 24.0 - w, c.h - 52.0, w, 28.0);
        let dot = if data.ai_live() { th.good } else { th.ink3 };
        ui.fill(Rect::new(r.x - 14.0, r.y + 11.0, 6.0, 6.0), 3.0, dot);
        ui.text_in(r, &self.buf, TextStyle::Caption, th.ink2, Align::Left);
    }

    // ------------------------------------------------------------ New World

    fn new_world(&mut self, ui: &mut Ui, data: &HomeData, app: &AppSettings, open: bool) -> SheetResponse {
        let mut go_player = false;
        let mut create = false;
        let mut cancel = false;
        let entropy = self.entropy;
        let (nw, biomes, summary_text, summary_for) = (&mut self.nw, &self.biomes, &mut self.summary, &mut self.summary_for);
        if summary_for.as_ref() != Some(&nw.settings) {
            summary(&nw.settings, biomes, summary_text);
            match summary_for { Some(s) => s.clone_from(&nw.settings), None => *summary_for = Some(nw.settings.clone()) }
        }
        let resp = ui.sheet("new_world", "New World", open, false, |ui, rc| {
            let th = ui.th;
            let Inner { body: b, foot, .. } = inner(rc, false);
            // Left: how the world starts, then what the settings add up to.
            const STARTS: [(Start, &str, &str); 3] = [
                (Start::Classic, "Classic", "The same valley everyone starts in."),
                (Start::Truth, "Strange truth", "The valley, with one thing that is true only here."),
                (Start::Describe, "Describe it", "Say the world you want in your own words."),
            ];
            for (i, (st, title, blurb)) in STARTS.iter().enumerate() {
                let r = Rect::new(b.x, b.y + i as f32 * 96.0, 320.0, 88.0);
                // Classic means the shared valley: once the land is your own, no card claims it.
                let chosen = nw.start == *st && (*st != Start::Classic || nw.settings.classic_valley);
                let resp = tile(ui, title, r, chosen, 12.0, |ui, r, _| {
                    ui.text(r.x + 16.0, r.y + 14.0, title, TextStyle::Headline, th.ink1);
                    ui.text_wrap(Rect::new(r.x + 16.0, r.y + 40.0, r.w - 32.0, 36.0), blurb, TextStyle::Callout, th.ink2, 2);
                });
                if resp.clicked && !chosen { nw.set_start(*st); ui.sound("click"); }
            }
            let sy = b.y + 3.0 * 96.0 + 12.0;
            ui.text(b.x + 4.0, sy, "This world", TextStyle::Caption, th.ink3);
            let lines = ((b.bottom() - sy - 22.0) / ui.line_h(TextStyle::Callout)).floor().max(1.0) as u32;
            ui.text_wrap(Rect::new(b.x + 4.0, sy + 22.0, 312.0, b.bottom() - sy - 22.0), summary_text, TextStyle::Callout, th.ink2, lines);

            // Right: name, the chosen start's own controls, preset, options.
            ui.scroll("nw_options", Rect::new(b.x + 352.0, b.y, b.w - 352.0, b.h), |ui| {
                let (mut reroll, name) = (false, &mut nw.name);
                ui.setting_row("Name", |ui, r| {
                    let (dice, field) = r.split_right(36.0);
                    ui.put(Rect::new(field.x, field.y, field.w - 8.0, field.h)).text_field("world_name", name, "Name this world", 32, false);
                    reroll = ui.put(dice).icon_button(Icon::Dice, "Suggest another name").clicked;
                });
                if reroll { nw.names += 1; nw.name = world_name(entropy ^ nw.names); }
                match nw.start {
                    Start::Classic => {}
                    Start::Truth => nw.truth_block(ui),
                    Start::Describe => nw.describe_block(ui, data),
                }
                ui.section("Rules of this world");
                let mut names: [&str; 9] = [""; 9];
                for (i, p) in PRESETS.iter().enumerate() { names[i] = p.name; }
                names[PRESETS.len()] = "Custom";
                let now = preset_of(&nw.settings).unwrap_or(PRESETS.len());
                let mut pick = now;
                if ui.dropdown("Preset", &mut pick, &names[..=PRESETS.len()]).changed && pick < PRESETS.len() { apply_preset(&mut nw.settings, pick); }
                ui.label(PRESETS.get(now).map_or("Your own mix", |p| p.blurb), TextStyle::Caption, th.ink3);
                ui.space(8.0);
                let cx = EditorCtx { biomes, in_game: false, ai_line: data.ai_line() };
                world_options(ui, &mut nw.editor, &mut nw.settings, &cx);
                ui.space(16.0);
            });

            // Footer.
            let who = if app.profile.name.is_empty() { "Player" } else { &app.profile.name };
            let (pr, rest) = foot.split_left(200.0);
            let mut label = String::with_capacity(40);
            label.push_str("Player: "); label.push_str(&safe(who, 16));
            go_player = ui.put(pr).button(&label, ButtonKind::Normal).clicked;
            ui.tooltip("Body, face, clothing and what you start with");
            let (cr, rest) = rest.split_right(160.0);
            create = ui.put(cr).button("Create World", ButtonKind::Primary).clicked;
            let (ca, _) = Rect::new(rest.x, rest.y, rest.w - 16.0, rest.h).split_right(104.0);
            cancel = ui.put(ca).button("Cancel", ButtonKind::Quiet).clicked;
        });
        if create { let a = self.nw.create(entropy); ui.emit(a); ui.sound("open"); self.close_all(); }
        if go_player { self.open(Screen::Player); }
        SheetResponse { visible: resp.visible, close: resp.close || cancel }
    }

    // ------------------------------------------------------------ Player

    fn player(&mut self, ui: &mut Ui, app: &mut AppSettings, open: bool) -> SheetResponse {
        let mut done = false;
        let (ed, entropy) = (&mut self.player, self.entropy);
        let p = &mut app.profile;
        let resp = ui.sheet("player", "Player", open, false, |ui, rc| {
            let Inner { body: b, foot, .. } = inner(rc, false);
            let stage = Rect::new(b.x, b.y, 360.0, b.h);
            ui.viewport("player_view", stage, &p.look);
            ui.tooltip("Drag to turn");
            let x = b.x + 384.0;
            ui.put(Rect::new(x, b.y, (b.right() - x).min(480.0), 28.0)).segmented("", &mut ed.tab, &["Body", "Face", "Clothing", "Colours", "Start"]);
            ui.scroll("player_tab", Rect::new(x, b.y + 44.0, b.right() - x, b.h - 44.0), |ui| {
                player_tab(ui, ed.tab, p);
                ui.space(16.0);
            });
            let (l, rest) = foot.split_left(120.0);
            if ui.put(l).button("Randomise", ButtonKind::Normal).clicked { ed.rolls += 1; p.look = random_look(entropy ^ ed.rolls.wrapping_mul(0x9E37)); }
            let (l, rest) = Rect::new(rest.x + 8.0, rest.y, rest.w - 8.0, rest.h).split_left(88.0);
            if ui.put(l).button("Reset", ButtonKind::Quiet).clicked { p.look = Appearance::default(); }
            let (d, _) = rest.split_right(120.0);
            done = ui.put(d).button("Done", ButtonKind::Primary).clicked;
        });
        SheetResponse { visible: resp.visible, close: resp.close || done }
    }
}

/// The controls of one Player tab (Body, Face, Clothing, Colours, Start), in the current area.
pub(super) fn player_tab(ui: &mut Ui, tab: usize, p: &mut PlayerProfile) {
    let th = ui.th;
                let a = &mut p.look;
                match tab {
                    0 => {
                        let mut build = a.build_pct as f32;
                        if ui.slider("Build", &mut build, BUILD.0 as f32..=BUILD.1 as f32, 5.0, Fmt::Named(&[(70.0, "Slim"), (100.0, "Medium"), (130.0, "Broad")])).changed { a.build_pct = build.round() as u8; }
                        let mut h = a.height_pct as f32 / 100.0;
                        if ui.slider("Height", &mut h, HEIGHT.0 as f32 / 100.0..=HEIGHT.1 as f32 / 100.0, 0.01, Fmt::Times).changed { a.height_pct = (h * 100.0).round() as u8; }
                        ui.section("Skin");
                        ui.swatches("", &mut a.skin, SKIN, true);
                    }
                    1 => {
                        ui.section("Face"); pick_grid(ui, "face", &mut a.face, FACES, 4);
                        ui.section("Hair"); pick_grid(ui, "hair", &mut a.hair_style, HAIR_STYLES, 4);
                        ui.swatches("Hair colour", &mut a.hair, HAIR, true);
                        ui.section("Beard"); pick_grid(ui, "beard", &mut a.beard, BEARDS, 5);
                        ui.section("Eyes"); ui.swatches("", &mut a.eyes, EYES, true);
                    }
                    2 => {
                        ui.section("Outfit"); pick_grid(ui, "outfit", &mut a.outfit, OUTFITS, 5);
                        ui.section("Hat"); pick_grid(ui, "hat", &mut a.hat, HATS, 4);
                        ui.section("Over the shoulders"); pick_grid(ui, "cloak", &mut a.cloak, CLOAKS, 3);
                    }
                    3 => {
                        ui.section("Top"); ui.swatches("", &mut a.top, CLOTH, true);
                        ui.section("Bottom"); ui.swatches("", &mut a.bottom, CLOTH, true);
                        ui.section("Accent"); ui.swatches("", &mut a.accent, CLOTH, true);
                        ui.section("Shoes"); ui.swatches("", &mut a.shoes, CLOTH, true);
                    }
                    _ => {
                        let name = &mut p.name;
                        ui.setting_row("Name", |ui, r| { ui.put(r).text_field("player_name", name, "What villagers call you", 24, false); });
                        ui.section("Starting kit");
                        p.kit = p.kit.min(KITS.len() as u8 - 1);
                        for (i, k) in KITS.iter().enumerate() {
                            let r = ui.alloc(ui.avail().w, 64.0);
                            let sel = p.kit as usize == i;
                            let resp = tile(ui, k.name, r, sel, 12.0, |ui, r, _| {
                                let (st1, st2) = if ui.on_paper { (TextStyle::BookEm, TextStyle::BookItalic) } else { (TextStyle::Headline, TextStyle::Callout) };
                                ui.text(r.x + 16.0, r.y + 10.0, k.name, st1, th.ink1);
                                ui.text_in(Rect::new(r.x + 16.0, r.y + 34.0, r.w * 0.55, 22.0), k.blurb, st2, th.ink2, Align::Left);
                                // The things themselves, right-aligned: you see what you get.
                                let n = k.items.len().min(8);
                                for (j, (key, _)) in k.items.iter().take(n).enumerate() {
                                    let sym = Sym::new(key);
                                    let reg = &ws_content::content().registry;
                                    let thing = if reg.block_ix.contains_key(&sym) { Thing::block(sym) } else { Thing::item(sym) };
                                    ui.thing(Rect::new(r.right() - 16.0 - (n - j) as f32 * 36.0, r.y + 16.0, 32.0, 32.0), thing, false);
                                }
                            });
                            if resp.clicked { p.kit = i as u8; }
                        }
                        ui.label("Creative worlds ignore the kit.", TextStyle::Caption, th.ink2);
                    }
                }
}

impl NewWorld {
    pub(super) fn set_start(&mut self, st: Start) {
        self.start = st;
        match st {
            Start::Classic => { self.settings.classic_valley = true; enforce_classic(&mut self.settings); self.settings.strange_truth.clear(); }
            Start::Truth => self.sync_truth(),
            Start::Describe => { self.settings.strange_truth.clear(); apply_chips(&mut self.settings, &self.chips); }
        }
    }
    pub(super) fn sync_truth(&mut self) {
        let own = ws_types::text::clean(&self.own_truth, 120);
        self.settings.strange_truth = if !own.is_empty() { own } else { match self.pick { Some(i) => TRUTHS[deal_truths(self.deal)[i.min(2)]].to_string(), None => String::new() } };
    }

    fn truth_block(&mut self, ui: &mut Ui) {
        let th = ui.th;
        ui.section("One strange truth");
        let deal = deal_truths(self.deal);
        let mut changed = false;
        for (i, t) in deal.iter().enumerate() {
            let r = ui.alloc(ui.avail().w, 44.0);
            let sel = self.pick == Some(i) && self.own_truth.is_empty();
            let text = TRUTHS[*t];
            if tile(ui, text, r, sel, 10.0, |ui, r, sel| {
                let c = if sel { th.ink1 } else { th.ink2 };
                ui.text_in(r.inset_xy(16.0, 0.0), text, TextStyle::Body, c, Align::Left);
            }).clicked { self.pick = Some(i); self.own_truth.clear(); changed = true; }
        }
        let r = ui.alloc(ui.avail().w, 36.0);
        let (sh, field) = r.split_right(96.0);
        if ui.put(Rect::new(field.x, field.y, field.w - 8.0, field.h)).text_field("own_truth", &mut self.own_truth, "Or write your own", 120, false).changed { changed = true; }
        if ui.put(sh).button("Shuffle", ButtonKind::Normal).clicked { self.deal = self.deal.wrapping_add(1); self.pick = None; changed = true; }
        ui.label("It becomes the first entry in this world's History, and you can revert it there.", TextStyle::Caption, th.ink3);
        if changed { self.sync_truth(); }
    }

    fn describe_block(&mut self, ui: &mut Ui, data: &HomeData) {
        let th = ui.th;
        ui.section("In your words");
        ui.text_area("describe_world", &mut self.words, "a drowned world where villagers worship lighthouses", 400, 3);
        if self.words != self.read_words { self.reread(); }
        if self.chips.is_empty() {
            ui.label(if self.words.trim().is_empty() { "Mention land, weather, people, magic, danger. Add \u{201C}where \u{2026}\u{201D} for a truth." } else { "Nothing to change yet. Try words like islands, frozen, peaceful, storms, magic." }, TextStyle::Caption, th.ink3);
        } else {
            ui.label("Understood so far. Click one to leave it out.", TextStyle::Caption, th.ink3);
            let chips = &self.chips;
            if let Some(i) = chip_flow(ui, chips.len(), |i| (chips[i].text.clone(), chips[i].on)) {
                self.chips[i].on = !self.chips[i].on;
                self.rebuild_from_chips();
            }
            ui.label(if data.ai_live() && self.settings.ai_enabled { "The AI will enrich this while the world forms." } else { "Read by the built-in imagination." }, TextStyle::Caption, th.ink3);
        }
    }

    /// Read the words again, keeping which chips the player switched off.
    pub(super) fn reread(&mut self) {
        self.read_words.clone_from(&self.words);
        let mut new = describe(&self.words);
        for c in &mut new { if self.chips.iter().any(|o| o.edit == c.edit && !o.on) { c.on = false; } }
        self.undo_chips();
        self.chips = new;
        apply_chips(&mut self.settings, &self.chips);
    }
    pub(super) fn rebuild_from_chips(&mut self) { self.undo_chips(); apply_chips(&mut self.settings, &self.chips); }
    /// Put back the default for everything the current chips set.
    fn undo_chips(&mut self) {
        let d = WorldSettings::default();
        for c in &self.chips {
            match &c.edit { ChipEdit::Opt(o, _) => set(&mut self.settings, *o, get(&d, *o)), ChipEdit::Truth(_) => self.settings.strange_truth.clear() }
        }
        enforce_classic(&mut self.settings);
    }

    /// The action for "Create World".
    pub fn create(&mut self, entropy: u64) -> UiAction {
        let mut s = self.settings.clone();
        if self.start == Start::Classic { s.strange_truth.clear(); }
        if !s.classic_valley && s.seed == CLASSIC_SEED { s.seed = random_seed(entropy, self.names); }
        enforce_classic(&mut s);
        s.sanitize();
        let mut name = ws_types::text::clean(&self.name, 32);
        if name.is_empty() { name = world_name(entropy ^ self.names); }
        let words = if self.start == Start::Describe { ws_types::text::clean(&self.words, 400) } else { String::new() };
        UiAction::CreateWorld { name, settings: Box::new(s), words }
    }
}
