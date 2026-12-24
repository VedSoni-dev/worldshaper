//! Settings: Graphics, Performance, Controls (with rebinding), Audio, Accessibility, AI, General.
//! Every `AppSettings` field has exactly one control here (the profile lives in the Player sheet).
use super::{main::{inner, HomeUi, Inner, Screen}, model::*};
use crate::*;
use ws_types::*;

#[derive(Default)]
pub struct SettingsEd {
    pub tab: usize,
    key: String,
    buf: String,
}

pub const TABS: [(&str, Icon); 7] = [
    ("Graphics", Icon::Sun), ("Performance", Icon::Bolt), ("Controls", Icon::Hand), ("Audio", Icon::Sound),
    ("Accessibility", Icon::Eye), ("AI", Icon::Spark), ("General", Icon::Gear),
];

const FPS: [u16; 5] = [30, 60, 90, 120, 0];
const BG_FPS: [u16; 4] = [5, 10, 15, 30];

fn num(ui: &mut Ui, label: &str, v: f32, lo: f32, hi: f32, step: f32, fmt: Fmt, help: &str) -> Option<f32> {
    let mut f = v.clamp(lo, hi);
    let r = ui.slider(label, &mut f, lo..=hi, step, fmt);
    if !help.is_empty() { ui.tooltip(help); }
    (r.changed && f != v).then_some(f)
}
fn u8s(ui: &mut Ui, label: &str, v: &mut u8, lo: u8, hi: u8, step: u8, fmt: Fmt, help: &str) {
    if let Some(f) = num(ui, label, *v as f32, lo as f32, hi as f32, step as f32, fmt, help) { *v = f.round() as u8; }
}
fn flag(ui: &mut Ui, label: &str, v: &mut bool, help: &str) {
    ui.toggle(label, v);
    if !help.is_empty() { ui.tooltip(help); }
}
fn pick<T: Copy + PartialEq>(ui: &mut Ui, label: &str, v: &mut T, all: &[T], names: &[&str], help: &str) {
    let mut i = all.iter().position(|x| x == v).unwrap_or(0);
    if ui.segmented(label, &mut i, names).changed { *v = all[i.min(all.len() - 1)]; }
    if !help.is_empty() { ui.tooltip(help); }
}

/// Put one tab back to its defaults.
pub fn reset_tab(app: &mut AppSettings, tab: usize) {
    let d = AppSettings::default();
    match tab {
        0 => { app.quality = d.quality; app.view_chunks = d.view_chunks; app.render_scale_pct = d.render_scale_pct; app.brightness_pct = d.brightness_pct; app.fov = d.fov; app.shadows = d.shadows; app.bloom = d.bloom; app.clouds = d.clouds; app.particles_pct = d.particles_pct; app.fullscreen = d.fullscreen; }
        1 => { app.fps_cap = d.fps_cap; app.background_fps = d.background_fps; app.battery_mode = d.battery_mode; app.thermal_auto = d.thermal_auto; }
        2 => { app.mouse_sensitivity_pct = d.mouse_sensitivity_pct; app.invert_y = d.invert_y; app.toggle_sprint = d.toggle_sprint; app.toggle_crouch = d.toggle_crouch; app.keys.clear(); }
        3 => { app.vol_master = d.vol_master; app.vol_music = d.vol_music; app.vol_world = d.vol_world; app.vol_voices = d.vol_voices; app.vol_ui = d.vol_ui; }
        4 => { app.ui_scale_pct = d.ui_scale_pct; app.large_text = d.large_text; app.high_contrast = d.high_contrast; app.reduce_motion = d.reduce_motion; app.reduce_flashes = d.reduce_flashes; app.color_vision = d.color_vision; app.captions = d.captions; app.view_bob = d.view_bob; }
        5 => app.ai_model = d.ai_model,
        _ => {}
    }
}

