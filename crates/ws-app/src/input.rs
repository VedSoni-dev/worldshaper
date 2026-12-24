//! Key codes and rebindable actions.
//! A key code (the `u16` in `AppSettings::keys`) is the macOS virtual key code for keyboard keys
//! and `MOUSE + n` for mouse buttons (0 left, 1 right, 2 middle).
use ws_types::{Action, AppSettings};
use ws_ui::UiKey;

pub const MOUSE: u16 = 0x200;
pub const NONE: u16 = 0xFFFF;

pub mod vk {
    pub const A: u16 = 0; pub const S: u16 = 1; pub const D: u16 = 2; pub const F: u16 = 3; pub const H: u16 = 4; pub const G: u16 = 5; pub const Z: u16 = 6; pub const X: u16 = 7;
    pub const C: u16 = 8; pub const V: u16 = 9; pub const Q: u16 = 12; pub const W: u16 = 13; pub const E: u16 = 14; pub const R: u16 = 15; pub const T: u16 = 17; pub const M: u16 = 46;
    pub const RETURN: u16 = 36; pub const TAB: u16 = 48; pub const SPACE: u16 = 49; pub const BACKSPACE: u16 = 51; pub const ESCAPE: u16 = 53;
    pub const RCMD: u16 = 54; pub const CMD: u16 = 55; pub const SHIFT: u16 = 56; pub const OPTION: u16 = 58; pub const CONTROL: u16 = 59; pub const RSHIFT: u16 = 60; pub const RCONTROL: u16 = 62;
    pub const F1: u16 = 122; pub const F2: u16 = 120; pub const F3: u16 = 99; pub const F4: u16 = 118; pub const F5: u16 = 96; pub const F11: u16 = 103;
    pub const HOME: u16 = 115; pub const END: u16 = 119; pub const DELETE: u16 = 117; pub const PAGE_UP: u16 = 116; pub const PAGE_DOWN: u16 = 121;
    pub const LEFT: u16 = 123; pub const RIGHT: u16 = 124; pub const DOWN: u16 = 125; pub const UP: u16 = 126; pub const KP_ENTER: u16 = 76;
}

const NAMES: &[(u16, &str)] = &[
    (0, "A"), (1, "S"), (2, "D"), (3, "F"), (4, "H"), (5, "G"), (6, "Z"), (7, "X"), (8, "C"), (9, "V"), (11, "B"), (12, "Q"), (13, "W"), (14, "E"), (15, "R"), (16, "Y"), (17, "T"),
    (18, "1"), (19, "2"), (20, "3"), (21, "4"), (22, "6"), (23, "5"), (24, "="), (25, "9"), (26, "7"), (27, "-"), (28, "8"), (29, "0"), (30, "]"), (31, "O"), (32, "U"), (33, "["), (34, "I"), (35, "P"),
    (36, "Return"), (37, "L"), (38, "J"), (39, "'"), (40, "K"), (41, ";"), (42, "\\"), (43, ","), (44, "/"), (45, "N"), (46, "M"), (47, "."), (48, "Tab"), (49, "Space"), (50, "`"), (51, "Backspace"), (53, "Esc"),
    (54, "Right Cmd"), (55, "Cmd"), (56, "Shift"), (57, "Caps Lock"), (58, "Option"), (59, "Control"), (60, "Right Shift"), (61, "Right Option"), (62, "Right Control"),
    (65, "Pad ."), (67, "Pad *"), (69, "Pad +"), (75, "Pad /"), (76, "Pad Enter"), (78, "Pad -"), (82, "Pad 0"), (83, "Pad 1"), (84, "Pad 2"), (85, "Pad 3"), (86, "Pad 4"), (87, "Pad 5"), (88, "Pad 6"), (89, "Pad 7"), (91, "Pad 8"), (92, "Pad 9"),
    (96, "F5"), (97, "F6"), (98, "F7"), (99, "F3"), (100, "F8"), (101, "F9"), (103, "F11"), (109, "F10"), (111, "F12"), (115, "Home"), (116, "Page Up"), (117, "Delete"), (118, "F4"), (119, "End"), (120, "F2"), (121, "Page Down"), (122, "F1"),
    (123, "Left"), (124, "Right"), (125, "Down"), (126, "Up"),
    (MOUSE, "Left Mouse"), (MOUSE + 1, "Right Mouse"), (MOUSE + 2, "Middle Mouse"), (MOUSE + 3, "Mouse 4"), (MOUSE + 4, "Mouse 5"),
];
/// Name shown in the controls list.
pub fn key_name(code: u16) -> &'static str { NAMES.iter().find(|n| n.0 == code).map(|n| n.1).unwrap_or(if code == NONE { "None" } else { "Key" }) }
/// For scripts: "w", "Space", "left mouse" -> code.
pub fn key_code(name: &str) -> Option<u16> {
    let n = name.trim();
    NAMES.iter().find(|x| x.1.eq_ignore_ascii_case(n)).map(|x| x.0).or(match n.to_ascii_lowercase().as_str() {
        "enter" => Some(vk::RETURN), "escape" => Some(vk::ESCAPE), "ctrl" => Some(vk::CONTROL), "lmb" => Some(MOUSE), "rmb" => Some(MOUSE + 1), "mmb" => Some(MOUSE + 2), _ => None,
    })
}
pub fn action_by_name(name: &str) -> Option<Action> {
    let n = name.trim().to_ascii_lowercase();
    Action::ALL.iter().copied().find(|a| format!("{a:?}").to_ascii_lowercase() == n)
}

