//! Talk, Pause, World Options (mid-game), quick Settings and Death.
use crate::draw::*;
use crate::game::{layout, tmp, GameUi, Overlay};
use crate::icons::Icon;
use crate::text::TextStyle;
use crate::widgets::*;
use std::fmt::Write;
use ws_types::*;

const SPEED: Fmt = Fmt::Named(&[(0.0, "Still"), (25.0, "Slow"), (75.0, "Normal"), (150.0, "Fast"), (300.0, "Feverish")]);
const WILD: Fmt = Fmt::Named(&[(0.0, "Grounded"), (50.0, "Odd"), (100.0, "Strange"), (200.0, "Unhinged")]);
const DIRECTORS: [&str; 8] = ["Balanced, a bit of everything", "Gentle growth, few shocks", "Harmless reversals", "Loss and consequence", "Protects what you build", "Nature takes the lead", "Anything, any time", "No one is watching"];

/// One request the AI was asked, as the AI tab shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AiRow { pub kind: String, pub source: String, pub ok: bool, pub cached: bool, pub millis: u32, pub line: String, /** seconds ago */ pub ago: u32 }
/// Everything the in-game AI tab shows. ws-app fills it about once a second.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AiPage {
    /** what is answering, "" = nothing (built-in only) */ pub provider: Option<AiProvider>, pub model: String, /** one plain line from the provider: "Connected to …", or what is wrong */ pub note: String,
    pub answered: u32, pub from_cache: u32, pub failed: u32, pub sent_today: u32, pub cap: u32, pub rows: Vec<AiRow>,
    /** None = never tried; Some((running, ok, millis, line)) */ pub test: Option<(bool, bool, u32, String)>,
    /** this world lets the AI add things */ pub world_on: bool,
}

/// How many options differ between two settings (each becomes one History entry when applied).
pub fn changes(a: &WorldSettings, b: &WorldSettings) -> usize {
    let (x, y) = (&a.rules, &b.rules);
    [a.mode != b.mode, a.difficulty != b.difficulty, a.gravity_pct != b.gravity_pct, a.day_minutes != b.day_minutes, a.seasons != b.seasons, a.season_days != b.season_days, a.weather != b.weather, a.creature_pct != b.creature_pct,
     a.emotion_pct != b.emotion_pct, a.magic_pct != b.magic_pct, a.change_speed_pct != b.change_speed_pct, a.change_wildness_pct != b.change_wildness_pct, a.director != b.director, a.ai_enabled != b.ai_enabled,
     x.fire_spreads != y.fire_spreads, x.water_flows != y.water_flows, x.keep_inventory != y.keep_inventory, x.hunger != y.hunger, x.fall_damage != y.fall_damage, x.creatures_grief != y.creatures_grief, x.villagers_can_die != y.villagers_can_die, x.disasters != y.disasters,
     x.laws_enabled != y.laws_enabled, x.creations_spread != y.creations_spread, x.magicians != y.magicians, x.plants_grow != y.plants_grow, x.time_passes != y.time_passes, x.show_coordinates != y.show_coordinates].iter().filter(|c| **c).count()
}
fn pick<T: Copy + PartialEq>(ui: &mut Ui, label: &str, v: &mut T, all: &[T], names: &[&str], seg: bool) { let mut i = all.iter().position(|x| x == v).unwrap_or(0); if seg { ui.segmented(label, &mut i, names); } else { ui.dropdown(label, &mut i, names); } *v = all[i.min(all.len() - 1)]; }
fn pct(ui: &mut Ui, label: &str, v: &mut u16, lo: f32, hi: f32, step: f32, fmt: Fmt) { let mut f = *v as f32; ui.slider(label, &mut f, lo..=hi, step, fmt); *v = f.round() as u16; }
fn pct8(ui: &mut Ui, label: &str, v: &mut u8, lo: f32, hi: f32, step: f32, fmt: Fmt) { let mut f = *v as f32; ui.slider(label, &mut f, lo..=hi, step, fmt); *v = f.round() as u8; }