pub(super) fn settings(h: &mut HomeUi, ui: &mut Ui, data: &HomeData, app: &mut AppSettings, open: bool) -> SheetResponse {
    let ed = &mut h.set;
    ed.tab = ed.tab.min(TABS.len() - 1);
    let mut done = false;
    let mut go_player = false;
    let resp = ui.sheet("settings", "Settings", open, true, |ui, rc| {
        let th = ui.th;
        let Inner { body: b, side, foot } = inner(rc, true);
        ui.area(side, |ui| {
            for (i, (label, icon)) in TABS.iter().enumerate() {
                if ui.sidebar_row(label, Some(*icon), ed.tab == i).clicked { ed.tab = i; }
            }
        });
        // A reading-width column: rows this short should not stretch across the whole sheet.
        let col = Rect::new(b.x, b.y, b.w.min(640.0), b.h);
        ui.scroll("settings_body", col, |ui| {
            match ed.tab {
                0 => {
                    pick(ui, "Quality", &mut app.quality, Quality::ALL, &["Auto", "Low", "Medium", "High", "Ultra"], "Auto picks for this Mac and eases off when it runs hot");
                    u8s(ui, "View distance", &mut app.view_chunks, 4, 16, 1, Fmt::Int, "Chunks of 16 blocks drawn in full detail. Far land continues beyond.");
                    u8s(ui, "Render scale", &mut app.render_scale_pct, 50, 100, 5, Fmt::Pct, "Lower is faster and softer");
                    u8s(ui, "Field of view", &mut app.fov, 60, 110, 1, Fmt::Deg, "");
                    u8s(ui, "Brightness", &mut app.brightness_pct, 0, 100, 5, Fmt::Pct, "How dark the dark gets. 50 is as painted.");
                    u8s(ui, "Particles", &mut app.particles_pct, 0, 100, 10, Fmt::Pct, "Dust, leaves, sparks");
                    flag(ui, "Shadows", &mut app.shadows, "");
                    flag(ui, "Soft glow", &mut app.bloom, "Light blooms around lanterns and the sun");
                    flag(ui, "Clouds", &mut app.clouds, "");
                    flag(ui, "Full screen", &mut app.fullscreen, "");
                }
                1 => {
                    pick(ui, "Frame rate limit", &mut app.fps_cap, &FPS, &["30", "60", "90", "120", "None"], "A limit keeps the Mac cool and quiet");
                    pick(ui, "In the background", &mut app.background_fps, &BG_FPS, &["5", "10", "15", "30"], "Frames per second while another app is in front");
                    flag(ui, "Battery saver", &mut app.battery_mode, "30 frames per second, a shorter view, no blur");
                    flag(ui, "Ease off when hot", &mut app.thermal_auto, "Quality drops by itself before the Mac gets loud");
                    ui.label("Target: 60 frames per second at 1080p on a base Apple Silicon Mac.", TextStyle::Caption, th.ink3);
                }
                2 => controls(ui, ed, data, app),
                3 => {
                    u8s(ui, "Everything", &mut app.vol_master, 0, 100, 5, Fmt::Pct, "");
                    u8s(ui, "Music", &mut app.vol_music, 0, 100, 5, Fmt::Pct, "");
                    u8s(ui, "World", &mut app.vol_world, 0, 100, 5, Fmt::Pct, "Wind, water, footsteps, creatures");
                    u8s(ui, "Voices", &mut app.vol_voices, 0, 100, 5, Fmt::Pct, "Villagers");
                    u8s(ui, "Interface", &mut app.vol_ui, 0, 100, 5, Fmt::Pct, "");
                }
                4 => {
                    u8s(ui, "Interface size", &mut app.ui_scale_pct, 80, 150, 5, Fmt::Pct, "Scales every menu and the HUD");
                    flag(ui, "Larger text", &mut app.large_text, "Text grows, layout stays");
                    flag(ui, "High contrast", &mut app.high_contrast, "Solid panels, stronger lines, brighter secondary text");
                    flag(ui, "Reduce motion", &mut app.reduce_motion, "Fades instead of movement, and a still camera on this screen");
                    flag(ui, "Limit flashes", &mut app.reduce_flashes, "Nothing flashes faster than three times a second");
                    pick(ui, "Colour vision", &mut app.color_vision, ColorVision::ALL, &["Off", "Protan", "Deutan", "Tritan"], "Shifts status and cause colours. Marks always come with a word and a glyph.");
                    flag(ui, "Captions", &mut app.captions, "Speech and important sounds as text");
                    flag(ui, "Camera bob", &mut app.view_bob, "The view sways as you walk");
                }
                5 => ai(ui, ed, data, app),
                _ => {
                    ui.section("Player");
                    let who = safe(&app.profile.name, 24);
                    ui.setting_row(if who.is_empty() { "Player" } else { &who }, |ui, r| {
                        let (b, _) = r.split_right(140.0);
                        go_player = ui.put(b).button("Edit Player\u{2026}", ButtonKind::Normal).clicked;
                    });
                    ui.section("Worlds");
                    ui.setting_row("Saved worlds", |ui, r| {
                        let (b, _) = r.split_right(140.0);
                        if ui.put(b).button("Show in Finder", ButtonKind::Normal).clicked { ui.emit(UiAction::RevealWorlds); }
                    });
                    ui.label("A world is one folder. Export makes a single .world file you can share.", TextStyle::Caption, th.ink3);
                    ui.section("About");
                    let r = ui.alloc(ui.avail().w, 22.0);
                    ui.text_in(Rect::new(r.x, r.y, 160.0, r.h), "Version", TextStyle::Callout, th.ink2, Align::Left);
                    ui.text_in(r, if data.version.is_empty() { "Development build" } else { &data.version }, TextStyle::Callout, th.ink1, Align::Right);
                }
            }
            ui.space(16.0);
        });
        let (l, rest) = foot.split_left(120.0);
        if ed.tab < 6 {
            if ui.put(l).button("Reset Tab", ButtonKind::Quiet).clicked { reset_tab(app, ed.tab); ui.sound("click"); }
            ui.tooltip("Put everything on this tab back to how it came");
        }
        let (d, _) = rest.split_right(120.0);
        done = ui.put(d).button("Done", ButtonKind::Primary).clicked;
    });
    if go_player { h.open(Screen::Player); }
    SheetResponse { visible: resp.visible, close: resp.close || done }
}

