//! The help page: a loose sheet in the chronicler's hand with three slips at its head.
//! "What can I do?" (three ideas from the sim), "How do I make..." (the recipe helper), "Keys" (the controls card).
//! The world keeps running behind it.
use crate::draw::*;
use crate::guide::{runs, Cap, Guide, GuidePage, Notes, Run, Set};
use crate::guide_plan as plan;
use crate::scribe::Typeface;
use crate::text::TextStyle;
use crate::valley::*;
use crate::widgets::*;
use ws_types::*;

fn set(face: Typeface, size: f32, line: f32, color: Color, plain: TextStyle) -> Set { Set { face, size, line, color, plain, hand: false, shadow: false } }
/// Things a beginner should own, offered when nothing is typed.
const BASICS: [(&str, bool); 10] = [("axe", false), ("pick", false), ("bench", true), ("hearth", true), ("torch", true), ("bedroll", true), ("spade", false), ("striker", false), ("blade", false), ("kiln", true)];

impl Guide {
    pub(crate) fn draw_page(&mut self, ui: &mut Ui, snap: &Snapshot, app: &AppSettings, reg: &Registry) {
        let open = self.is_open(); let hud = &snap.hud;
        if open && !self.asked { self.asked = true; self.ask_age = 0.0; ui.emit(UiAction::Command(Command::AskHelp)); ui.sound("open"); }
        if open { self.ask_age += ui.dt(); self.shown = self.page; }
        let c = ui.canvas(); let r = Rect::new(((c.w - 780.0) * 0.5).round(), ((c.h - 520.0) * 0.5).round().max(12.0), 780.0, 520.0f32.min(c.h - 24.0));
        let mut ask_again = false; let mut go: Option<GuidePage> = None; let mut notes = self.notes(); let mut pin: Option<Option<Thing>> = None;
        let page = self.shown;
        let resp = ui.overlay("guide-page", r, Material::Paper, open, 0.3, |ui, r| {
            let ink = ui.th.ink1; let soft = ui.th.ink2; let red = if ui.valley() { rgb(RED_INK) } else { ui.th.bad };
            // the three slips
            let mut x = r.x + 30.0;
            for (label, p) in [("What can I do?", GuidePage::Ideas), ("How do I make\u{2026}", GuidePage::Recipes), ("Keys", GuidePage::Keys)] {
                let w = ui.measure(label, TextStyle::Callout) + 44.0;
                if ui.put(Rect::new(x, r.y + 18.0, w, 30.0)).chip(label, None, page == p).clicked { go = Some(p); }
                x += w + 10.0;
            }
            // how to put it away
            let small = set(Typeface::TextItalic, 14.5, 21.0, soft, TextStyle::Caption);
            let close = [Run::Key { cap: Cap::Help, glue: false }, Run::Word { s: "puts this away".into(), glue: false }];
            let cw = ui.rich(0.0, 0.0, 400.0, &close, &small, app, 0, false).1;
            ui.rich(r.right() - 30.0 - cw, r.y + 22.0, 400.0, &close, &small, app, usize::MAX, true);
            let body = Rect::new(r.x + 34.0, r.y + 66.0, r.w - 68.0, r.h - 66.0 - 26.0);
            match page {
                GuidePage::Ideas | GuidePage::Closed => self.page_ideas(ui, app, reg, body, ink, soft, red, &mut ask_again, &mut notes),
                GuidePage::Recipes => self.page_recipes(ui, hud, app, reg, body, ink, soft, red, &mut pin),
                GuidePage::Keys => self.page_keys(ui, app, body, ink, soft),
            }
        });
        if !resp.visible { return; }
        if snap.hud.ideas != self.ideas_src { self.ideas_src = snap.hud.ideas.clone(); self.ideas = self.ideas_src.iter().map(|s| { let (icon, text) = s.split_once('|').unwrap_or(("", s)); (icon.to_string(), runs(text)) }).collect(); }
        if ask_again { ui.emit(UiAction::Command(Command::AskHelp)); ui.sound("page"); self.ask_age = 0.0; }
        if let Some(p) = go && open { self.page = p; ui.sound("page"); }
        if notes != self.notes() { self.set_notes(notes); }
        if let Some(p) = pin { self.pin(p); ui.sound("paper"); }
        if resp.close && open { self.close(); ui.sound("close"); }
    }