impl GameUi {
    // ---------- Talk ----------
    pub(crate) fn talk(&mut self, ui: &mut Ui, hud: &HudView) {
        if ui.valley() { return self.v_talk(ui, hud); }
        let Some(t) = hud.talk.as_ref() else { return }; let open = self.overlay == Overlay::Talk; let r = layout::talk(ui.canvas());
        let resp = ui.overlay("talk", r, Material::Regular, open, 0.0, |ui, r| {
            let th = ui.th; let inner = r.inset_xy(20.0, 16.0);
            // Who, and how they feel about you.
            let w = ui.text_max(inner.x, inner.y, &t.name, TextStyle::Headline, th.ink1, 220.0);
            let sub = if t.mood.is_empty() { tmp!("{}", t.job) } else { tmp!("{} \u{00B7} {}", t.job, t.mood.to_lowercase()) }; ui.text_max(inner.x + w + 10.0, inner.y + 3.0, &sub, TextStyle::Callout, th.ink2, 200.0);
            let mr = Rect::new(inner.right() - 132.0, inner.y + 9.0, 132.0, 4.0); ui.fill(mr, 2.0, th.fill_press); let half = mr.w * 0.5; let a = (t.affinity as f32 / 100.0).clamp(-1.0, 1.0);
            if a >= 0.0 { ui.fill(Rect::new(mr.x + half, mr.y, (half * a).max(2.0), 4.0), 2.0, th.good); } else { ui.fill(Rect::new(mr.x + half + half * a, mr.y, -half * a, 4.0), 2.0, th.bad); }
            ui.fill(Rect::new(mr.x + half - 0.75, mr.y - 3.0, 1.5, 10.0), 0.75, th.ink2);
            let word = if t.affinity > 60 { "Close to you" } else if t.affinity > 20 { "Warm to you" } else if t.affinity >= -20 { "Neutral" } else if t.affinity >= -60 { "Wary of you" } else { "Hostile" };
            ui.text_in(Rect::new(mr.x - 210.0, inner.y + 2.0, 198.0, 18.0), &tmp!("{word} \u{00B7} trusts you {}%", t.trust.min(100)), TextStyle::Caption, th.ink2, Align::Right);
            // What they took from your words.
            let mut top = inner.y + 30.0;
            if let Some((claim, p)) = t.beliefs.last() {
                let s = tmp!("{} heard: {} \u{00B7} believes {}%", t.name.chars().take(20).collect::<String>(), claim.chars().take(48).collect::<String>(), (*p).min(100)); let cw = (ui.measure(&s, TextStyle::Caption) + 38.0).min(inner.w);
                let cr = Rect::new(inner.x, top, cw, 22.0); let (icon, col) = th.cause(CauseKind::Belief); ui.fill(cr, 11.0, fade(col, 0.14)); ui.icon(Rect::new(cr.x + 8.0, cr.y + 4.0, 14.0, 14.0), icon, col); ui.text_in(Rect::new(cr.x + 28.0, cr.y, cr.w - 36.0, cr.h), &s, TextStyle::Caption, th.ink1, Align::Left);
                top += 28.0;
            }
            // The last lines, newest at the bottom.
            let chips_y = inner.bottom() - 36.0 - 8.0 - 28.0; let body = Rect::new(inner.x, top, inner.w, chips_y - 8.0 - top);
            ui.clip(body, |ui| {
                let mut y = body.bottom(); let lh = ui.line_h(TextStyle::Body);
                if t.thinking { y -= lh; for i in 0..3 { let ph = if ui.a11y().reduce_motion { 0.6 } else { ((ui.time() * 1.4 - i as f32 * 0.22).rem_euclid(1.0) * std::f32::consts::PI).sin().max(0.0) * 0.7 + 0.3 }; ui.fill(Rect::new(body.x + 60.0 + i as f32 * 9.0, y + 8.0, 5.0, 5.0), 2.5, fade(th.ink2, ph)); } }
                for (mine, text) in t.lines.iter().rev().take(6) {
                    let h = ui.measure_wrap(text, TextStyle::Body, body.w - 60.0).min(lh * 3.0); y -= h + 4.0; if y + h < body.y { break; }
                    ui.text_max(body.x, y + 3.0, if *mine { "You" } else { &t.name }, TextStyle::Caption, th.ink3, 52.0);
                    ui.text_wrap(Rect::new(body.x + 60.0, y, body.w - 60.0, 0.0), text, TextStyle::Body, if *mine { th.ink2 } else { th.ink1 }, 3);
                }
                if t.lines.is_empty() && !t.thinking { ui.text(body.x, body.bottom() - lh, "Say something. What you tell people can become what they believe.", TextStyle::Body, th.ink3); }
            });
            // Quick replies.
            let field_id = ui.id("say"); let typing = ui.is_focused(field_id); let mut send: Option<String> = None;
            // Natural widths; when they do not fit, the longest give way first.
            let n = t.chips.len().min(4); let mut ws = [0.0f32; 4]; for (i, c) in t.chips.iter().take(4).enumerate() { ws[i] = ui.measure(c, TextStyle::Callout).ceil() + 44.0; }
            let avail = inner.w - n.saturating_sub(1) as f32 * 8.0;
            if ws[..n].iter().sum::<f32>() > avail { let (mut lo, mut hi) = (40.0f32, avail); for _ in 0..16 { let cap = (lo + hi) * 0.5; if ws[..n].iter().map(|w| w.min(cap)).sum::<f32>() > avail { hi = cap } else { lo = cap } } for w in &mut ws[..n] { *w = w.min(lo); } }
            let mut cx = inner.x;
            for (i, c) in t.chips.iter().take(4).enumerate() {
                let cw = ws[i]; let cr = Rect::new(cx, chips_y, cw, 28.0); cx += cw + 8.0; let id = ui.id(&tmp!("chip{i}")); let resp = ui.interact_r(id, cr, 14.0);
                ui.fill(cr, 14.0, if resp.hovered { th.fill_hover } else { th.fill0 }); ui.key_cap_at(Rect::new(cr.x + 5.0, cr.y + 4.0, 20.0, 20.0), &tmp!("{}", i + 1)); ui.text_in(Rect::new(cr.x + 32.0, cr.y, cr.w - 42.0, cr.h), c, TextStyle::Callout, th.ink1, Align::Left);
                if resp.hovered { ui.cursor = Cursor::Pointer; }
                if resp.clicked || (!typing && ui.key(UiKey::Digit((i + 1) as u8))) { send = Some(c.clone()); }
            }
            // Your own words.
            let iy = inner.bottom() - 36.0;
            ui.put(Rect::new(inner.x, iy, 236.0, 36.0)).segmented("", &mut self.talk_mode, &["Say", "Ask", "Tell", "Give"]);
            if self.talk_mode == 3 {
                let held = hud.slots.get(hud.selected as usize).filter(|s| !s.is_empty());
                let label = match held { Some(s) => tmp!("Give {}", self.reg.name(s.thing)), None => tmp!("Nothing in hand") };
                ui.enabled_if(held.is_some(), "Hold what you want to give", |ui| { if ui.put(Rect::new(inner.x + 248.0, iy, 180.0, 36.0)).button(&label, ButtonKind::Normal).clicked { ui.emit(UiAction::Command(Command::Give { to: t.who, slot: hud.selected, count: 1 })); } });
                let mut x = inner.x + 440.0;
                for (i, (thing, price)) in t.wares.iter().take(3).enumerate() { let sr = Rect::new(x, iy - 2.0, 40.0, 40.0); let v = SlotView { thing: *thing, count: (*price).max(1), ..Default::default() }; if ui.put(sr).slot(&tmp!("ware{i}"), &v).clicked && held.is_some() { ui.emit(UiAction::Command(Command::Trade { with: t.who, offer: hud.selected, count: *price, want: *thing })); } ui.tooltip(&tmp!("Trade {} of what you hold for {}", price, self.reg.name(*thing))); x += 46.0; }
            } else {
                let hint = ["Say something", "Ask a question", "Tell them something as true"][self.talk_mode.min(2)];
                let f = ui.put(Rect::new(inner.x + 248.0, iy, inner.w - 248.0 - 44.0, 36.0)).text_field("say", &mut self.say, hint, 200, false);
                let go = ui.put(Rect::new(inner.right() - 36.0, iy, 36.0, 36.0)).button_icon("", Icon::ArrowUp, ButtonKind::Primary).clicked;
                if (f.submitted || go) && !self.say.trim().is_empty() { let mut w = self.say.trim().to_owned(); if self.talk_mode == 1 && !w.ends_with('?') { w.push('?'); } send = Some(w); self.say.clear(); }
                if !typing && ui.key(UiKey::Enter) { ui.focus(field_id); }
            }
            if let Some(words) = send { ui.emit(UiAction::Command(Command::Say { to: t.who, words })); ui.sound("voice_mid"); }
        });
        if resp.close { self.close(); }
    }