pub fn default_key(a: Action) -> u16 {
    use Action::*;
    match a {
        Forward => vk::W, Back => vk::S, Left => vk::A, Right => vk::D, Jump => vk::SPACE, Sprint => vk::SHIFT, Crouch => vk::CONTROL,
        Dig => MOUSE, Use => MOUSE + 1, Pick => MOUSE + 2, Drop => vk::Q, Inventory => vk::E, Talk => vk::T, Describe => vk::G,
        Fuse => vk::F, Cast => vk::R, NextSpell => vk::X, History => vk::H, Map => vk::M, Camera => vk::V, HideUi => vk::F1, Screenshot => vk::F2, Pause => vk::ESCAPE, Fly => vk::Z,
    }
}

pub const ACTIONS: usize = 24;
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Bindings { keys: [u16; ACTIONS] }
impl Bindings {
    pub fn from_settings(s: &AppSettings) -> Bindings {
        let mut keys = [NONE; ACTIONS];
        for a in Action::ALL { keys[*a as usize] = default_key(*a); }
        for (a, k) in &s.keys { keys[*a as usize] = *k; }
        Bindings { keys }
    }
    pub fn key(&self, a: Action) -> u16 { self.keys[a as usize] }
    /// Actions bound to this key (a key may drive more than one).
    pub fn actions(&self, code: u16) -> impl Iterator<Item = Action> + '_ { Action::ALL.iter().copied().filter(move |a| self.keys[*a as usize] == code) }
}
/// Store a new binding in the settings as an override (or drop the override when it equals the default).
/// Any other action on the same key loses it, so one key never does two things by accident.
pub fn rebind(s: &mut AppSettings, a: Action, code: u16) {
    let current = Bindings::from_settings(s);
    for other in Action::ALL {
        if *other != a && current.key(*other) == code && code != NONE {
            s.keys.retain(|k| k.0 != *other);
            s.keys.push((*other, NONE));
        }
    }
    s.keys.retain(|k| k.0 != a);
    if code != default_key(a) { s.keys.push((a, code)); }
}

/// Fixed menu keys.
pub fn ui_key(code: u16, cmd: bool) -> Option<UiKey> {
    if cmd { return match code { vk::A => Some(UiKey::SelectAll), vk::C => Some(UiKey::Copy), vk::V => Some(UiKey::Paste), _ => None }; }
    Some(match code {
        vk::RETURN | vk::KP_ENTER => UiKey::Enter, vk::ESCAPE => UiKey::Escape, vk::TAB => UiKey::Tab, vk::BACKSPACE => UiKey::Backspace, vk::DELETE => UiKey::Delete,
        vk::LEFT => UiKey::Left, vk::RIGHT => UiKey::Right, vk::UP => UiKey::Up, vk::DOWN => UiKey::Down, vk::HOME => UiKey::Home, vk::END => UiKey::End, vk::SPACE => UiKey::Space,
        18 => UiKey::Digit(1), 19 => UiKey::Digit(2), 20 => UiKey::Digit(3), 21 => UiKey::Digit(4), 23 => UiKey::Digit(5), 22 => UiKey::Digit(6), 26 => UiKey::Digit(7), 28 => UiKey::Digit(8), 25 => UiKey::Digit(9), 29 => UiKey::Digit(0),
        _ => return None,
    })
}
/// Hotbar slot for a digit key.
pub fn digit(code: u16) -> Option<u8> { match ui_key(code, false) { Some(UiKey::Digit(n)) if n >= 1 => Some(n - 1), _ => None } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_action_has_a_named_default_and_no_two_share_a_key() {
        assert_eq!(Action::ALL.len(), ACTIONS);
        let b = Bindings::from_settings(&AppSettings::default());
        for a in Action::ALL { assert_ne!(key_name(b.key(*a)), "Key", "{a:?}"); assert_eq!(b.actions(b.key(*a)).count(), 1, "{a:?}"); }
    }
    #[test]
    fn rebinding_moves_a_key_and_round_trips_through_settings() {
        let mut s = AppSettings::default();
        rebind(&mut s, Action::Jump, vk::E); // E was Inventory
        let b = Bindings::from_settings(&s);
        assert_eq!(b.key(Action::Jump), vk::E);
        assert_eq!(b.key(Action::Inventory), NONE);
        rebind(&mut s, Action::Jump, vk::SPACE);
        assert!(!s.keys.iter().any(|k| k.0 == Action::Jump));
        assert_eq!(key_code("space"), Some(vk::SPACE));
        assert_eq!(action_by_name("forward"), Some(Action::Forward));
    }
}