fn controls(ui: &mut Ui, ed: &mut SettingsEd, data: &HomeData, app: &mut AppSettings) {
    let th = ui.th;
    if let Some(f) = num(ui, "Mouse sensitivity", app.mouse_sensitivity_pct as f32, 10.0, 300.0, 5.0, Fmt::Pct, "") { app.mouse_sensitivity_pct = f.round() as u16; }
    flag(ui, "Invert vertical look", &mut app.invert_y, "");
    flag(ui, "Sprint stays on", &mut app.toggle_sprint, "Press once to sprint instead of holding");
    flag(ui, "Crouch stays on", &mut app.toggle_crouch, "Press once to crouch instead of holding");
    ui.section("Keys");
    ui.label("Click a key, then press the new one. Esc leaves it as it was.", TextStyle::Caption, th.ink3);
    let key_of = |a: Action| data.bindings.iter().find(|b| b.0 == a).map(|b| b.1.as_str()).filter(|s| !s.is_empty());
    for &a in Action::ALL {
        let key = key_of(a);
        let listening = data.listening == Some(a);
        // The same key on two actions is said in words, on both rows.
        let clash = key.and_then(|k| Action::ALL.iter().copied().find(|&o| o != a && key_of(o) == Some(k)));
        ed.buf.clear();
        if let Some(o) = clash { ed.buf.push_str("Also "); ed.buf.push_str(o.label()); }
        let note = &ed.buf;
        ui.push_id(("bind", a as u8), |ui| {
            ui.setting_row(a.label(), |ui, r| {
                let (b, rest) = r.split_right(132.0);
                if !note.is_empty() {
                    ui.icon(Rect::new(rest.right() - 180.0, rest.y + (rest.h - 14.0) * 0.5, 14.0, 14.0), Icon::Warn, th.warn);
                    ui.text_in(Rect::new(rest.right() - 160.0, rest.y, 152.0, rest.h), note, TextStyle::Caption, th.warn, Align::Left);
                }
                let label = if listening { "Press a key\u{2026}" } else { key.unwrap_or("Not set") };
                if ui.put(b).button(label, if listening { ButtonKind::Primary } else { ButtonKind::Normal }).clicked { ui.emit(UiAction::Rebind(a)); }
            });
        });
    }
    ui.space(8.0);
    let r = ui.alloc(ui.avail().w, 36.0);
    let (b, _) = r.split_right(132.0);
    ui.disabled(if app.keys.is_empty() { "Every key is already as it came" } else { "" }, |ui| {
        if ui.put(b).button("Reset Keys", ButtonKind::Normal).clicked { app.keys.clear(); }
    });
}