    #[allow(clippy::too_many_arguments)]
    fn page_ideas(&mut self, ui: &mut Ui, app: &AppSettings, reg: &Registry, b: Rect, ink: Color, soft: Color, red: Color, ask_again: &mut bool, notes: &mut Notes) {
        let title = set(Typeface::Fell, 31.0, 38.0, ink, TextStyle::Title2); let hand = Set { hand: true, ..set(Typeface::Note, 25.0, 26.0, soft, TextStyle::Callout) };
        let text = set(Typeface::Text, 18.5, 25.0, ink, TextStyle::Body); let calm = ui.a11y().reduce_motion;
        ui.rich(b.x, b.y, b.w, &runs("What can I do?"), &title, app, usize::MAX, true);
        let sub = if self.ideas.is_empty() { if self.ask_age < 1.2 { "Let me look at you." } else { "Nothing comes to mind. That has never happened before." } } else { "Three things, from where you stand." };
        ui.rich(b.x + 2.0, b.y + 40.0, b.w, &runs(sub), &hand, app, usize::MAX, true);
        let top = b.y + 88.0; let row = ((b.bottom() - 58.0 - top) / 3.0).clamp(84.0, 112.0);
        for (i, (icon, lines)) in self.ideas.iter().take(3).enumerate() {
            let y = top + i as f32 * row; let a = if calm { 1.0 } else { ((self.ask_age - 0.12 - i as f32 * 0.16) / 0.3).clamp(0.0, 1.0) };
            ui.with_alpha(a, |ui| {
                let num = set(Typeface::Fell, 30.0, 34.0, red, TextStyle::Title2);
                ui.rich(b.x + 2.0, y + 8.0, 40.0, &[Run::Word { s: format!("{}.", i + 1), glue: false }], &num, app, usize::MAX, true);
                let sk = Guide::sketch_of(icon, reg);
                ui.sketch(Rect::new(b.x + 40.0, y + 2.0, 62.0, 62.0), &sk, &Pen::new(InkKind::Ink, 1.35, ink).seed(i as u32 * 5 + 2).progress(if calm { 1.0 } else { ((self.ask_age - 0.15 - i as f32 * 0.16) / 0.8).clamp(0.0, 1.0) }));
                let h = ui.rich(0.0, 0.0, b.w - 124.0, lines, &text, app, 0, false).0;
                ui.rich(b.x + 122.0, y + ((66.0 - h) * 0.5).max(0.0), b.w - 124.0, lines, &text, app, usize::MAX, true);
            });
        }
        // foot: more ideas on the left, the margin switch on the right
        let fy = b.bottom() - 40.0;
        if ui.put(Rect::new(b.x, fy, 168.0, 34.0)).button("Three others", ButtonKind::Normal).clicked { *ask_again = true; }
        let mut ix = Notes::ALL.iter().position(|n| n == notes).unwrap_or(0);
        ui.put(Rect::new(b.right() - 330.0, fy - 6.0, 330.0, 46.0)).segmented("Notes in the margin", &mut ix, &["All", "Few", "None"]);
        *notes = Notes::ALL[ix.min(2)];
    }