    // ---------- Pause ----------
    pub(crate) fn pause(&mut self, ui: &mut Ui, snap: &Snapshot, hud: &HudView, app: &AppSettings) {
        if ui.valley() { return self.v_pause(ui, snap, hud, app); }
        let open = self.overlay == Overlay::Pause; let p = ui.presence("pause", open); if p <= 0.002 && !open { return; }
        let mut next = None;
        ui.layer(Layer::Sheet, |ui| ui.with_alpha(p, |ui| {
            let c = ui.canvas(); let th = ui.th; ui.fill(c, 0.0, rgba(0x000000, 0.35)); ui.scrim_left(520.0);
            let name = if app.last_world.is_empty() { "Paused" } else { app.last_world.as_str() };
            ui.text_max(64.0, 84.0, name, TextStyle::Title1, th.ink1, 420.0);
            let active = hud.laws.iter().filter(|l| l.status == LawStatus::Active || l.status == LawStatus::Locked).count();
            ui.text(64.0, 122.0, &tmp!("Paused \u{00B7} Day {} \u{00B7} {} law{}", snap.sky.day + 1, active, if active == 1 { "" } else { "s" }), TextStyle::Callout, th.ink2);
            let slide = (1.0 - p) * -12.0;
            ui.push_id("pause", |ui| ui.area_gap(layout::pause(c).offset(slide, 0.0), 4.0, |ui| {
                ui.focus_default(ui.id("Resume"));
                if ui.menu_row("Resume").clicked { next = Some(Overlay::None); }
                if ui.menu_row("How to Play").clicked { self.guide.open_help(crate::guide::GuidePage::Ideas); }
                if ui.menu_row("World History").clicked { next = Some(Overlay::History); }
                if ui.menu_row("Map").clicked { next = Some(Overlay::Map); }
                if ui.menu_row("World Options").clicked { next = Some(Overlay::Options); }
                if ui.menu_row("Settings").clicked { next = Some(Overlay::Settings); }
                if ui.menu_row("Fork this world").clicked { ui.emit(UiAction::ForkWorld(app.last_world.clone())); ui.toast("A copy of this world was made", ToastKind::Good); }
                if ui.menu_row("Export world").clicked { ui.emit(UiAction::ExportWorld(app.last_world.clone())); }
                if ui.menu_row("Save and quit to Home").clicked { ui.emit(UiAction::SaveAndQuit); next = Some(Overlay::None); }
            }));
            if open && ui.key(UiKey::Escape) { next = Some(Overlay::None); }
        }));
        match next { Some(Overlay::None) => { self.close(); ui.emit(UiAction::Resume); } Some(o) => self.open(o), None => {} }
    }

