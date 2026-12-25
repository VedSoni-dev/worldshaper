//! Bridge to ws-ui: runs the right screens each frame, keeps the menu data current and turns what the
//! rest of the app knows (worlds on disk, creations, AI state, key bindings) into the plain data the UI wants.
use crate::game::thumb_id;
use crate::input::{self, Bindings};
use std::sync::Arc;
use ws_save::WorldMeta;
use ws_types::*;
use ws_ui::home::{AgentChoice, AiTest, CreationCard, HomeData, HomeUi, ImportView, StepState, TestState, WorldCard};
use ws_ui::game::GameUi;
use ws_ui::{rgba, A11y, Cursor, DrawList, Rect, TextStyle, ToastKind, Ui, UiAction, UiInput};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum UiMode<'a> { Home, Loading { name: &'a str, progress: f32, /** image id of the world's picture, 0 = none */ thumb: u64, /** newest History title */ line: &'a str }, Playing }
pub struct UiView<'a> { pub mode: UiMode<'a>, pub snap: &'a Snapshot, pub yaw: f32, pub pitch: f32, pub debug: Option<&'a str>, /** full-screen colour washes drawn before anything else (Home backdrop covers) */ pub under: &'a [ws_ui::Draw] }
#[derive(Clone, Copy, Debug, Default)]
pub struct UiFrameOut { pub wants_pointer: bool, pub wants_keys: bool, pub pause: bool, pub text_cursor: bool, pub hud_hidden: bool }
#[derive(Clone, Debug, Default)]
pub struct AiInfo { pub providers: Vec<(AiProvider, bool, String)>, pub in_use: AiProvider, pub key_tail: String, pub key_from_env: bool, /** (name, command, ready, status) */ pub agents: Vec<(String, String, bool, String)>, /** None = never run; Some((running, ok, millis, line)) */ pub test: Option<(bool, bool, u32, String)>, pub test_on: AiProvider, /** for the in-game AI tab */ pub page: ws_ui::game::AiPage }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ImportStage { Reading, Checking, Done, FailedRead, FailedCheck }

pub struct UiHost { ui: Ui, home: HomeUi, game: GameUi, data: HomeData, notes: Vec<(String, ToastKind)>, copy: Option<String>, drawn: bool, load_shown: f32 }

impl Default for UiHost { fn default() -> Self { Self::new() } }
impl UiHost {
    pub fn new() -> UiHost {
        let data = HomeData { version: env!("CARGO_PKG_VERSION").to_string(), ai_in_use: AiProvider::Off, ..Default::default() };
        ws_ui::guide::KEEP.store(true, std::sync::atomic::Ordering::Relaxed);
        UiHost { ui: Ui::new(), home: HomeUi::new(), game: GameUi::new(), data, notes: Vec::new(), copy: None, drawn: false, load_shown: 0.0 }
    }
    pub fn set_registry(&mut self, r: Arc<Registry>) { self.game.set_registry(r); }
    pub fn event(&mut self, e: &RenderEvent) { self.game.event(e); }
    /// A short message from the app itself ("Exported …", "Can't save: …").
    pub fn notify(&mut self, text: &str, ok: bool) {
        if ok { log::info!("{text}") } else { log::warn!("{text}") }
        if self.notes.len() < 4 { self.notes.push((text::clean(text, 160), if ok { ToastKind::Good } else { ToastKind::Bad })); }
    }
    /// Help for beginners: `?` pressed in the world, and whether the History key is being held (ws-ui guide.rs).
    pub fn help_key(&mut self) { self.game.guide.press_help(); }
    pub fn help_hold(&mut self, held: bool, dt: f32) { self.game.guide.hold_help(held, dt); }
    /// The talker's mouth on screen (0..1 of the view) and which spell `Cast` would send.
    pub fn set_talk(&mut self, mouth: Option<[f32; 2]>, spell: usize) { let c = self.ui.canvas(); self.game.set_talk_anchor(mouth.map(|m| [m[0] * c.w, m[1] * c.h])); self.game.set_spell(spell); }
    /// What is being thought of on the Describe or Fuse page.
    pub fn idea(&self, snap: &Snapshot) -> Option<ws_ui::game::Idea> { self.game.idea(&snap.hud) }
    pub fn set_offer(&mut self, offer: Option<ws_ui::game::Offer>, words: Option<(&str, Vec<(String, bool)>)>) { self.game.set_offer(offer); if let Some((t, w)) = words { self.game.set_describe_words(t, w); } }
    pub fn talk_open(&self) -> bool { self.game.overlay() == ws_ui::game::Overlay::Talk }
    pub fn map_open(&self) -> bool { self.game.overlay() == ws_ui::game::Overlay::Map }
    pub fn set_map(&mut self, m: (u64, [f32; 2], f32)) { self.game.set_map_image(Some(m)); }
    pub fn go_home(&mut self) { self.game.close(); self.game.guide.close(); }
    pub fn enter_game(&mut self) { self.game.close(); self.home.close_all(); }
    /// A sheet (New World, My Worlds, Settings...) covers most of the Home backdrop.
    pub fn sheet_open(&self) -> bool { self.home.screen().is_some() }
    /// Right edge of the signpost's longest board, as a share of the width.
    pub fn signpost_right(&self) -> f32 { let c = self.ui.canvas(); if c.w < 1.0 { 0.35 } else { ws_ui::home::signpost_boards(c).iter().map(|b| b.right()).fold(0.0, f32::max) / c.w } }
    /// The first-run card is on screen.
    pub fn in_intro(&self) -> bool { self.greeting() && !self.home.intro_done() }
    pub fn greeting(&self) -> bool { self.data.first_run && self.home.greeting() }
    pub fn take_copy(&mut self) -> Option<String> { self.copy.take() }
    pub fn draw(&self) -> Option<&DrawList> { self.drawn.then(|| self.ui.draw_list()) }
    pub fn atlas(&self) -> &[u8] { self.ui.atlas() }