    fn find(&mut self, hud: &HudView, reg: &Registry) {
        let q = self.search.trim().to_lowercase(); self.results.clear();
        if q.is_empty() {
            if let Some(p) = self.pinned() { self.results.push(p); }
            // what the pack can become this minute
            for r in reg.recipes.iter() {
                if self.results.len() >= 14 { break; }
                if !(r.known || hud.known_recipes.contains(&r.key)) || !(r.station == StationKind::Hand || hud.stations.contains(&r.station)) || self.results.contains(&r.output.0) { continue; }
                let ok = r.inputs.iter().all(|(ing, n)| match ing { Ingredient::Exact(t) => plan::count_of(&hud.slots, *t) >= *n as u16, Ingredient::Tag(tag) => hud.slots.iter().take(ARMOR_AT).filter(|s| s.count > 0 && reg.tags(s.thing).contains(tag)).map(|s| s.count as u32).sum::<u32>() >= *n as u32 })
                    && (r.material_units == 0 || hud.slots.iter().take(ARMOR_AT).any(|s| s.count >= r.material_units as u16 && s.thing.kind == ThingKind::Item && reg.item(s.thing.key).is_some_and(|d| d.workable)));
                if ok { self.results.push(r.output.0); }
            }
            for (k, block) in BASICS { let t = if block { Thing::block(Sym::new(k)) } else { Thing::item(Sym::new(k)) }; if reg.exists(t) && !self.results.contains(&t) { self.results.push(t); } }
        } else {
            let mut hits: Vec<(u8, usize, Thing)> = Vec::new();
            let mut see = |name: &str, t: Thing| { let n = name.to_lowercase(); if let Some(at) = n.find(&q) { hits.push((if at == 0 { 0 } else if n[..at].ends_with(' ') { 1 } else { 2 }, n.len(), t)); } };
            for d in reg.items.iter().filter(|d| !d.name.is_empty()) { see(&d.name, Thing::item(d.key)); }
            for d in reg.blocks.iter().filter(|d| d.key.is_some() && !d.name.is_empty() && d.key.as_str() != "air") { see(&d.name, Thing::block(d.key)); }
            hits.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.key.as_str().cmp(b.2.key.as_str())));
            self.results.extend(hits.into_iter().take(60).map(|h| h.2));
        }
        if self.sel.is_none_or(|s| !q.is_empty() && !self.results.contains(&s)) { self.sel = self.results.first().copied(); self.plan = None; }
    }

    fn replan(&mut self, hud: &HudView, reg: &Registry) {
        self.plan_lines.clear();
        let Some(t) = self.sel else { self.plan = None; return };
        let p = plan::plan(reg, plan::Have { slots: &hud.slots, stations: &hud.stations, known: &hud.known_recipes }, t, 1);
        for s in &p.steps {
            let (state, trail) = match s { plan::Step::Get { need, have, .. } => (if have >= need { 1 } else { 2 }, format!("{} of {}", have.min(need), need)), plan::Step::Station { here, .. } => (if *here { 1 } else { 2 }, String::new()), plan::Step::Make { ready, .. } => (if *ready { 1 } else { 0 }, String::new()) };
            let line = match s { plan::Step::Get { thing, tag, need, from, .. } => format!("{need} \u{00D7} {}. {}", plan::get_noun(reg, *thing, *tag), plan::source_line(reg, from)), _ => plan::step_line(reg, s) };
            self.plan_lines.push((runs(&line), state, trail));
        }
        self.plan = Some(p);
    }

    #[allow(clippy::too_many_arguments)]
    fn page_recipes(&mut self, ui: &mut Ui, hud: &HudView, app: &AppSettings, reg: &Registry, b: Rect, ink: Color, soft: Color, red: Color, pin: &mut Option<Option<Thing>>) {
        // keep the list and the plan in step with what is typed and what is carried
        let mut h = 0x51u64; for s in hud.slots.iter().take(ARMOR_AT) { h = h.wrapping_mul(0x100_0000_01B3) ^ if s.count > 0 { s.thing.key.stable_hash() ^ s.count as u64 } else { 3 }; } for s in &hud.stations { h = h.wrapping_mul(31) ^ *s as u64; } h ^= (hud.known_recipes.len() as u64) << 40 ^ (reg.version as u64) << 20;
        if h != self.plan_sig { self.plan_sig = h; self.results_for = None; self.plan = None; }
        if self.results_for.as_deref() != Some(self.search.as_str()) { self.results_for = Some(self.search.clone()); self.find(hud, reg); }
        if self.plan.is_none() && self.sel.is_some() { self.replan(hud, reg); }
        let left = Rect::new(b.x, b.y, 236.0, b.h); let right = Rect::new(b.x + 262.0, b.y, b.w - 262.0, b.h);
        ui.put(Rect::new(left.x, left.y, left.w, 34.0)).search_field("guide-search", &mut self.search, "What do you want?");
        let head = set(Typeface::FellSc, 14.5, 20.0, soft, TextStyle::Caption);
        ui.rich(left.x + 2.0, left.y + 44.0, left.w, &runs(if self.search.trim().is_empty() { "Within reach, and worth having" } else { "Found" }), &head, app, usize::MAX, true);
        let mut pick = None; let sel = self.sel;
        ui.scroll("guide-results", Rect::new(left.x, left.y + 68.0, left.w, left.h - 68.0), |ui| {
            if self.results.is_empty() { ui.label("Nothing by that name.", TextStyle::Callout, soft); }
            for (i, t) in self.results.iter().enumerate() {
                let have = plan::count_of(&hud.slots, *t); let mut trail = arrayvec::ArrayString::<12>::new(); if have > 0 { let _ = std::fmt::Write::write_fmt(&mut trail, format_args!("{have}")); }
                ui.push_id(i, |ui| { if ui.list_row_sel("row", None, reg.name(*t), "", &trail, sel == Some(*t)).clicked { pick = Some(*t); } });
            }
        });
        if let Some(t) = pick { self.sel = Some(t); self.replan(hud, reg); ui.sound("quill"); }
        if ui.valley() { ui.stroke_line(&Pen::new(InkKind::Pencil, 1.0, fade(ink, 0.35)).wobble(0.6).seed(8), [b.x + 249.0, b.y + 4.0], [b.x + 249.0, b.bottom() - 4.0]); } else { ui.vline(b.x + 249.0, b.y, b.h, ui.th.hairline); }
        // the plan
        let (Some(t), Some(p)) = (self.sel, self.plan.as_ref()) else { ui.rich(right.x, right.y + 8.0, right.w, &runs("Pick a thing and I will tell you how it is come by."), &Set { hand: true, ..set(Typeface::Note, 25.0, 27.0, soft, TextStyle::Callout) }, app, usize::MAX, true); return };
        let title = set(Typeface::Fell, 28.0, 34.0, ink, TextStyle::Title2);
        ui.thing(Rect::new(right.right() - 46.0, right.y, 44.0, 44.0), t, false);
        ui.rich(right.x, right.y - 2.0, right.w - 56.0, &[Run::Word { s: reg.name(t).to_string(), glue: false }], &title, app, usize::MAX, true);
        let state = if p.can_now { "You can make it this minute." } else if p.all_here { "Everything for it is in your pack." } else if p.steps.len() == 1 && matches!(p.steps[0], plan::Step::Get { .. }) { "Nobody makes this. It has to be found." } else { "From what you carry, this is the way:" };
        let have_line; let state = if p.have > 0 { have_line = format!("You carry {}. For one more: {}", p.have, lower_first(state)); have_line.as_str() } else { state };
        let y0 = right.y + 36.0 + ui.rich(right.x + 1.0, right.y + 36.0, right.w - 56.0, &runs(state), &Set { hand: true, ..set(Typeface::Note, 24.0, 25.0, soft, TextStyle::Callout) }, app, usize::MAX, true).0 + 10.0;
        let step = set(Typeface::Text, 16.5, 22.0, ink, TextStyle::Callout); let num = set(Typeface::Fell, 18.0, 22.0, soft, TextStyle::CalloutEm); let trail = set(Typeface::TextBold, 14.5, 22.0, soft, TextStyle::Caption);
        let foot = right.bottom() - 46.0; let mut y = y0; let mut left_out = 0;
        ui.clip(Rect::new(right.x - 4.0, y0 - 4.0, right.w + 8.0, foot - y0), |ui| {
            for (i, (line, st, tr)) in self.plan_lines.iter().enumerate() {
                let tw = if tr.is_empty() { 0.0 } else { ui.rich(0.0, 0.0, 200.0, &[Run::Word { s: tr.clone(), glue: false }], &trail, app, 0, false).1 + 14.0 };
                let h = ui.rich(0.0, 0.0, right.w - 58.0 - tw, line, &step, app, 0, false).0;
                if y + h > foot - 6.0 { left_out = self.plan_lines.len() - i; break; }
                ui.rich(right.x, y, 30.0, &[Run::Word { s: format!("{}.", i + 1), glue: false }], &num, app, usize::MAX, true);
                ui.rich(right.x + 30.0, y, right.w - 58.0 - tw, line, &Set { color: if *st == 1 { fade(ink, 0.55) } else { ink }, ..step }, app, usize::MAX, true);
                if tw > 0.0 { ui.rich(right.right() - tw + 4.0, y, tw, &[Run::Word { s: tr.clone(), glue: false }], &Set { color: if *st == 2 { red } else { soft }, ..trail }, app, usize::MAX, true); }
                // have it: a tick. missing: a red ring round the count.
                if ui.valley() {
                    if *st == 1 { ui.stroke_path(&Pen::new(InkKind::Ink, 1.8, fade(ink, 0.7)).seed(i as u32).wobble(0.3), &[[right.x - 2.0 + 14.0, y + 15.0], [right.x + 16.0, y + 19.0], [right.x + 24.0, y + 6.0]]); }
                    if *st == 2 && tw > 0.0 { ui.stroke_ellipse(&Pen::new(InkKind::Ink, 1.2, red).seed(i as u32 + 3).wobble(0.6), Rect::new(right.right() - tw - 2.0, y - 1.0, tw + 4.0, 23.0)); }
                }
                y += h + 7.0;
            }
        });
        if left_out > 0 { ui.rich(right.x + 30.0, foot - 24.0, right.w, &runs(&format!("\u{2026}and {left_out} more. Do these first.")), &Set { hand: true, ..set(Typeface::Note, 21.0, 22.0, soft, TextStyle::Caption) }, app, usize::MAX, true); }
        let pinned = self.pinned() == Some(t);
        if ui.put(Rect::new(right.x, foot + 6.0, 150.0, 34.0)).button(if pinned { "Unpin" } else { "Pin it" }, if pinned { ButtonKind::Normal } else { ButtonKind::Primary }).clicked { *pin = Some(if pinned { None } else { Some(t) }); }
        ui.rich(right.x + 164.0, foot + 4.0, right.w - 164.0, &runs(if pinned { "It hangs under your compass, and the list there strikes out what you have." } else { "A pinned thing stays in the corner of your eye until you have it." }), &set(Typeface::TextItalic, 14.0, 18.0, soft, TextStyle::Caption), app, usize::MAX, true);
    }

    fn page_keys(&mut self, ui: &mut Ui, app: &AppSettings, b: Rect, ink: Color, soft: Color) {
        use Action::*;
        let title = set(Typeface::Fell, 31.0, 38.0, ink, TextStyle::Title2); let head = set(Typeface::FellSc, 14.5, 22.0, soft, TextStyle::Caption); let text = set(Typeface::Text, 17.0, 25.0, ink, TextStyle::Callout);
        ui.rich(b.x, b.y, b.w, &runs("Keys"), &title, app, usize::MAX, true);
        ui.rich(b.x + 2.0, b.y + 40.0, b.w, &runs("Yours, as you have set them."), &Set { hand: true, ..set(Typeface::Note, 25.0, 26.0, soft, TextStyle::Callout) }, app, usize::MAX, true);
        let cols: [&[(&str, &[(Cap, &str)])]; 3] = [
            &[("Getting about", &[(Cap::Move, "Walk"), (Cap::Look, "Look around"), (Cap::Act(Jump), "Jump, swim up"), (Cap::Act(Sprint), "Run"), (Cap::Act(Crouch), "Crouch")]),
              ("Other", &[(Cap::Act(Camera), "Change view"), (Cap::Act(HideUi), "Hide all this"), (Cap::Act(Screenshot), "Keep a picture")])],
            &[("Your hands", &[(Cap::Act(Dig), "Dig, hit (hold)"), (Cap::Act(Use), "Place, use, eat"), (Cap::Act(Pick), "Take what you see"), (Cap::Slots, "Belt loops"), (Cap::Act(Drop), "Drop")]),
              ("Powers", &[(Cap::Act(Describe), "Describe a thing"), (Cap::Act(Fuse), "Join two things"), (Cap::Act(Cast), "Cast"), (Cap::Act(NextSpell), "Next spell")])],
            &[("Pages", &[(Cap::Act(Inventory), "Pack and making"), (Cap::Act(Talk), "Talk"), (Cap::Act(History), "The book"), (Cap::Act(Map), "Map"), (Cap::Help, "Ideas, recipes"), (Cap::Act(Pause), "Rest")])],
        ];
        let cw = (b.w / 3.0).floor(); let top = b.y + 86.0;
        for (ci, col) in cols.iter().enumerate() {
            let x = b.x + ci as f32 * cw; let mut y = top;
            for (name, rows) in col.iter() {
                ui.rich(x, y, cw, &runs(name), &head, app, usize::MAX, true); y += 26.0;
                for (cap, label) in rows.iter() {
                    let row = [Run::Key { cap: *cap, glue: false }]; let kw = ui.rich(0.0, 0.0, cw, &row, &text, app, 0, false).1;
                    ui.rich(x + (96.0 - kw).max(0.0), y, cw, &row, &text, app, usize::MAX, true);
                    ui.rich(x + 106.0f32.max(kw + 10.0), y, cw - 110.0, &[Run::Word { s: (*label).to_string(), glue: false }], &text, app, usize::MAX, true);
                    y += 29.0;
                }
                y += 14.0;
            }
        }
        ui.rich(b.x, b.bottom() - 26.0, b.w, &runs("Any of these can be changed: Rest, then Settings, then Controls."), &set(Typeface::TextItalic, 14.5, 20.0, soft, TextStyle::Caption), app, usize::MAX, true);
    }
}
fn lower_first(s: &str) -> String { let mut c = s.chars(); match c.next() { Some(f) => f.to_lowercase().collect::<String>() + c.as_str(), None => String::new() } }