    // ---------- World Options ----------
    pub(crate) fn options(&mut self, ui: &mut Ui, hud: &HudView) {
        let open = self.overlay == Overlay::Options;
        if open && self.opts.is_none() { self.opts = Some(Box::new((*hud.settings).clone())); }
        let Some(mut o) = self.opts.take() else { return }; let mut apply = false; let mut tab = self.opts_tab;
        let n = changes(&o, &hud.settings);
        let resp = ui.sheet("world-options", "World Options", open, true, |ui, s| {
            let th = ui.th;
            ui.area_gap(s.sidebar.inset(12.0), 2.0, |ui| { for (i, (name, icon)) in [("Play", Icon::Person), ("Nature", Icon::Leaf), ("People", Icon::People), ("Change", Icon::Hourglass), ("Rules", Icon::Sliders), ("This world", Icon::Globe)].iter().enumerate() { if ui.sidebar_row(name, Some(*icon), tab == i).clicked { tab = i; } } });
            ui.scroll("options", s.body.inset_xy(32.0, 0.0), |ui| {
                ui.space(12.0); let r = &mut o.rules;
                match tab {
                    0 => { ui.section("HOW YOU PLAY"); pick(ui, "Mode", &mut o.mode, GameMode::ALL, &["Survival", "Creative", "Peaceful"], true); pick(ui, "Difficulty", &mut o.difficulty, Difficulty::ALL, &["Gentle", "Fair", "Hard", "Brutal"], true);
                        ui.toggle("Keep your pack when you die", &mut r.keep_inventory); ui.toggle("Hunger", &mut r.hunger); ui.toggle("Falling hurts", &mut r.fall_damage); ui.toggle("Show coordinates", &mut r.show_coordinates); }
                    1 => { ui.section("SKY AND GROUND"); let mut g = o.gravity_pct as f32 / 100.0; ui.slider("Gravity", &mut g, 0.25..=3.0, 0.05, Fmt::Times); o.gravity_pct = (g * 100.0).round() as u16;
                        pct(ui, "Day length", &mut o.day_minutes, 2.0, 120.0, 1.0, Fmt::Mins); ui.toggle("Time passes", &mut r.time_passes); ui.toggle("Seasons", &mut o.seasons); ui.enabled_if(o.seasons, "Seasons are off", |ui| pct(ui, "Season length", &mut o.season_days, 1.0, 60.0, 1.0, Fmt::Days));
                        pick(ui, "Weather", &mut o.weather, WeatherMode::ALL, &["Calm", "Natural", "Stormy", "Clear"], true);
                        ui.section("LIVING THINGS"); pct(ui, "Creatures", &mut o.creature_pct, 0.0, 300.0, 10.0, Fmt::Pct); ui.toggle("Plants grow", &mut r.plants_grow); ui.toggle("Fire spreads", &mut r.fire_spreads); ui.toggle("Water flows", &mut r.water_flows); ui.toggle("Creatures change blocks", &mut r.creatures_grief); }
                    2 => { ui.section("THE VILLAGE"); pct(ui, "Feelings run", &mut o.emotion_pct, 0.0, 300.0, 10.0, Fmt::Pct); ui.toggle("Villagers can die", &mut r.villagers_can_die);
                        ui.section("MAGIC"); pct(ui, "Magic", &mut o.magic_pct, 0.0, 300.0, 10.0, Fmt::Pct); ui.toggle("Magicians", &mut r.magicians);
                        ui.section("IMAGINATION"); ui.toggle("AI enriches what is made", &mut o.ai_enabled); ui.paragraph("Without a key the built-in imagination does all the work. Nothing waits on the network.", TextStyle::Caption, th.ink3); }
                    3 => { ui.section("HOW THE WORLD CHANGES"); pct(ui, "Change speed", &mut o.change_speed_pct, 0.0, 500.0, 5.0, SPEED); pct(ui, "Wildness", &mut o.change_wildness_pct, 0.0, 300.0, 5.0, WILD);
                        let names: Vec<&str> = DirectorKind::ALL.iter().map(|d| d.label()).collect(); pick(ui, "Storyteller", &mut o.director, DirectorKind::ALL, &names, false);
                        ui.paragraph(DIRECTORS[DirectorKind::ALL.iter().position(|d| *d == o.director).unwrap_or(0)], TextStyle::Caption, th.ink3);
                        ui.toggle("Laws can form", &mut r.laws_enabled); ui.toggle("Disasters", &mut r.disasters); ui.toggle("Creations can spread", &mut r.creations_spread); }
                    4 => { ui.section("EVERY RULE"); for (l, v) in [("Fire spreads", &mut r.fire_spreads), ("Water flows", &mut r.water_flows), ("Keep your pack when you die", &mut r.keep_inventory), ("Hunger", &mut r.hunger), ("Falling hurts", &mut r.fall_damage), ("Creatures change blocks", &mut r.creatures_grief), ("Villagers can die", &mut r.villagers_can_die), ("Disasters", &mut r.disasters), ("Laws can form", &mut r.laws_enabled), ("Creations can spread", &mut r.creations_spread), ("Magicians", &mut r.magicians), ("Plants grow", &mut r.plants_grow), ("Time passes", &mut r.time_passes), ("Show coordinates", &mut r.show_coordinates)] { ui.toggle(l, v); } }
                    _ => { ui.section("SET WHEN THE WORLD WAS MADE"); ui.disabled("Set when the world was made", |ui| {
                        ui.setting_row("Seed", |ui, c| ui.text_in(c, &tmp!("{:016X}", hud.settings.seed), TextStyle::Num, ui.th.ink1, Align::Right));
                        for (l, v) in [("Size", hud.settings.size.label()), ("Terrain", hud.settings.terrain.label()), ("Biomes", hud.settings.biomes.label()), ("Start", if hud.settings.classic_valley { "The Classic valley" } else { "A new land" })] { ui.setting_row(l, |ui, c| ui.text_in(c, v, TextStyle::Body, ui.th.ink1, Align::Right)); }
                        ui.setting_row("Sea level", |ui, c| ui.text_in(c, &tmp!("{}", hud.settings.sea_level), TextStyle::Num, ui.th.ink1, Align::Right)); ui.setting_row("Villagers at the start", |ui, c| ui.text_in(c, &tmp!("{}", hud.settings.villager_count), TextStyle::Num, ui.th.ink1, Align::Right)); });
                        if !hud.settings.strange_truth.is_empty() { ui.section("ITS STRANGE TRUTH"); ui.paragraph(&hud.settings.strange_truth, TextStyle::Body, th.ink1); } }
                }
                ui.space(16.0);
            });
            let f = s.footer.inset_xy(24.0, 14.0);
            let note = if n == 0 { tmp!("Changes apply together and are written in the History book.") } else { tmp!("{n} change{} \u{00B7} each becomes a History entry you can revert", if n == 1 { "" } else { "s" }) };
            ui.text_in(Rect::new(f.x, f.y, f.w - 260.0, f.h), &note, TextStyle::Callout, if n == 0 { th.ink3 } else { th.ink1 }, Align::Left);
            ui.put(Rect::new(f.right() - 260.0, f.y, 260.0, f.h)).row_rev(36.0, 8.0, |ui| ui.enabled_if(n > 0, "Nothing has changed", |ui| { if ui.width(120.0).button("Apply", ButtonKind::Primary).clicked { apply = true; }
            if ui.button("Undo edits", ButtonKind::Quiet).clicked { *o = (*hud.settings).clone(); } }));
        });
        self.opts_tab = tab;
        if apply { o.sanitize(); ui.emit(UiAction::Command(Command::SetOptions(o.clone()))); ui.sound("law"); self.overlay = Overlay::Pause; }
        if resp.close && open { self.overlay = Overlay::Pause; }
        if resp.visible { self.opts = Some(o); }
    }