    pub fn frame(&mut self, input: &UiInput, view: &UiView, settings: &mut AppSettings, actions: &mut Vec<UiAction>) -> UiFrameOut {
        self.ui.begin_frame(input, &A11y::from_settings(settings));
        for (t, k) in self.notes.drain(..) { self.ui.toast(&t, k); }
        let mut out = UiFrameOut::default();
        match view.mode {
            UiMode::Home => {
                for d in view.under { if let ws_ui::Draw::Box { r, radius, fill, fill2, .. } = d { self.ui.gradient(*r, *radius, *fill, *fill2); } }
                self.data.in_game = false;
                actions.append(&mut self.home.frame(&mut self.ui, &self.data, settings));
                out.wants_pointer = true;
                self.load_shown = 0.0;
            }
            UiMode::Loading { name, progress, thumb, line } => {
                // The card never runs backwards, whatever the scheduler reports frame to frame.
                self.load_shown = self.load_shown.max(progress).min(1.0);
                ws_ui::home::loading(&mut self.ui, &ws_ui::home::LoadingView { name: if name.is_empty() { "Worldshaper" } else { name }, thumb, line, progress: self.load_shown });
                out.wants_pointer = true;
            }
            UiMode::Playing => {
                self.load_shown = 0.0;
                self.game.set_view(view.yaw, view.pitch);
                actions.append(&mut self.game.frame(&mut self.ui, view.snap, settings));
                out.wants_pointer = self.game.wants_cursor();
                out.pause = self.game.pauses_sim();
                out.hud_hidden = self.game.hud_hidden();
            }
        }
        if let Some(d) = view.debug {
            let ink = self.ui.th.ink1;
            let lh = self.ui.line_h(TextStyle::NumSmall);
            let n = d.lines().count() as f32;
            self.ui.fill(Rect::new(16.0, 64.0, 560.0, n * lh + 16.0), 8.0, rgba(0x0E1114, 0.6));
            for (i, line) in d.lines().enumerate() { self.ui.text(24.0, 72.0 + i as f32 * lh, line, TextStyle::NumSmall, ink); }
        }
        let o = self.ui.end_frame();
        out.wants_keys = o.wants_keys;
        out.text_cursor = o.cursor == Cursor::Text;
        if let Some(c) = o.copy { self.copy = Some(c.to_string()); }
        self.drawn = true;
        out
    }

