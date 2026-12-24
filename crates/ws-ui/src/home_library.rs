//! My Worlds, Import World and the Creations library.
use super::{main::{inner, tile, HomeUi, Inner, Screen}, model::*};
use crate::*;
use ws_types::*;

#[derive(Default)]
pub struct Library {
    // My Worlds
    pub(super) query: String,
    pub(super) sort: usize,
    pub(super) selected: String,
    pub(super) rename: String,
    pub(super) rename_for: String,
    pub(super) confirm_delete: bool,
    pub(super) order: Vec<usize>,
    // Creations
    pub(super) kind: usize,
    pub(super) cquery: String,
    pub(super) cselected: Option<Thing>,
    pub(super) confirm_cdelete: bool,
    pub(super) corder: Vec<usize>,
    pub(super) csig: Option<(usize, usize, u64)>,
    /// Choosing which world a creation goes to.
    pub(super) bring: bool,
    /// The ink drawing chosen for each creation (by index in `HomeData::creations`), worked out once.
    pub(super) csketch: Vec<Option<crate::Sketch<'static>>>,
    pub(super) buf: String,
}

impl Library {
    /// Filter, sort and keep a selection for My Worlds.
    pub(super) fn prep_worlds(&mut self, data: &HomeData, app: &AppSettings) {
        let lib = self;
    // Filter and sort into a retained index list.
    lib.order.clear();
    lib.order.extend((0..data.worlds.len()).filter(|&i| lib.query.is_empty() || matches(&data.worlds[i].name, &lib.query)));
    let w = &data.worlds;
    match lib.sort {
        1 => lib.order.sort_unstable_by(|&a, &b| w[a].name.to_lowercase().cmp(&w[b].name.to_lowercase()).then(a.cmp(&b))),
        2 => lib.order.sort_unstable_by(|&a, &b| w[b].bytes.cmp(&w[a].bytes).then(a.cmp(&b))),
        _ => lib.order.sort_unstable_by(|&a, &b| w[b].last_played.cmp(&w[a].last_played).then(a.cmp(&b))),
    }
    // Something is always selected: the inspector never jumps in and out.
    if !lib.order.iter().any(|&i| w[i].id == lib.selected) {
        // A question about a world that is gone goes with it.
        if !lib.selected.is_empty() || lib.order.is_empty() { lib.confirm_delete = false; }
        lib.selected = lib.order.iter().find(|&&i| w[i].id == app.last_world).or(lib.order.first()).map(|&i| w[i].id.clone()).unwrap_or_default();
    }
        let sel = w.iter().find(|x| x.id == lib.selected);
        if lib.rename_for != lib.selected { lib.rename_for.clone_from(&lib.selected); lib.rename = sel.map(|x| safe(&x.name, 32)).unwrap_or_default(); }
    }
    /// Filter, sort and keep a selection for Creations.
    pub(super) fn prep_creations(&mut self, data: &HomeData) {
        let lib = self; let cs = &data.creations;
    lib.kind = lib.kind.min(KINDS.len() - 1);
    let kind = KINDS[lib.kind].1;
    // Sorting 500 names is the dearest thing on this screen: only when the list, the kind or the search changed.
    let sig = (cs.len(), lib.kind, cs.iter().map(|c| c.name.len() as u64 * 31 + c.thing.kind as u64).sum::<u64>() ^ rng::hash_str(&lib.cquery));
    if lib.csig != Some(sig) {
        lib.csig = Some(sig);
        lib.csketch.clear();
        lib.corder.clear();
        lib.corder.extend((0..cs.len()).filter(|&i| kind.is_none_or(|k| cs[i].thing.kind == k) && (lib.cquery.is_empty() || matches(&cs[i].name, &lib.cquery))));
        lib.corder.sort_by_cached_key(|&i| (cs[i].name.to_lowercase(), i));
    }
    lib.corder.retain(|&i| i < cs.len());
    lib.csketch.resize(cs.len(), None);
    if !lib.corder.iter().any(|&i| Some(cs[i].thing) == lib.cselected) { if lib.cselected.is_some() || lib.corder.is_empty() { lib.confirm_cdelete = false; } lib.cselected = lib.corder.first().map(|&i| cs[i].thing); }
    }
    pub(super) fn stage_delete(&mut self, creation: bool) { if creation { self.confirm_cdelete = true } else { self.confirm_delete = true } }
}