    // ---------- AI: what is answering, what it did, and the switch ----------
    fn ai_tab(ui: &mut Ui, ai: &AiPage, s: &mut AppSettings) {
        let th = ui.th;
        ui.section("ANSWERING NOW");
        let (word, color) = match ai.provider { Some(p) if p != AiProvider::Off => (tmp!("{}{}{}", p.label(), if ai.model.is_empty() { "" } else { " \u{00B7} " }, ai.model), th.good), _ => (tmp!("Built-in only: nothing is connected"), th.ink2) };
        let r = ui.alloc(0.0, 26.0); ui.fill(Rect::new(r.x, r.y + 10.0, 7.0, 7.0), 3.5, color); ui.text_in(Rect::new(r.x + 16.0, r.y, r.w - 16.0, r.h), &word, TextStyle::BodyEm, th.ink1, Align::Left);
        if !ai.note.is_empty() { ui.paragraph(&ai.note, TextStyle::Callout, th.ink2); }
        if !ai.world_on { ui.paragraph("This world has AI switched off in its own options, so nothing new is asked here.", TextStyle::Callout, th.warn); }
        ui.section("USE");
        pick(ui, "Provider", &mut s.ai_provider, &[AiProvider::Server, AiProvider::Local, AiProvider::Auto, AiProvider::Off], &["Your server", "This Mac", "Automatic", "Off"], true);
        match s.ai_provider {
            AiProvider::Server => {
                let target = &mut s.ai_target; ui.setting_row("Address", |ui, r| { ui.put(r).text_field("ai_server_url_g", target, "http://localhost:1234/v1", 160, false); });
                let model = &mut s.ai_model; ui.setting_row("Model", |ui, r| { ui.put(r).text_field("ai_model_g", model, "The model name the server expects", 64, false); });
                ui.label("The key is set on the Home screen (Settings, AI) and kept in the Keychain.", TextStyle::Caption, th.ink3);
            }
            AiProvider::Local => { let model = &mut s.ai_model; ui.setting_row("Model", |ui, r| { ui.put(r).text_field("ai_model_l", model, "Largest installed Qwen that fits", 64, false); }); ui.label("Runs with Ollama on this Mac: free and private, slower and simpler.", TextStyle::Caption, th.ink3); }
            _ => {}
        }
        if s.ai_provider != AiProvider::Off {
            let r = ui.alloc(0.0, 40.0); let (b, rest) = r.split_left(112.0); let running = matches!(ai.test, Some((true, ..)));
            ui.enabled_if(!running, "Still asking", |ui| { if ui.put(b.inset_xy(0.0, 2.0)).button("Try it", ButtonKind::Normal).clicked { ui.emit(UiAction::TestAi); } });
            let tr = Rect::new(rest.x + 14.0, rest.y, rest.w - 14.0, rest.h);
            match &ai.test {
                None => ui.text_in(tr, "Asks for one line and times it.", TextStyle::Callout, th.ink2, Align::Left),
                Some((true, ..)) => ui.text_in(tr, "Asking\u{2026}", TextStyle::Callout, th.info, Align::Left),
                Some((false, ok, ms, line)) => { let t = if *ok { tmp!("Answered in {}.{} s", ms / 1000, ms % 1000 / 100) } else { tmp!("No answer") }; ui.text_in(tr, &t, TextStyle::BodyEm, if *ok { th.good } else { th.bad }, Align::Left); if !line.is_empty() { ui.paragraph(&ws_types::text::clean(line, 200), TextStyle::Callout, th.ink2); } }
            }
        }
        ui.section("SO FAR");
        let cap = if ai.cap == 0 { tmp!("") } else { tmp!(" \u{00B7} {} of {} sent today", ai.sent_today, ai.cap) };
        ui.paragraph(&tmp!("{} answered \u{00B7} {} remembered \u{00B7} {} fell back to built-in{}", ai.answered, ai.from_cache, ai.failed, cap), TextStyle::Callout, th.ink2);
        ui.section("WHAT IT DID");
        if ai.rows.is_empty() { ui.paragraph("Nothing asked yet. Talk to someone, describe a new thing, or let a day pass; each request shows up here with what came back.", TextStyle::Callout, th.ink3); }
        for row in ai.rows.iter().take(16) {
            let ago = if row.ago < 60 { tmp!("{} s ago", row.ago) } else if row.ago < 3600 { tmp!("{} min ago", row.ago / 60) } else { tmp!("{} h ago", row.ago / 3600) };
            let how = if row.cached { tmp!("remembered") } else if row.millis >= 1000 { tmp!("{}.{} s", row.millis / 1000, row.millis % 1000 / 100) } else { tmp!("{} ms", row.millis) };
            let head = tmp!("{} \u{00B7} {} \u{00B7} {} \u{00B7} {}", row.kind, ws_types::text::clean(&row.source, 40), how, ago);
            let r = ui.alloc(0.0, 20.0); ui.fill(Rect::new(r.x, r.y + 7.0, 6.0, 6.0), 3.0, if row.ok { th.good } else { th.warn }); ui.text_in(Rect::new(r.x + 14.0, r.y, r.w - 14.0, r.h), &head, TextStyle::Caption, th.ink2, Align::Left);
            ui.paragraph(&row.line, TextStyle::Callout, if row.ok { th.ink1 } else { th.ink2 }); ui.space(4.0);
        }
    }

