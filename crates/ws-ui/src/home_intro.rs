//! First launch: the live valley (the menu's own camera tour, drawn by ws-app/hero.rs) plays full screen while a
//! few lines say what the game is, then one "Start Tutorial" button. Answering it, or skipping,
//! hands over to the character creator (`super::paper::first_run`). This file draws only the words.
use super::{craft::*, main::HomeUi};
use crate::valley::CREAM;
use crate::*;

const LINES: [&str; 3] = [
    "This is your valley. Every block of it is real.",
    "Dig it up, chop it down, build what you like.",
    "Creatures and people live here, and what you do changes it.",
];
/// Each line's time on screen, after a breath for the land to appear.
const LEAD: f32 = 1.5;
const LINE: f32 = 3.4;
const FADE: f32 = 0.6;
/// When the button starts to appear.
pub(super) const BUTTON_AT: f32 = LEAD + LINE * LINES.len() as f32;

pub(super) fn button_rect(c: Rect) -> Rect { Rect::new(((c.w - 300.0) * 0.5).round(), (c.h * 0.80).round(), 300.0, 58.0) }

pub(super) fn intro(h: &mut HomeUi, ui: &mut Ui) {
    let c = ui.canvas();
    if ui.a11y().reduce_motion { h.intro_t = h.intro_t.max(BUTTON_AT + 2.0); }
    h.intro_t += ui.dt();
    let t = h.intro_t;

    // Shade under the words only; the valley above stays clear.
    let top = c.h * 0.46;
    ui.gradient(Rect::new(0.0, top, c.w, c.h - top), 0.0, rgba(0x0C0E12, 0.0), rgba(0x0C0E12, 0.78));

    for (i, line) in LINES.iter().enumerate() {
        let at = t - LEAD - LINE * i as f32;
        let a = (at / FADE).min((LINE - at) / FADE).clamp(0.0, 1.0);
        if a > 0.0 {
            ui.with_alpha(a, |ui| ui.with_text_shadow(|ui| ui.write_in(Rect::new(20.0, c.h * 0.80, c.w - 40.0, 44.0), line, Typeface::Fell, 30.0, rgb(CREAM), Align::Center)));
        }
    }

    let words = ((t - BUTTON_AT) / 0.8).clamp(0.0, 1.0);
    let button = ((t - BUTTON_AT - 0.5) / 0.6).clamp(0.0, 1.0);
    let ready = button > 0.5;
    if words > 0.0 {
        ui.with_alpha(words, |ui| ui.with_text_shadow(|ui| {
            ui.write_in(Rect::new(0.0, button_rect(c).y - 62.0, c.w, 40.0), "Come and learn the basics.", Typeface::Fell, 30.0, rgb(CREAM), Align::Center);
        }));
    }
    let mut start = false;
    if button > 0.0 { ui.with_alpha(button, |ui| start = tag(ui, "Start Tutorial", button_rect(c), Tag::Stamp).clicked); }
    start = ready && (start || ui.key(UiKey::Enter) || ui.key(UiKey::Space));

    // Skip is there from the first moment, on a dark tab so it reads over a bright sky.
    let sr = Rect::new(c.w - 116.0, 20.0, 96.0, 40.0);
    let id = ui.id("intro-skip");
    let skip = ui.interact_r(id, sr, 4.0);
    ui.fill(sr, 8.0, rgba(0x0C0E12, if skip.hovered || skip.focused { 0.66 } else { 0.46 }));
    ui.with_text_shadow(|ui| ui.write_in(sr, "Skip", Typeface::Fell, 21.0, rgba(CREAM, if skip.hovered || skip.focused { 1.0 } else { 0.85 }), Align::Center));

    if start { h.intro_done = true; ui.sound("open"); }
    else if skip.clicked || ui.key(UiKey::Escape) { h.intro_done = true; ui.sound("close"); }
}