pub(super) const INSPECTOR: f32 = 320.0;

/// Label over value, the quiet way facts are listed in both inspectors.
pub(super) fn fact(ui: &mut Ui, label: &str, value: &str) {
    let th = ui.th;
    let r = ui.alloc(ui.avail().w, 22.0);
    let (a, b) = if ui.on_paper { (TextStyle::BookCaption, TextStyle::BookItalic) } else { (TextStyle::Callout, TextStyle::Callout) };
    ui.text_in(Rect::new(r.x, r.y, 96.0, r.h), label, a, th.ink3, Align::Left);
    ui.text_in(Rect::new(r.x + 96.0, r.y, r.w - 96.0, r.h), value, b, th.ink1, Align::Left);
}

pub(super) fn empty_state(ui: &mut Ui, r: Rect, title: &str, line: &str) {
    let th = ui.th;
    let c = r.center();
    ui.text_in(Rect::new(r.x, c[1] - 34.0, r.w, 28.0), title, TextStyle::Title2, th.ink1, Align::Center);
    ui.text_in(Rect::new(r.x, c[1] - 2.0, r.w, 20.0), line, TextStyle::Body, th.ink2, Align::Center);
}

pub(super) fn my_worlds(h: &mut HomeUi, ui: &mut Ui, data: &HomeData, app: &AppSettings, open: bool) -> SheetResponse {
    let lib = &mut h.lib;
    let mut go: Option<Screen> = None;
    let mut done = false;
    lib.prep_worlds(data, app);
    let w = &data.worlds;
    let sel = w.iter().find(|x| x.id == lib.selected);
    if lib.rename_for != lib.selected { lib.rename_for.clone_from(&lib.selected); lib.rename = sel.map(|x| safe(&x.name, 32)).unwrap_or_default(); }

    let resp = ui.sheet("my_worlds", "My Worlds", open, false, |ui, rc| {
        let th = ui.th;
        let Inner { body: b, foot, .. } = inner(rc, false);
        if w.is_empty() {
            empty_state(ui, Rect::new(b.x, b.y, b.w, b.h - 40.0), "No worlds yet", "Every world starts in the same valley. Yours will not stay that way.");
            let c = b.center();
            if ui.put(Rect::new(c[0] - 80.0, c[1] + 16.0, 160.0, 40.0)).button("New World", ButtonKind::Primary).clicked { go = Some(Screen::NewWorld); }
        } else {
            let gw = b.w - INSPECTOR - 24.0;
            ui.put(Rect::new(b.x, b.y + 4.0, 280.0, 28.0)).search_field("world_search", &mut lib.query, "Search");
            ui.put(Rect::new(b.x + gw - 240.0, b.y, 240.0, 28.0)).segmented("", &mut lib.sort, &["Recent", "Name", "Size"]);
            let grid = Rect::new(b.x, b.y + 44.0, gw, b.h - 44.0);
            if lib.order.is_empty() {
                empty_state(ui, grid, "Nothing by that name", "Try fewer letters.");
            }
            let cols = 3u32;
            let cw = ((gw - 16.0 * (cols as f32 - 1.0)) / cols as f32).floor();
            let ch = (cw * 9.0 / 16.0).round() + 56.0;
            let mut pick: Option<usize> = None;
            let mut play: Option<usize> = None;
            ui.scroll("world_grid", grid, |ui| {
                ui.grid(cols, [cw, ch], 16.0, |ui| {
                    for &i in &lib.order {
                        let x = &w[i];
                        world_line(x, &mut lib.buf);
                        let name = safe(&x.name, 64);
                        let r = ui.card(&x.id, (x.thumb != 0).then_some(x.thumb), &name, &lib.buf, x.id == lib.selected);
                        if r.clicked { if x.id == lib.selected { play = Some(i); } else { pick = Some(i); } }
                    }
                });
                ui.space(8.0);
            });
            if let Some(i) = pick { lib.selected.clone_from(&w[i].id); lib.confirm_delete = false; ui.sound("click"); }
            if let Some(i) = play { ui.emit(UiAction::OpenWorld(w[i].id.clone())); }

            // Inspector: one world in full, with what happened lately.
            let ins = Rect::new(b.right() - INSPECTOR, b.y, INSPECTOR, b.h);
            ui.fill(ins, 12.0, th.fill0);
            if let Some(x) = sel {
                ui.scroll("world_inspector", ins.inset(16.0), |ui| {
                    let aw = ui.avail().w;
                    let t = ui.alloc(aw, (aw * 9.0 / 16.0).round());
                    if x.thumb != 0 { ui.image(t, x.thumb, 8.0); } else { ui.fill(t, 8.0, th.fill0); ui.text_in(t, "No picture yet", TextStyle::Caption, th.ink3, Align::Center); }
                    ui.space(4.0);
                    let r = ui.alloc(aw, 36.0);
                    let field = ui.put(r).text_field("world_rename", &mut lib.rename, "World name", 32, false);
                    ui.tooltip("Type a new name and press Return");
                    let clean = ws_types::text::clean(&lib.rename, 32);
                    if field.submitted && !clean.is_empty() && clean != x.name { ui.emit(UiAction::RenameWorld(x.id.clone(), clean)); ui.sound("click"); }
                    ui.space(4.0);
                    world_line(x, &mut lib.buf); fact(ui, "Story", &lib.buf);
                    fact(ui, "Mode", x.mode.label());
                    lib.buf.clear(); ago(x.now, x.last_played, &mut lib.buf); fact(ui, "Played", &lib.buf);
                    lib.buf.clear(); file_size(x.bytes, &mut lib.buf); fact(ui, "Size", &lib.buf);
                    if !x.forked_from.is_empty() { let s = safe(&x.forked_from, 48); fact(ui, "Fork of", &s); }
                    if !x.truth.is_empty() {
                        ui.section("Its strange truth");
                        let s = safe(&x.truth, 200);
                        ui.paragraph(&s, TextStyle::Callout, th.ink2);
                    }
                    ui.section("Lately");
                    if x.history.is_empty() { ui.label("Nothing has changed here yet.", TextStyle::Callout, th.ink3); }
                    for line in x.history.iter().take(5) {
                        let s = safe(line, 96);
                        let hgt = ui.measure_wrap(&s, TextStyle::Callout, aw - 16.0).max(18.0);
                        let r = ui.alloc(aw, hgt);
                        ui.fill(Rect::new(r.x + 2.0, r.y + 7.0, 4.0, 4.0), 2.0, th.accent);
                        ui.text_wrap(Rect::new(r.x + 16.0, r.y, r.w - 16.0, r.h), &s, TextStyle::Callout, th.ink2, 3);
                    }
                    ui.space(8.0);
                });
            }
        }
        // Footer: places on the left, what to do with the selected world on the right.
        let (l, rest) = foot.split_left(136.0);
        if ui.put(l).button(crate::os_str!("Show in Finder", "Show in Explorer"), ButtonKind::Quiet).clicked { ui.emit(UiAction::RevealWorlds); }
        let (l, rest) = rest.split_left(120.0);
        if ui.put(l).button("Import\u{2026}", ButtonKind::Quiet).clicked { go = Some(Screen::Import); }
        if let Some(x) = sel {
            let mut r = rest;
            let mut next = |w: f32| { let (b, rem) = r.split_right(w); r = Rect::new(rem.x, rem.y, rem.w - 8.0, rem.h); b };
            if ui.put(next(120.0)).button("Play", ButtonKind::Primary).clicked { ui.emit(UiAction::OpenWorld(x.id.clone())); }
            if ui.put(next(88.0)).button("Fork", ButtonKind::Normal).clicked { ui.emit(UiAction::ForkWorld(x.id.clone())); ui.toast("Forked. The copy keeps the whole history.", ToastKind::Good); }
            ui.tooltip("A copy with the same laws and history, free to go its own way");
            if ui.put(next(96.0)).button("Export\u{2026}", ButtonKind::Normal).clicked { ui.emit(UiAction::ExportWorld(x.id.clone())); }
            ui.tooltip("One .world file with thumbnail and history. Never contains your AI key.");
            if ui.put(next(132.0)).button(crate::os_str!("Move to Trash", "Delete"), ButtonKind::Quiet).clicked { lib.confirm_delete = true; }
        } else {
            let (d, _) = rest.split_right(120.0);
            done = ui.put(d).button("Done", ButtonKind::Normal).clicked;
        }
    });
    // Delete is the one destructive thing here: it asks, and it only moves the world to the Trash.
    if let Some(x) = sel {
        let mut title = String::with_capacity(64);
        title.push_str("Move \u{201C}"); title.push_str(&safe(&x.name, 28)); title.push_str(crate::os_str!("\u{201D} to the Trash?", "\u{201D} to the Recycle Bin?"));
        let (mut yes, mut no) = (false, false);
        let m = ui.modal("confirm_delete_world", &title, lib.confirm_delete && open, |ui| {
            let th = ui.th;
            ui.paragraph(crate::os_str!("The world and its history leave My Worlds. You can put it back from the Trash in Finder until you empty it.", "The world and its history leave My Worlds. You can put it back from the Recycle Bin until you empty it."), TextStyle::Body, th.ink2);
            ui.space(8.0);
            let r = ui.alloc(ui.avail().w, 40.0);
            let (d, rest) = r.split_right(148.0);
            yes = ui.put(d).button(crate::os_str!("Move to Trash", "Delete"), ButtonKind::Danger).clicked;
            let (c, _) = Rect::new(rest.x, rest.y, rest.w - 8.0, rest.h).split_right(96.0);
            no = ui.put(c).button("Cancel", ButtonKind::Normal).clicked;
        });
        if yes { ui.emit(UiAction::DeleteWorld(x.id.clone())); lib.selected.clear(); }
        if yes || no || m.close { lib.confirm_delete = false; }
    }
    if let Some(s) = go { h.open(s); }
    SheetResponse { visible: resp.visible, close: (resp.close && !h.lib.confirm_delete) || done }
}

