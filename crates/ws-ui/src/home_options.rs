//! The world option editor. One function, used by New World and by the in-game World Options sheet.
use super::model::*;
use crate::*;
use ws_types::*;

/// Retained state of one editor instance.
#[derive(Default)]
pub struct OptionEditor {
    /// false = the simple view (six rows), true = tabs with everything.
    pub advanced: bool,
    pub tab: usize,
    /// Mixed into rolled seeds so two launches do not roll the same ones. Set once from the clock by the owner.
    pub entropy: u64,
    seed_text: String,
    seed_shown: Option<u64>,
    rolls: u64,
}

pub struct EditorCtx<'a> {
    /// Biome names in registry order (for "One biome").
    pub biomes: &'a [String],
    /// In a running world the options fixed at creation are shown dimmed.
    pub in_game: bool,
    /// Shown under the AI row: what is imagining right now (`HomeData::ai_line`).
    pub ai_line: &'a str,
}

pub const WHY_FIXED: &str = "Set when the world was made";
pub const WHY_CREATIVE: &str = "Creative: every power, thing and spell is yours from the first moment.";
pub const WHY_CLASSIC: &str = "The Classic valley is the same for everyone. Turn it off to change this.";

/// Draws the editor into the current area (put it inside a `scroll`). Returns true when `s` changed.
/// `s` is kept legal: the authored valley's geography is enforced and every number stays in range.
pub fn world_options(ui: &mut Ui, ed: &mut OptionEditor, s: &mut WorldSettings, cx: &EditorCtx) -> bool {
    let mut changed = false;
    let a = ui.avail();
    let r = ui.alloc(a.w, 28.0);
    let mut view = ed.advanced as usize;
    if ui.put(Rect::new(r.x, r.y, 200.0, 28.0)).segmented("", &mut view, &["Simple", "Advanced"]).changed { ed.advanced = view == 1; }
    if ed.advanced {
        let r = ui.alloc(a.w, 28.0);
        ui.put(Rect::new(r.x, r.y, a.w.min(440.0), 28.0)).segmented("", &mut ed.tab, &OptTab::LABELS);
        ed.tab = ed.tab.min(OptTab::ALL.len() - 1);
    }
    ui.space(4.0);
    let (adv, tab) = (ed.advanced, ed.tab);
    changed |= option_rows(ui, ed, s, cx, adv, tab);
    changed
}

/// Just the rows of one page: the six basic ones (`advanced` false) or one tab. For callers that draw their own page switch.
pub fn option_rows(ui: &mut Ui, ed: &mut OptionEditor, s: &mut WorldSettings, cx: &EditorCtx, advanced: bool, tab: usize) -> bool {
    let mut changed = false;
    let tab = OptTab::ALL[tab.min(OptTab::ALL.len() - 1)];
    for d in OPTIONS {
        if if advanced { d.tab != tab } else { !d.basic } { continue; }
        changed |= row(ui, ed, s, d, cx);
    }
    if advanced && tab == OptTab::Rules {
        for i in 0..RULE_COUNT {
            let mut b = get(s, Opt::Rule(i)) != 0;
            let (label, help) = RULES[i as usize];
            let r = ui.toggle(label, &mut b);
            ui.tooltip(help);
            if r.changed { set(s, Opt::Rule(i), b as i64); changed = true; }
        }
    }
    if changed { enforce_classic(s); }
    changed
}

fn row(ui: &mut Ui, ed: &mut OptionEditor, s: &mut WorldSettings, d: &OptDef, cx: &EditorCtx) -> bool {
    // Rows that mean nothing right now are left out rather than dimmed.
    if d.id == Opt::SingleBiome && (s.biomes != BiomeMix::Single || cx.biomes.is_empty()) { return false; }
    if d.id == Opt::SeasonDays && !s.seasons { return false; }
    if d.id == Opt::ClassicValley && cx.in_game { return false; }
    if d.id == Opt::Powers && s.mode == GameMode::Creative {
        // Creative has no unlocking at all: say so instead of offering a choice that does nothing.
        ui.setting_row(d.label, |ui, r| { let c = ui.th.ink1; ui.text_in(r, "Everything unlocked", TextStyle::BodyEm, c, Align::Right); });
        note(ui, WHY_CREATIVE);
        return false;
    }
    let why = if cx.in_game && d.fixed { WHY_FIXED } else if s.classic_valley && locked_by_classic(d.id) { WHY_CLASSIC } else { "" };
    let mut changed = false;
    if why.is_empty() { changed = control(ui, ed, s, d, cx); } else { ui.disabled(why, |ui| { control(ui, ed, s, d, cx); }); }
    changed
}

