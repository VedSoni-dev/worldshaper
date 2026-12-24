//! Stand-in for the UI bridge, used only while ws-ui's screens do not exist yet. Same interface as `uihost.rs`.
//! With it the game starts straight in the world with no menus.
use crate::input::Bindings;
use std::sync::Arc;
use ws_save::WorldMeta;
use ws_types::*;
use ws_ui::{DrawList, UiAction, UiInput};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum UiMode<'a> { Home, Loading { name: &'a str, progress: f32 }, Playing }
pub struct UiView<'a> { pub mode: UiMode<'a>, pub snap: &'a Snapshot, pub yaw: f32, pub pitch: f32, pub debug: Option<&'a str> }
#[derive(Clone, Copy, Debug, Default)]
pub struct UiFrameOut { pub wants_pointer: bool, pub wants_keys: bool, pub pause: bool, pub text_cursor: bool }
#[derive(Clone, Debug, Default)]
pub struct AiInfo { pub ready: bool, pub busy: bool, pub offline: bool, pub capped: bool, pub key_tail: String, pub key_from_env: bool }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ImportStage { Reading, Done, Failed }

pub struct UiHost { atlas: Vec<u8> }
impl UiHost {
    pub const HAS_MENUS: bool = false;
    pub fn new() -> UiHost { UiHost { atlas: vec![0; 4] } }
    pub fn set_registry(&mut self, _r: Arc<Registry>) {}
    pub fn event(&mut self, _e: &RenderEvent) {}
    pub fn notify(&mut self, text: &str, ok: bool) { if ok { log::info!("{text}") } else { log::warn!("{text}") } }
    pub fn frame(&mut self, _input: &UiInput, _view: &UiView, _settings: &mut AppSettings, _actions: &mut Vec<UiAction>) -> UiFrameOut { UiFrameOut::default() }
    pub fn draw(&self) -> Option<&DrawList> { None }
    pub fn atlas(&self) -> &[u8] { &self.atlas }
    pub fn take_copy(&mut self) -> Option<String> { None }
    pub fn go_home(&mut self) {}
    pub fn enter_game(&mut self) {}
    pub fn set_worlds(&mut self, _worlds: &[WorldMeta], _open: Option<(&str, &HudView)>, _now: u64) {}
    pub fn set_creations(&mut self, _c: &[Creation]) {}
    pub fn set_ai(&mut self, _a: &AiInfo) {}
    pub fn set_import(&mut self, _file: &str, _stage: ImportStage, _reason: &str, _world: &str) {}
    pub fn clear_import(&mut self) {}
    pub fn set_bindings(&mut self, _b: &Bindings, _listening: Option<Action>) {}
}