    // ---------------------------------------------------------------- menu data
    pub fn set_worlds(&mut self, worlds: &[WorldMeta], thumbs: &[String], open: Option<(&str, &HudView)>, now: u64) {
        self.data.worlds.clear();
        for w in worlds {
            let mut card = WorldCard {
                id: w.id.clone(), name: w.name.clone(), thumb: if thumbs.contains(&w.id) { thumb_id(&w.id) } else { 0 }, day: w.day, laws: w.laws, play_secs: (w.play_ticks / TPS as u64).min(u32::MAX as u64) as u32, mode: w.mode, bytes: w.bytes,
                last_played: w.last_played, now, forked_from: w.forked_from.as_ref().map(|id| worlds.iter().find(|x| x.id == *id).map(|x| x.name.clone()).unwrap_or_else(|| "another world".into())).unwrap_or_default(), truth: String::new(), history: Vec::new(),
            };
            if let Some((id, hud)) = open && id == w.id {
                card.laws = hud.laws.iter().filter(|l| matches!(l.status, LawStatus::Active | LawStatus::Locked)).count() as u32;
                card.truth = hud.settings.strange_truth.clone(); card.mode = hud.mode;
                card.history = hud.history.iter().rev().take(5).map(|h| h.title.clone()).collect();
            }
            self.data.worlds.push(card);
        }
    }
    pub fn set_presets(&mut self, p: Vec<(String, WorldSettings)>) { self.data.presets = p; }
    /// Nothing has ever been played here: Home greets instead of listing.
    pub fn set_first_run(&mut self, first: bool) { self.data.first_run = first; }
    pub fn set_creations(&mut self, list: &[Creation]) {
        self.data.creations.clear();
        for c in list { self.data.creations.push(creation_card(c)); }
    }
    pub fn set_ai(&mut self, a: &AiInfo) {
        if self.data.ai != a.providers { self.data.ai = a.providers.clone(); }
        self.data.ai_in_use = a.in_use;
        if self.data.key_tail != a.key_tail { self.data.key_tail = a.key_tail.clone(); }
        self.data.key_from_env = a.key_from_env;
        if self.data.agents.len() != a.agents.len() || self.data.agents.iter().zip(&a.agents).any(|(d, n)| d.command != n.1 || d.ready != n.2 || d.status != n.3) {
            self.data.agents = a.agents.iter().map(|(name, command, ready, status)| AgentChoice { name: name.clone(), command: command.clone(), ready: *ready, status: status.clone() }).collect();
        }
        let test = match &a.test {
            None => AiTest::default(),
            Some((true, _, _, _)) => AiTest { state: TestState::Running, provider: a.test_on, millis: 0, line: String::new() },
            Some((false, ok, millis, line)) => AiTest { state: if *ok { TestState::Passed } else { TestState::Failed }, provider: a.test_on, millis: *millis, line: line.clone() },
        };
        if self.data.ai_test != test { self.data.ai_test = test; }
        if self.game.ai != a.page { self.game.ai = a.page.clone(); }
    }
    pub fn set_import(&mut self, file: &str, stage: ImportStage, reason: &str, world: &str) {
        let name = std::path::Path::new(file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| file.to_string());
        let steps = ["Read the file", "Check sizes and contents", "Build your own copy"];
        let (done, failed_at) = match stage { ImportStage::Reading => (0, None), ImportStage::Checking => (1, None), ImportStage::Done => (3, None), ImportStage::FailedRead => (0, Some(0)), ImportStage::FailedCheck => (1, Some(1)) };
        let state = |i: usize| if failed_at == Some(i) { StepState::Failed } else if i < done { StepState::Ok } else if i == done && failed_at.is_none() { StepState::Working } else { StepState::Pending };
        self.data.import = ImportView { file: text::clean(&name, 64), steps: steps.iter().enumerate().map(|(i, s)| (s.to_string(), state(i), if failed_at == Some(i) { text::clean(reason, 160) } else { String::new() })).collect(), world: world.to_string(), warnings: Vec::new() };
    }
    pub fn set_bindings(&mut self, b: &Bindings, listening: Option<Action>) {
        self.data.bindings.clear();
        for a in Action::ALL { let k = b.key(*a); if k != input::NONE { self.data.bindings.push((*a, input::key_name(k).to_string())); } }
        self.data.listening = listening;
    }
}