    // ---------- Settings (the ones worth reaching mid-game) ----------
    pub(crate) fn settings(&mut self, ui: &mut Ui, app: &AppSettings) {
        let open = self.overlay == Overlay::Settings; if !open && self.app_edit.is_none() { return; }
        let mut s = self.app_edit.take().unwrap_or_else(|| Box::new(app.clone())); let before = (*s).clone(); let mut tab = self.set_tab;
        let resp = ui.sheet("quick-settings", "Settings", open, true, |ui, sh| {
            ui.area_gap(sh.sidebar.inset(12.0), 2.0, |ui| { for (i, (name, icon)) in [("Display", Icon::Sun), ("Controls", Icon::Hand), ("Sound", Icon::Sound), ("Comfort", Icon::Eye), ("AI", Icon::Spark)].iter().enumerate() { if ui.sidebar_row(name, Some(*icon), tab == i).clicked { tab = i; } } });
            ui.scroll("settings", sh.body.inset_xy(32.0, 0.0), |ui| {
                ui.space(12.0);
                match tab {
                    0 => { ui.section("PICTURE"); pick(ui, "Quality", &mut s.quality, Quality::ALL, &["Auto", "Low", "Medium", "High", "Ultra"], true); pct8(ui, "View distance", &mut s.view_chunks, 4.0, 16.0, 1.0, Fmt::Int); pct8(ui, "Field of view", &mut s.fov, 60.0, 110.0, 1.0, Fmt::Deg); pct8(ui, "Brightness", &mut s.brightness_pct, 0.0, 100.0, 5.0, Fmt::Pct); pct8(ui, "Render scale", &mut s.render_scale_pct, 50.0, 100.0, 5.0, Fmt::Pct);
                        ui.toggle("Shadows", &mut s.shadows); ui.toggle("Clouds", &mut s.clouds); ui.toggle("Full screen", &mut s.fullscreen); ui.toggle("Save power on battery", &mut s.battery_mode);
                        ui.section("INTERFACE"); pct8(ui, "Interface size", &mut s.ui_scale_pct, 80.0, 150.0, 5.0, Fmt::Pct); }
                    1 => { ui.section("LOOKING AND MOVING"); pct(ui, "Mouse sensitivity", &mut s.mouse_sensitivity_pct, 10.0, 300.0, 5.0, Fmt::Pct); ui.toggle("Invert vertical look", &mut s.invert_y); ui.toggle("Sprint stays on", &mut s.toggle_sprint); ui.toggle("Crouch stays on", &mut s.toggle_crouch); ui.toggle("Camera bob", &mut s.view_bob); }
                    2 => { ui.section("VOLUME"); for (l, v) in [("Everything", &mut s.vol_master), ("Music", &mut s.vol_music), ("World", &mut s.vol_world), ("Voices", &mut s.vol_voices), ("Interface", &mut s.vol_ui)] { pct8(ui, l, v, 0.0, 100.0, 5.0, Fmt::Pct); } ui.toggle("Captions", &mut s.captions); }
                    4 => Self::ai_tab(ui, &self.ai, &mut s),
                    _ => { ui.section("SEEING"); ui.toggle("Plain interface", &mut s.plain_ui); ui.toggle("Larger text", &mut s.large_text); ui.toggle("High contrast", &mut s.high_contrast); ui.toggle("Frame counter", &mut s.show_fps); pick(ui, "Colour vision", &mut s.color_vision, ColorVision::ALL, &["Off", "Protan", "Deutan", "Tritan"], true);
                        ui.section("MOTION"); ui.toggle("Reduce motion", &mut s.reduce_motion); ui.toggle("Limit flashes", &mut s.reduce_flashes); pct8(ui, "Particles", &mut s.particles_pct, 0.0, 100.0, 10.0, Fmt::Pct); }
                }
                ui.space(16.0);
            });
            let th = ui.th; ui.text_in(sh.footer.inset_xy(24.0, 14.0), "Changes apply at once. Everything else lives in Settings on the Home screen.", TextStyle::Callout, th.ink3, Align::Left);
        });
        self.set_tab = tab;
        if *s != before { ui.emit(UiAction::Settings(s.clone())); }
        if resp.close && open { self.overlay = Overlay::Pause; }
        if resp.visible { self.app_edit = Some(s); }
    }