fn control(ui: &mut Ui, ed: &mut OptionEditor, s: &mut WorldSettings, d: &OptDef, cx: &EditorCtx) -> bool {
    let v = get(s, d.id);
    let mut changed = false;
    match d.ctl {
        Ctl::Toggle => {
            let mut b = v != 0;
            let r = ui.toggle(d.label, &mut b);
            ui.tooltip(d.help);
            if r.changed {
                set(s, d.id, b as i64); changed = true;
                // Leaving the authored valley: the land needs a seed of its own.
                if d.id == Opt::ClassicValley && !b && s.seed == CLASSIC_SEED { ed.rolls += 1; s.seed = random_seed(ed.entropy, ed.rolls); }
            }
            if d.id == Opt::Ai { note(ui, cx.ai_line); }
        }
        Ctl::Segmented(items) => {
            let mut i = v as usize;
            // On a narrow page long words would be cut: the same choice as a list instead.
            let room = ui.avail().w * 0.58 / items.len() as f32;
            let mut widest = 0.0f32; for it in items { widest = widest.max(ui.measure(it, TextStyle::CalloutEm)); }
            let r = if widest + 14.0 > room { ui.dropdown(d.label, &mut i, items) } else { ui.segmented(d.label, &mut i, items) };
            ui.tooltip(d.help);
            if r.changed { set(s, d.id, i as i64); changed = true; }
        }
        Ctl::Dropdown(items, help) => {
            let mut i = (v as usize).min(items.len() - 1);
            let r = ui.dropdown(d.label, &mut i, items);
            ui.tooltip(d.help);
            if r.changed { set(s, d.id, i as i64); changed = true; }
            note(ui, help[i.min(help.len() - 1)]);
        }
        Ctl::Slider { min, max, step, unit, names } => {
            let k = if unit == Unit::Times { 0.01 } else { 1.0 };
            let mut f = v as f32 * k;
            let fmt = match unit {
                Unit::Percent if !names.is_empty() => Fmt::Named(names), Unit::Percent => Fmt::Pct, Unit::Times => Fmt::Times,
                Unit::Minutes => Fmt::Mins, Unit::Days => Fmt::Days, Unit::Blocks | Unit::Count => Fmt::Int,
            };
            let r = ui.slider(d.label, &mut f, min as f32 * k..=max as f32 * k, step as f32 * k, fmt);
            ui.tooltip(d.help);
            if r.changed { let n = (f / k).round() as i64; if n != v { set(s, d.id, n); changed = true; } }
        }
        Ctl::Stepper { min, max } => {
            let mut i = v as i32;
            let r = ui.stepper(d.label, &mut i, min..=max);
            ui.tooltip(d.help);
            if r.changed { set(s, d.id, i as i64); changed = true; }
        }
        Ctl::Biome => {
            // Only on screen while "One biome" is chosen, so a small list per frame is fine.
            let names: Vec<&str> = cx.biomes.iter().map(|b| b.as_str()).collect();
            let mut i = (v as usize).min(names.len().saturating_sub(1));
            let r = ui.dropdown(d.label, &mut i, &names);
            ui.tooltip(d.help);
            if r.changed { set(s, d.id, i as i64); changed = true; }
        }
        Ctl::Seed => {
            if ed.seed_shown != Some(s.seed) { ed.seed_text.clear(); use std::fmt::Write; let _ = write!(ed.seed_text, "{}", s.seed); ed.seed_shown = Some(s.seed); }
            let (mut typed, mut roll) = (false, false);
            let text = &mut ed.seed_text;
            ui.setting_row(d.label, |ui, r| {
                let (dice, field) = r.split_right(36.0);
                typed = ui.put(Rect::new(field.x, field.y, field.w - 8.0, field.h)).text_field("seed", text, "Any words or number", 32, false).changed;
                ui.tooltip(d.help);
                roll = ui.put(dice).icon_button(Icon::Dice, "Roll a new seed").clicked;
            });
            if roll { ed.rolls += 1; s.seed = random_seed(ed.entropy, ed.rolls); changed = true; }
            else if typed && let Some(x) = seed_from_text(&ed.seed_text) && x != s.seed { s.seed = x; ed.seed_shown = Some(x); changed = true; }
        }
    }
    changed
}

/// One quiet line under a row.
fn note(ui: &mut Ui, text: &str) {
    let c = ui.th.ink3;
    ui.label(text, TextStyle::Caption, c);
}