/// Plain facts about a saved creation, from its own data and the engine's hard limits.
fn creation_card(c: &Creation) -> CreationCard {
    let (props, origin, rules) = match c {
        Creation::Block(d) => (d.props, &d.origin, d.rules.len()), Creation::Item(d) => (d.props, &d.origin, d.rules.len()), Creation::Species(d) => (d.props, &d.origin, d.rules.len()),
        Creation::Spell(d) => (d.props, &d.origin, d.rules.len()), Creation::Building(d) => (Props::EMPTY, &d.origin, 0),
    };
    let made_from = match origin {
        Origin::Player { parents, words } if !words.is_empty() => format!("Imagined from \u{201C}{}\u{201D}", text::clean(words, 80)),
        Origin::Player { parents, .. } if !parents.is_empty() => format!("Fused from {}", parents.iter().map(|p| text::title_case(&p.key.as_str().replace('_', " "))).collect::<Vec<_>>().join(" + ")),
        Origin::Player { .. } => "Made by hand".into(), Origin::Director => "The world made this".into(), Origin::Magic => "Made by magic".into(), Origin::Imported => "Brought in from a file".into(), Origin::Core => String::new(),
    };
    let p = |x: Prop| props.get(x);
    let mut behaviours: Vec<String> = Vec::new();
    for (on, line) in [
        (p(Prop::Spread) > 0, "Spreads to the ground around it"), (p(Prop::Explosive) > 0, "Can explode"), (p(Prop::Flammable) > 40, "Catches fire easily"), (p(Prop::Glow) > 0, "Gives off light"),
        (p(Prop::Aggressive) > 50, "Attacks on sight"), (p(Prop::Tameable) > 30, "Can be tamed"), (p(Prop::Flying) > 0, "Flies"), (p(Prop::Healing) > 0, "Heals what touches or eats it"), (p(Prop::Toxic) > 0, "Poisonous"),
        (p(Prop::Edible) > 0, "Can be eaten"), (p(Prop::Levity) > 50, "Floats"), (p(Prop::Nocturnal) > 50, "Wakes at night"), (p(Prop::Growth) > 0, "Grows over time"),
    ] { if on && behaviours.len() < 3 { behaviours.push(line.to_string()); } }
    if behaviours.len() < 3 && rules > 0 { behaviours.push(format!("Has {rules} behaviour{} of its own", if rules == 1 { "" } else { "s" })); }
    let mut limits_notes = Vec::new();
    if p(Prop::Spread) > 0 { limits_notes.push(format!("Spreads to at most {} blocks at a time", limits::SPREAD_COUNT)); }
    if matches!(c, Creation::Species(_)) { limits_notes.push(format!("At most {} of its kind near you", limits::PER_SPECIES)); }
    if p(Prop::Explosive) > 0 { limits_notes.push(format!("Explosions reach at most {} blocks", limits::EFFECT_RADIUS)); }
    if let Creation::Building(d) = c { limits_notes.push(format!("{} x {} x {} blocks", d.size.0, d.size.1, d.size.2)); }
    CreationCard { thing: c.thing(), name: text::clean(c.name(), limits::NAME_LEN), origin: String::new(), made_from, props: props.top(6), behaviours, limits: limits_notes }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn creation_cards_say_only_what_the_data_says() {
        let d = BlockDef { key: Sym::new("ashbark_test"), name: "Ashbark\u{202E}".into(), props: Props::of(&[(Prop::Spread, 30), (Prop::Glow, 60), (Prop::Solid, 100)]), origin: Origin::Player { parents: vec![Thing::block(Sym::new("pine_log")), Thing::block(Sym::new("ash"))], words: String::new() }, ..Default::default() };
        let card = creation_card(&Creation::Block(d));
        assert_eq!(card.name, "Ashbark");
        assert_eq!(card.made_from, "Fused from Pine Log + Ash");
        assert!(card.behaviours.contains(&"Gives off light".to_string()) && card.behaviours.len() <= 3);
        assert!(card.limits.iter().any(|l| l.contains("4 blocks")));
        assert_eq!(card.props[0], (Prop::Solid, 100));
    }
}