pub(super) fn import(h: &mut HomeUi, ui: &mut Ui, data: &HomeData, open: bool) -> SheetResponse {
    let mut go_worlds = false;
    let mut done = false;
    let im = &data.import;
    let resp = ui.sheet("import", "Import World", open, false, |ui, rc| {
        let th = ui.th;
        let Inner { body: b, foot, .. } = inner(rc, false);
        let col = Rect::new(b.x + (b.w - 560.0) * 0.5, b.y, 560.0, b.h);
        if im.file.is_empty() {
            // The drop zone.
            let z = Rect::new(col.x, col.y + (col.h - 240.0) * 0.5 - 16.0, col.w, 240.0);
            ui.boxed(z, 16.0, th.fill0, th.hairline, 1.0);
            ui.icon(Rect::new(z.x + z.w * 0.5 - 16.0, z.y + 48.0, 32.0, 32.0), Icon::Import, th.ink2);
            ui.text_in(Rect::new(z.x, z.y + 96.0, z.w, 28.0), "Drop a .world file here", TextStyle::Title2, th.ink1, Align::Center);
            ui.text_in(Rect::new(z.x, z.y + 128.0, z.w, 20.0), "Or choose one. It is checked before anything is saved.", TextStyle::Body, th.ink2, Align::Center);
            if ui.put(Rect::new(z.x + z.w * 0.5 - 80.0, z.y + 168.0, 160.0, 40.0)).button("Choose File\u{2026}", ButtonKind::Primary).clicked { ui.emit(UiAction::ImportFile); }
        } else {
            ui.area(col, |ui| {
                let name = safe(&im.file, 64);
                ui.label(&name, TextStyle::Headline, th.ink1);
                ui.label("Files from other people are treated as untrusted. Nothing in them is ever run.", TextStyle::Callout, th.ink2);
                ui.space(8.0);
                for (step, state, why) in &im.steps {
                    let r = ui.alloc(ui.avail().w, 36.0);
                    ui.fill(r, 8.0, th.fill0);
                    let (icon, color, word) = match state {
                        StepState::Pending => (Icon::Dot, th.ink3, "Waiting"), StepState::Working => (Icon::Dot, th.info, "Checking"),
                        StepState::Ok => (Icon::Check, th.good, "OK"), StepState::Failed => (Icon::Warn, th.bad, "Failed"),
                    };
                    ui.icon(Rect::new(r.x + 12.0, r.y + 10.0, 16.0, 16.0), icon, color);
                    let s = safe(step, 48);
                    ui.text_in(Rect::new(r.x + 40.0, r.y, 220.0, r.h), &s, TextStyle::Callout, if *state == StepState::Pending { th.ink3 } else { th.ink1 }, Align::Left);
                    let s = if why.is_empty() { word.to_string() } else { safe(why, 64) };
                    ui.text_in(Rect::new(r.x + 268.0, r.y, r.w - 280.0, r.h), &s, TextStyle::Callout, if *state == StepState::Failed { th.bad } else { th.ink2 }, Align::Right);
                }
                for wn in im.warnings.iter().take(4) {
                    let s = safe(wn, 96);
                    ui.label(&s, TextStyle::Callout, th.warn);
                }
                ui.space(8.0);
                if im.failed() {
                    ui.paragraph("This file could not be imported. Nothing was saved.", TextStyle::Body, th.ink1);
                } else if im.done() {
                    match data.worlds.iter().find(|w| w.id == im.world) {
                        Some(w) => {
                            let mut line = String::new(); world_line(w, &mut line);
                            let name = safe(&w.name, 64);
                            let r = ui.alloc(ui.avail().w, 88.0);
                            ui.fill(r, 12.0, th.fill0);
                            let t = Rect::new(r.x + 8.0, r.y + 8.0, 128.0, 72.0);
                            if w.thumb != 0 { ui.image(t, w.thumb, 8.0); } else { ui.fill(t, 8.0, th.fill0); }
                            ui.text_in(Rect::new(r.x + 152.0, r.y + 20.0, r.w - 168.0, 22.0), &name, TextStyle::Headline, th.ink1, Align::Left);
                            ui.text_in(Rect::new(r.x + 152.0, r.y + 46.0, r.w - 168.0, 18.0), &line, TextStyle::Callout, th.ink2, Align::Left);
                        }
                        None => ui.label("Imported. It is in My Worlds.", TextStyle::Body, th.ink1),
                    }
                }
            });
        }
        let (l, rest) = foot.split_left(160.0);
        if !im.file.is_empty() && (im.failed() || im.done()) && ui.put(l).button("Choose Another\u{2026}", ButtonKind::Quiet).clicked { ui.emit(UiAction::ImportFile); }
        if im.done() {
            let (p, rest) = rest.split_right(120.0);
            if ui.put(p).button("Play", ButtonKind::Primary).clicked { ui.emit(UiAction::OpenWorld(im.world.clone())); }
            let (f, rest) = Rect::new(rest.x, rest.y, rest.w - 8.0, rest.h).split_right(140.0);
            if ui.put(f).button("Play as a Fork", ButtonKind::Normal).clicked { ui.emit(UiAction::ForkWorld(im.world.clone())); }
            ui.tooltip("Keep the imported world as it arrived and play a copy");
            let (m, _) = Rect::new(rest.x, rest.y, rest.w - 8.0, rest.h).split_right(120.0);
            go_worlds = ui.put(m).button("My Worlds", ButtonKind::Quiet).clicked;
        } else {
            let (d, _) = rest.split_right(120.0);
            done = ui.put(d).button(if im.file.is_empty() { "Cancel" } else { "Close" }, ButtonKind::Normal).clicked;
        }
    });
    if go_worlds { h.lib.selected.clone_from(&im.world); h.back(); h.open(Screen::MyWorlds); }
    SheetResponse { visible: resp.visible, close: resp.close || done }
}