    // ---------- Death ----------
    pub(crate) fn death(&mut self, ui: &mut Ui, snap: &Snapshot, hud: &HudView) {
        if ui.valley() { return self.v_death(ui, snap, hud); }
        let open = self.overlay == Overlay::Death; let c = ui.canvas(); let r = c.centered(440.0, 252.0); let mut act = 0;
        let resp = ui.overlay("death", r, Material::Thick, open, 0.5, |ui, r| {
            let th = ui.th; let inner = r.inset(28.0); let _ = snap;
            ui.text_in(Rect::new(inner.x, inner.y, inner.w, 34.0), "You died", TextStyle::Title1, th.ink1, Align::Center);
            // The cause, in the world's own words when the book has it.
            let cause = hud.history.iter().rev().take(12).find(|e| e.kind == EntryKind::Death && (e.cause.actor_id == EntityId::PLAYER || e.title.to_lowercase().contains("you"))).map(|e| if e.cause.line.is_empty() { e.title.as_str() } else { e.cause.line.as_str() }).unwrap_or(if self.death_line.is_empty() { "The valley goes on without you, for a moment." } else { &self.death_line });
            let h = ui.measure_wrap(cause, TextStyle::Body, inner.w); let lines = (h / ui.line_h(TextStyle::Body)).round();
            if lines <= 1.0 { ui.text_in(Rect::new(inner.x, inner.y + 44.0, inner.w, 20.0), cause, TextStyle::Body, th.ink2, Align::Center); } else { ui.text_wrap(Rect::new(inner.x, inner.y + 44.0, inner.w, 0.0), cause, TextStyle::Body, th.ink2, 2); }
            let note = if hud.settings.rules.keep_inventory { ["You keep everything you carried.", ""] } else { ["Your pack waits in a cairn where you fell.", "Hotbar and armour stay with you."] };
            ui.text_in(Rect::new(inner.x, inner.y + 92.0, inner.w, 16.0), note[0], TextStyle::Caption, th.ink3, Align::Center); ui.text_in(Rect::new(inner.x, inner.y + 108.0, inner.w, 16.0), note[1], TextStyle::Caption, th.ink3, Align::Center);
            ui.push_id("death", |ui| { ui.focus_default(ui.id("Respawn"));
                if ui.put(Rect::new(inner.x, inner.bottom() - 36.0, inner.w * 0.5 - 4.0, 36.0)).button("Open History", ButtonKind::Normal).clicked { act = 2; }
                if ui.put(Rect::new(inner.x + inner.w * 0.5 + 4.0, inner.bottom() - 36.0, inner.w * 0.5 - 4.0, 36.0)).button("Respawn", ButtonKind::Primary).clicked { act = 1; } });
        });
        let _ = resp;
        if open && act == 0 && ui.key(UiKey::Enter) { act = 1; }
        if act == 1 { ui.emit(UiAction::Command(Command::Respawn)); self.close(); } else if act == 2 { self.overlay = Overlay::History; }
    }
}