fn ai(ui: &mut Ui, ed: &mut SettingsEd, data: &HomeData, app: &mut AppSettings) {
    let th = ui.th;
    ui.paragraph("The whole game works without AI: fusing, describing, talk and the Director use the built-in imagination. A key lets a model enrich them. It only ever returns checked data, never code.", TextStyle::Callout, th.ink2);
    ui.space(4.0);
    let r = ui.alloc(ui.avail().w, 36.0);
    ui.fill(r, 8.0, th.fill0);
    let dot = match data.ai { AiState::Ready | AiState::Busy => th.good, AiState::Capped => th.warn, AiState::Offline => th.bad, AiState::NoKey => th.ink3 };
    ui.fill(Rect::new(r.x + 14.0, r.y + 15.0, 6.0, 6.0), 3.0, dot);
    ui.text_in(Rect::new(r.x + 32.0, r.y, r.w - 44.0, r.h), data.ai.line(), TextStyle::Callout, th.ink1, Align::Left);
    ui.section("Key");
    if data.key_from_env {
        ui.label("Using the key in the GAME_AI_KEY environment variable.", TextStyle::Callout, th.ink2);
    } else if !data.key_tail.is_empty() {
        ed.buf.clear();
        ed.buf.push_str("\u{2022}\u{2022}\u{2022}\u{2022} \u{2022}\u{2022}\u{2022}\u{2022} ");
        ed.buf.push_str(&safe(&data.key_tail, 4));
        let shown = &ed.buf;
        let mut remove = false;
        ui.setting_row("Saved key", |ui, r| {
            let (b, rest) = r.split_right(120.0);
            ui.text_in(Rect::new(rest.x, rest.y, rest.w - 12.0, rest.h), shown, TextStyle::Num, th.ink1, Align::Right);
            remove = ui.put(b).button("Remove Key", ButtonKind::Normal).clicked;
        });
        if remove { ui.emit(UiAction::ClearAiKey); }
    } else {
        let r = ui.alloc(ui.avail().w, 36.0);
        let (b, field) = r.split_right(104.0);
        let f = ui.put(Rect::new(field.x, field.y, field.w - 8.0, field.h)).text_field("ai_key", &mut ed.key, "Paste your API key", 200, true);
        let ready = ed.key.trim().len() >= 8;
        let mut save = f.submitted && ready;
        ui.disabled(if ready { "" } else { "Paste a key first" }, |ui| { save |= ui.put(b).button("Save Key", ButtonKind::Primary).clicked; });
        if save { ui.emit(UiAction::SetAiKey(ed.key.trim().to_string())); ed.key.clear(); }
    }
    ui.label("Kept in your Mac's Keychain. Never written into a world or an export.", TextStyle::Caption, th.ink3);
    ui.section("Model");
    let model = &mut app.ai_model;
    ui.setting_row("Model name", |ui, r| { ui.put(r).text_field("ai_model", model, "claude-haiku-5-5", 64, false); });
    ui.label("Leave empty for the default. Each world can switch AI off in its own options.", TextStyle::Caption, th.ink3);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resetting_every_tab_restores_all_but_profile_and_last_world() {
        // Every field is flipped through serde so a new AppSettings field without a control fails here.
        let d = AppSettings::default();
        let mut v = serde_json::to_value(&d).unwrap();
        for (k, x) in v.as_object_mut().unwrap() {
            if matches!(k.as_str(), "profile" | "last_world" | "keys") { continue; }
            *x = match x { serde_json::Value::Bool(b) => (!*b).into(), serde_json::Value::Number(n) => (n.as_u64().unwrap() + 1).into(), serde_json::Value::String(_) if k == "ai_model" => "x".into(), o => o.clone() };
        }
        let mut s: AppSettings = serde_json::from_value(v).unwrap();
        s.keys.push((Action::Jump, 7)); s.quality = Quality::Low; s.color_vision = ColorVision::Tritan;
        for t in 0..TABS.len() { reset_tab(&mut s, t); }
        assert_eq!(s, d);
    }
}