pub(super) const KINDS: [(&str, Option<ThingKind>); 6] = [("All", None), ("Blocks", Some(ThingKind::Block)), ("Creatures", Some(ThingKind::Creature)), ("Items", Some(ThingKind::Item)), ("Spells", Some(ThingKind::Spell)), ("Buildings", Some(ThingKind::Building))];

pub(super) fn creations(h: &mut HomeUi, ui: &mut Ui, data: &HomeData, app: &AppSettings, open: bool) -> SheetResponse {
    let lib = &mut h.lib;
    let mut done = false;
    let cs = &data.creations;
    lib.prep_creations(data);
    let sel = lib.cselected.and_then(|t| cs.iter().find(|c| c.thing == t));
    let last_world = data.worlds.iter().find(|w| w.id == app.last_world).or_else(|| data.worlds.iter().max_by_key(|w| w.last_played));

    let resp = ui.sheet("creations", "Creations", open, true, |ui, rc| {
        let th = ui.th;
        let Inner { body: b, side, foot } = inner(rc, true);
        ui.area(side, |ui| {
            for (i, (label, _)) in KINDS.iter().enumerate() {
                if ui.sidebar_row(label, None, lib.kind == i).clicked { lib.kind = i; }
            }
        });
        if cs.is_empty() {
            empty_state(ui, b, "Nothing saved yet", "Fuse or describe something in a world, then choose Save to Creations.");
        } else {
            let gw = b.w - INSPECTOR - 24.0;
            ui.put(Rect::new(b.x, b.y + 4.0, 280.0, 28.0)).search_field("creation_search", &mut lib.cquery, "Search");
            let grid = Rect::new(b.x, b.y + 44.0, gw, b.h - 44.0);
            if lib.corder.is_empty() { empty_state(ui, grid, "Nothing here", "Try another kind or fewer letters."); }
            let cols = ((gw + 12.0) / (148.0 + 12.0)).floor().max(1.0) as u32;
            let cw = ((gw - 12.0 * (cols as f32 - 1.0)) / cols as f32).floor();
            let mut pick = None;
            ui.scroll("creation_grid", grid, |ui| {
                ui.grid(cols, [cw, 152.0], 12.0, |ui| {
                    for &i in &lib.corder {
                        let c = &cs[i];
                        let r = ui.alloc(cw, 152.0);
                        let name = safe(&c.name, 48);
                        ui.push_id((c.thing.kind as u8, c.thing.key.as_str()), |ui| {
                            if tile(ui, "creation", r, Some(c.thing) == lib.cselected, 12.0, |ui, r, _| {
                                ui.thing(Rect::new(r.x + (r.w - 80.0) * 0.5, r.y + 14.0, 80.0, 80.0), c.thing, false);
                                ui.text_in(Rect::new(r.x + 10.0, r.y + 102.0, r.w - 20.0, 20.0), &name, TextStyle::CalloutEm, th.ink1, Align::Center);
                                ui.text_in(Rect::new(r.x + 10.0, r.y + 122.0, r.w - 20.0, 16.0), c.thing.kind.label(), TextStyle::Caption, th.ink3, Align::Center);
                            }).clicked { pick = Some(c.thing); }
                        });
                    }
                });
                ui.space(8.0);
            });
            if pick.is_some() { lib.cselected = pick; lib.confirm_cdelete = false; }

            let ins = Rect::new(b.right() - INSPECTOR, b.y, INSPECTOR, b.h);
            ui.fill(ins, 12.0, th.fill0);
            if let Some(c) = sel {
                ui.scroll("creation_inspector", ins.inset(16.0), |ui| {
                    let aw = ui.avail().w;
                    let t = ui.alloc(aw, 120.0);
                    ui.thing(Rect::new(t.x + (t.w - 112.0) * 0.5, t.y + 4.0, 112.0, 112.0), c.thing, false);
                    let name = safe(&c.name, 48);
                    ui.label(&name, TextStyle::Title2, th.ink1);
                    let (icon, color) = th.cause(CauseKind::Creation);
                    let r = ui.alloc(aw, 20.0);
                    ui.icon(Rect::new(r.x, r.y + 2.0, 16.0, 16.0), icon, color);
                    lib.buf.clear(); lib.buf.push_str(c.thing.kind.label());
                    if !c.origin.is_empty() { lib.buf.push_str(" from "); lib.buf.push_str(&safe(&c.origin, 32)); }
                    ui.text_in(Rect::new(r.x + 22.0, r.y, r.w - 22.0, r.h), &lib.buf, TextStyle::Callout, th.ink2, Align::Left);
                    if !c.made_from.is_empty() { let s = safe(&c.made_from, 120); ui.paragraph(&s, TextStyle::Callout, th.ink3); }
                    if !c.props.is_empty() { ui.section("What it is"); ui.prop_bars(&c.props[..c.props.len().min(6)]); }
                    if !c.behaviours.is_empty() {
                        ui.section("What it does");
                        for s in c.behaviours.iter().take(3) { let s = safe(s, 160); ui.paragraph(&s, TextStyle::Callout, th.ink2); }
                    }
                    if !c.limits.is_empty() {
                        ui.section("Limits");
                        for s in c.limits.iter().take(4) { let s = safe(s, 120); ui.paragraph(&s, TextStyle::Callout, th.warn); }
                    }
                    ui.space(8.0);
                });
            }
        }
        if let Some(c) = sel {
            let mut r = foot;
            let mut next = |w: f32| { let (b, rem) = r.split_right(w); r = Rect::new(rem.x, rem.y, rem.w - 8.0, rem.h); b };
            let bring = next(168.0);
            match last_world {
                Some(w) if !data.in_game => {
                    if ui.put(bring).button("Bring into World", ButtonKind::Primary).clicked {
                        ui.emit(UiAction::BringCreation(c.thing));
                        let mut s = String::from("Waiting for you in "); s.push_str(&safe(&w.name, 28)); s.push('.');
                        ui.toast(&s, ToastKind::Good);
                    }
                    let mut s = String::from("It will be in your pack the next time you play "); s.push_str(&safe(&w.name, 28));
                    ui.tooltip(&s);
                }
                _ if data.in_game => { if ui.put(bring).button("Bring into World", ButtonKind::Primary).clicked { ui.emit(UiAction::BringCreation(c.thing)); } }
                _ => ui.disabled("Make a world first", |ui| { ui.put(bring).button("Bring into World", ButtonKind::Primary); }),
            }
            if ui.put(next(96.0)).button("Export\u{2026}", ButtonKind::Normal).clicked { ui.emit(UiAction::ExportCreation(c.thing)); }
            if ui.put(next(88.0)).button("Delete", ButtonKind::Quiet).clicked { lib.confirm_cdelete = true; }
        } else {
            let (d, _) = foot.split_right(120.0);
            done = ui.put(d).button("Done", ButtonKind::Normal).clicked;
        }
    });
    if let Some(c) = sel {
        let mut title = String::with_capacity(64);
        title.push_str("Delete \u{201C}"); title.push_str(&safe(&c.name, 28)); title.push_str("\u{201D}?");
        let (mut yes, mut no) = (false, false);
        let m = ui.modal("confirm_delete_creation", &title, lib.confirm_cdelete && open, |ui| {
            let th = ui.th;
            ui.paragraph("It leaves your library. Worlds that already hold it keep it.", TextStyle::Body, th.ink2);
            ui.space(8.0);
            let r = ui.alloc(ui.avail().w, 40.0);
            let (d, rest) = r.split_right(104.0);
            yes = ui.put(d).button("Delete", ButtonKind::Danger).clicked;
            let (cn, _) = Rect::new(rest.x, rest.y, rest.w - 8.0, rest.h).split_right(96.0);
            no = ui.put(cn).button("Cancel", ButtonKind::Normal).clicked;
        });
        if yes { ui.emit(UiAction::DeleteCreation(c.thing)); lib.cselected = None; }
        if yes || no || m.close { lib.confirm_cdelete = false; }
    }
    SheetResponse { visible: resp.visible, close: (resp.close && !h.lib.confirm_cdelete) || done }
}
