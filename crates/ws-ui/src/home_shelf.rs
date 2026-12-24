//! My Worlds as small framed paintings on shelves, Creations as specimens pinned to a cloth board, Import as a
//! letter being checked (docs/ART_UI.md). Selection, filtering and actions are the v1 ones in home_library.rs.
use super::{craft::*, library::{fact, KINDS}, main::{HomeUi, Screen}, model::*, paper::object_rect};
use crate::*;
use ws_types::*;

const NOTE_W: f32 = 336.0;

/// The note pinned beside a shelf or board: paper, a pin, and a scrolling column in ink. Returns the footer row.
fn note(ui: &mut Ui, key: &str, r: Rect, seed: u32, body: impl FnOnce(&mut Ui, f32)) -> Rect {
    paper(ui, r, seed);
    pin(ui, r.x + r.w * 0.5, r.y + 11.0);
    let b = r.inset_xy(24.0, 26.0);
    let foot = Rect::new(b.x, b.bottom() - 36.0, b.w, 36.0);
    on_paper(ui, |ui| ui.scroll(key, Rect::new(b.x, b.y, b.w, b.h - 48.0), |ui| { let w = ui.avail().w; body(ui, w); ui.space(8.0); }));
    foot
}

/// Which ink drawing stands for a creation: the thing itself when this game knows it, else what its name and origin suggest.
fn sketch_for(c: &CreationCard) -> Sketch<'static> {
    let reg: &'static Registry = &ws_content::content().registry;
    let mut sk = if reg.exists(c.thing) || matches!(c.thing.kind, ThingKind::Spell | ThingKind::Building) { Sketch::of_thing(c.thing, reg) } else { Sketch::of_words(&c.name, reg) };
    if matches!(sk, Sketch::Unknown) { sk = Sketch::of_words(&c.made_from, reg); }
    if matches!(sk, Sketch::Unknown) { sk = match c.thing.kind { ThingKind::Creature => Sketch::Person, ThingKind::Block => Sketch::Block(Shape::Cube), ThingKind::Item => Sketch::Item(ItemRole::Material, ToolClass::None), ThingKind::Spell => Sketch::Spell, ThingKind::Building => Sketch::House }; }
    sk
}
fn specimen(ui: &mut Ui, r: Rect, slot: &mut Option<Sketch<'static>>, c: &CreationCard, seed: u32) {
    let sk = *slot.get_or_insert_with(|| sketch_for(c));
    ui.sketch(r, &sk, &Pen::ink(1.3).seed(seed).wobble(0.5));
}

fn heading(ui: &mut Ui, text: &str) { let c = ui.th.ink3; ui.space(6.0); ui.label(text, TextStyle::BookCaption, c); }

/// A line of writing on the dimmed scene itself (titles above shelves).
fn chalk(ui: &mut Ui, r: Rect, s: &str, style: TextStyle, align: Align) { ui.with_text_shadow(|ui| ui.text_in(r, s, style, rgba(0xF6F1E4, 0.96), align)); }

pub(super) fn my_worlds(h: &mut HomeUi, ui: &mut Ui, data: &HomeData, app: &AppSettings, open: bool) -> SheetResponse {
    let lib = &mut h.lib;
    let (mut go, mut done) = (None, false);
    lib.prep_worlds(data, app);
    let w = &data.worlds;
    let sel = w.iter().find(|x| x.id == lib.selected);
    let r = object_rect(ui);
    let resp = ui.overlay("shelf", r, Material::None, open, 0.5, |ui, r| {
        if w.is_empty() {
            // One empty frame on one shelf, and a note.
            let pic = Rect::new(r.x + r.w * 0.5 - 150.0, r.y + 90.0, 300.0, 169.0);
            plank(ui, Rect::new(r.x + r.w * 0.5 - 260.0, pic.bottom() + 9.0, 520.0, 14.0), Wood::Dark, 3);
            frame(ui, pic, 1, 0.0);
            ui.fill(pic, 0.0, rgb(PAPER_DIM));
            hand_in(ui, pic, "nothing painted yet", rgba(INK, 0.6), Align::Center);
            chalk(ui, Rect::new(r.x, pic.bottom() + 44.0, r.w, 30.0), "Every world starts in the same valley. Yours will not stay that way.", TextStyle::Book, Align::Center);
            if tag(ui, "New World", Rect::new(r.x + r.w * 0.5 - 88.0, pic.bottom() + 92.0, 176.0, 44.0), Tag::Stamp).clicked { go = Some(Screen::NewWorld); }
            done = tag(ui, "Back", Rect::new(r.x + r.w * 0.5 - 50.0, pic.bottom() + 150.0, 100.0, 36.0), Tag::Plain).clicked;
            return;
        }
        let gw = r.w - NOTE_W - 28.0;
        chalk(ui, Rect::new(r.x, r.y - 4.0, 300.0, 40.0), "My Worlds", TextStyle::BookTitle, Align::Left);
        // A slip of paper with the search line and how the shelf is ordered.
        let slip_r = Rect::new(r.x + gw - 470.0, r.y, 470.0, 40.0);
        paper(ui, slip_r, 11);
        on_paper(ui, |ui| {
            ui.put(Rect::new(slip_r.x + 10.0, slip_r.y + 2.0, 220.0, 36.0)).search_field("world_search", &mut lib.query, "Find a world");
            words_row(ui, "sort", Rect::new(slip_r.x + 240.0, slip_r.y + 7.0, 226.0, 26.0), &["Recent", "Name", "Size"], &mut lib.sort, TextStyle::BookCaption);
        });
        // Shelves: three paintings to a plank.
        let cols = 3usize;
        let pw = ((gw - 30.0 - (cols as f32 - 1.0) * 40.0) / cols as f32).floor();
        let ph = (pw * 9.0 / 16.0).round();
        let row_h = ph + 18.0 + 14.0 + 40.0;
        let (mut pick, mut play) = (None, None);
        let area = Rect::new(r.x, r.y + 56.0, gw, r.h - 56.0 - 52.0);
        if lib.order.is_empty() { chalk(ui, Rect::new(area.x, area.y + 80.0, area.w, 30.0), "No painting by that name.", TextStyle::Book, Align::Center); }
        ui.scroll("shelves", area, |ui| {
            for (row, chunk) in lib.order.chunks(cols).enumerate() {
                let rr = ui.alloc(0.0, row_h);
                if rr.bottom() < area.y - 12.0 || rr.y > area.bottom() + 12.0 { continue; }
                let shelf_y = rr.y + 12.0 + ph + 9.0;
                plank(ui, Rect::new(rr.x, shelf_y, rr.w - 6.0, 14.0), if row % 2 == 0 { Wood::Dark } else { Wood::Fresh }, 50 + row as u32);
                for (c, &i) in chunk.iter().enumerate() {
                    let x = &w[i];
                    let chosen = x.id == lib.selected;
                    ui.push_id(("painting", x.id.as_str()), |ui| {
                        let seed = rng::hash_str(&x.id) as u32;
                        // Leaning on the shelf: no two stand quite the same.
                        let lean = (h01(seed, 1) - 0.5) * 8.0;
                        let base = Rect::new(rr.x + 15.0 + c as f32 * (pw + 40.0) + lean, rr.y + 12.0, pw, ph);
                        let id = ui.id("p");
                        let resp = ui.interact_r(id, base.inset(-9.0), 3.0);
                        let lift = ui.spring("lift", if chosen { 1.0 } else if resp.hovered { 0.5 } else { 0.0 }, 0.3, 0.7);
                        let pic = base.offset(0.0, -5.0 * lift);
                        // Leaning against the wall: turned a hair about its foot on the shelf.
                        let turn = (h01(seed, 5) - 0.5) * 0.04 * (1.0 - lift);
                        ui.with_rot(turn, [pic.x + pic.w * 0.5, pic.bottom() + 9.0], |ui| {
                        frame(ui, pic, seed, lift);
                        if x.thumb != 0 { ui.image(pic, x.thumb, 0.0); } else { ui.fill(pic, 0.0, rgb(PAPER_DIM)); hand_in(ui, pic, "not painted yet", rgba(INK, 0.55), Align::Center); }
                        if !chosen && !resp.hovered { ui.fill(pic, 0.0, rgba(0x000000, 0.16)); }
                        });
                        // The name on a scrap tucked under the shelf's edge.
                        let name = safe(&x.name, 28);
                        let lw = (hand_w(ui, &name) + 24.0).min(pw + 10.0);
                        let lr = Rect::new(base.x + (pw - lw) * 0.5, shelf_y + 16.0, lw, 24.0);
                        ui.with_rot((h01(seed, 6) - 0.5) * 0.06, lr.center(), |ui| scrap(ui, lr, seed, 1.5));
                        hand_in(ui, lr.inset_xy(6.0, 0.0), &name, rgb(INK), Align::Center);
                        if chosen { ui.fill(Rect::new(lr.x + 8.0, lr.bottom() - 4.0, lr.w - 16.0, 1.5), 0.0, rgba(RED_INK, 0.9)); }
                        if resp.hovered { ui.cursor = Cursor::Pointer; }
                        if resp.clicked { if chosen { play = Some(i); } else { pick = Some(i); } }
                    });
                }
            }
        });
        if let Some(i) = pick { lib.selected.clone_from(&w[i].id); lib.confirm_delete = false; ui.sound("click"); }
        if let Some(i) = play { ui.emit(UiAction::OpenWorld(w[i].id.clone())); }

        // The note about the chosen painting.
        let nr = Rect::new(r.right() - NOTE_W, r.y, NOTE_W, r.h);
        if let Some(x) = sel {
            let foot = note(ui, "world_note", nr, 21, |ui, aw| {
                let th = ui.th;
                let r = ui.alloc(aw, 36.0);
                let field = ui.put(r).text_field("world_rename", &mut lib.rename, "World name", 32, false);
                ui.tooltip("Write a new name and press Return");
                let clean = ws_types::text::clean(&lib.rename, 32);
                if field.submitted && !clean.is_empty() && clean != x.name { ui.emit(UiAction::RenameWorld(x.id.clone(), clean)); ui.sound("click"); }
                world_line(x, &mut lib.buf); fact(ui, "Story", &lib.buf);
                fact(ui, "Mode", x.mode.label());
                lib.buf.clear(); ago(x.now, x.last_played, &mut lib.buf); fact(ui, "Played", &lib.buf);
                lib.buf.clear(); file_size(x.bytes, &mut lib.buf); fact(ui, "Size", &lib.buf);
                if !x.forked_from.is_empty() { let s = safe(&x.forked_from, 48); fact(ui, "Fork of", &s); }
                if !x.truth.is_empty() { heading(ui, "Its strange truth"); let s = safe(&x.truth, 200); hand_par(ui, &s, th.ink1); }
                heading(ui, "Lately");
                if x.history.is_empty() { hand_label(ui, "Nothing has changed here yet.", th.ink3); }
                for line in x.history.iter().take(5) {
                    let s = safe(line, 96);
                    let hgt = hand_h(ui, &s, aw - 14.0).max(20.0);
                    let r = ui.alloc(aw, hgt);
                    ui.fill(Rect::new(r.x, r.y + 11.0, 6.0, 1.5), 0.0, rgba(INK, 0.7));
                    hand_wrap(ui, Rect::new(r.x + 14.0, r.y, r.w - 14.0, r.h), &s, th.ink1, 3);
                }
            });
            if tag(ui, "Play", Rect::new(foot.right() - 110.0, foot.y - 6.0, 110.0, 44.0), Tag::Stamp).clicked { ui.emit(UiAction::OpenWorld(x.id.clone())); }
            if tag(ui, "Fork", Rect::new(foot.x, foot.y, 66.0, 36.0), Tag::Quiet).clicked { ui.emit(UiAction::ForkWorld(x.id.clone())); ui.toast("Forked. The copy keeps the whole history.", ToastKind::Good); }
            ui.tooltip("A copy with the same laws and history, free to go its own way");
            if tag(ui, "Export", Rect::new(foot.x + 66.0, foot.y, 78.0, 36.0), Tag::Quiet).clicked { ui.emit(UiAction::ExportWorld(x.id.clone())); }
            ui.tooltip("One .world file with thumbnail and history. Never contains your AI key.");
        }
        // Under the shelves: where the worlds live, bringing one in, and throwing one out.
        let fy = r.bottom() - 40.0;
        if tag(ui, crate::os_str!("Show in Finder", "Show in Explorer"), Rect::new(r.x, fy, 156.0, 36.0), Tag::Plain).clicked { ui.emit(UiAction::RevealWorlds); }
        if tag(ui, "Import\u{2026}", Rect::new(r.x + 166.0, fy, 110.0, 36.0), Tag::Plain).clicked { go = Some(Screen::Import); }
        if sel.is_some() && tag(ui, "Move to Trash", Rect::new(r.x + gw - 150.0, fy, 150.0, 36.0), Tag::Red).clicked { lib.confirm_delete = true; }
        done = tag(ui, "Back", Rect::new(r.x + 286.0, fy, 90.0, 36.0), Tag::Plain).clicked;
    });
    if let Some(x) = sel {
        let mut title = String::with_capacity(64);
        title.push_str("Move \u{201C}"); title.push_str(&safe(&x.name, 28)); title.push_str("\u{201D} to the Trash?");
        let (mut yes, mut no) = (false, false);
        let m = slip(ui, "confirm_delete_world", &title, lib.confirm_delete && open, |ui| {
            let th = ui.th;
            ui.paragraph("The world and its history leave the shelf. You can put it back from the Trash until you empty it.", TextStyle::Book, th.ink2);
            ui.space(6.0);
            let r = ui.alloc(0.0, 40.0);
            yes = tag(ui, "Move to Trash", Rect::new(r.right() - 150.0, r.y, 150.0, 38.0), Tag::Red).clicked;
            no = tag(ui, "Keep it", Rect::new(r.right() - 150.0 - 100.0, r.y, 90.0, 38.0), Tag::Quiet).clicked;
        });
        if yes { ui.emit(UiAction::DeleteWorld(x.id.clone())); lib.selected.clear(); }
        if yes || no || m.close { lib.confirm_delete = false; }
    }
    if let Some(s) = go { h.open(s); }
    SheetResponse { visible: resp.visible, close: (resp.close && !h.lib.confirm_delete) || done }
}

pub(super) fn import(h: &mut HomeUi, ui: &mut Ui, data: &HomeData, open: bool) -> SheetResponse {
    let (mut go_worlds, mut done) = (false, false);
    let im = &data.import;
    let o = object_rect(ui);
    let r = Rect::new(o.x + (o.w - 560.0) * 0.5, o.y + 8.0, 560.0, o.h - 16.0);
    let resp = ui.overlay("letter", r, Material::None, open, 0.42, |ui, r| {
        // A letter that has just arrived.
        paper(ui, r, 61);
        ui.fill(Rect::new(r.x + 8.0, r.y + r.h * 0.36, r.w - 16.0, 1.0), 0.0, rgba(0x6B5A3A, 0.13));
        on_paper(ui, |ui| {
            let th = ui.th;
            let b = r.inset_xy(40.0, 34.0);
            let fy = b.bottom() - 38.0;
            if im.file.is_empty() {
                ui.text_in(Rect::new(b.x, b.y + 70.0, b.w, 34.0), "A world from someone else", TextStyle::BookTitle, th.ink1, Align::Center);
                ui.text_wrap(Rect::new(b.x + 30.0, b.y + 116.0, b.w - 60.0, 80.0), "Drop a .world file anywhere on the window, or choose one. It is read and checked before anything is kept.", TextStyle::Book, th.ink2, 3);
                ui.icon(Rect::new(b.x + b.w * 0.5 - 18.0, b.y + 214.0, 36.0, 36.0), Icon::Import, th.ink2);
                if tag(ui, "Choose File\u{2026}", Rect::new(b.x + b.w * 0.5 - 92.0, b.y + 276.0, 184.0, 44.0), Tag::Stamp).clicked { ui.emit(UiAction::ImportFile); }
                done = tag(ui, "Not now", Rect::new(b.right() - 100.0, fy, 100.0, 36.0), Tag::Quiet).clicked;
                return;
            }
            ui.area(Rect::new(b.x, b.y, b.w, b.h - 50.0), |ui| {
                let name = safe(&im.file, 64);
                ui.label(&name, TextStyle::BookTitle, th.ink1);
                hand_label(ui, "Treated as a stranger's letter: read, never obeyed.", th.ink2);
                ui.space(6.0);
                // The checks, ticked off in ink as they pass.
                for (step, state, why) in &im.steps {
                    let r = ui.alloc(0.0, 30.0);
                    rule(ui, r.x, r.bottom() - 1.0, r.w);
                    let (icon, color, word) = match state {
                        StepState::Pending => (Icon::Dot, th.ink_off, ""), StepState::Working => (Icon::Dot, th.info, "reading\u{2026}"),
                        StepState::Ok => (Icon::Check, th.good, ""), StepState::Failed => (Icon::Close, th.bad, "failed"),
                    };
                    ui.icon(Rect::new(r.x + 2.0, r.y + 6.0, 18.0, 18.0), icon, color);
                    let s = safe(step, 48);
                    ui.text_in(Rect::new(r.x + 30.0, r.y, 220.0, r.h), &s, TextStyle::Book, if *state == StepState::Pending { th.ink3 } else { th.ink1 }, Align::Left);
                    let s = if why.is_empty() { word.to_string() } else { safe(why, 64) };
                    hand_in(ui, Rect::new(r.x + 250.0, r.y, r.w - 250.0, r.h), &s, if *state == StepState::Failed { th.bad } else { th.ink2 }, Align::Right);
                }
                for wn in im.warnings.iter().take(4) { let s = safe(wn, 96); hand_label(ui, &s, th.warn); }
                ui.space(6.0);
                if im.failed() {
                    ui.paragraph("This one could not be brought in. Nothing was kept.", TextStyle::Book, th.ink1);
                } else if im.done() {
                    match data.worlds.iter().find(|w| w.id == im.world) {
                        Some(w) => {
                            let mut line = String::new(); world_line(w, &mut line);
                            let name = safe(&w.name, 64);
                            let r = ui.alloc(0.0, 96.0);
                            let pic = Rect::new(r.x + 12.0, r.y + 14.0, 124.0, 70.0);
                            frame(ui, pic, 5, 0.0);
                            if w.thumb != 0 { ui.image(pic, w.thumb, 0.0); } else { ui.fill(pic, 0.0, rgb(PAPER_DIM)); }
                            ui.text_in(Rect::new(r.x + 160.0, r.y + 22.0, r.w - 240.0, 26.0), &name, TextStyle::BookEm, th.ink1, Align::Left);
                            hand_in(ui, Rect::new(r.x + 160.0, r.y + 48.0, r.w - 240.0, 22.0), &line, th.ink2, Align::Left);
                            // Passed: sealed in wax.
                            let seal = Rect::new(r.right() - 62.0, r.y + 22.0, 50.0, 50.0);
                            ui.seal(seal.center(), 25.0, rgb(0x8A2B22), 7, 1.0);
                            let cc = seal.center();
                            ui.stroke_path(&Pen::new(InkKind::Carve, 2.2, rgba(0x4E1512, 0.9)).wobble(0.0), &[[cc[0] - 9.0, cc[1] + 1.0], [cc[0] - 3.0, cc[1] + 8.0], [cc[0] + 10.0, cc[1] - 8.0]]);
                        }
                        None => ui.label("Brought in. It is on the shelf.", TextStyle::Book, th.ink1),
                    }
                }
            });
            if (im.failed() || im.done()) && tag(ui, "Another\u{2026}", Rect::new(b.x, fy, 104.0, 36.0), Tag::Quiet).clicked { ui.emit(UiAction::ImportFile); }
            if im.done() {
                if tag(ui, "Play", Rect::new(b.right() - 104.0, fy - 6.0, 104.0, 44.0), Tag::Stamp).clicked { ui.emit(UiAction::OpenWorld(im.world.clone())); }
                if tag(ui, "Play a fork", Rect::new(b.right() - 104.0 - 124.0, fy, 114.0, 36.0), Tag::Plain).clicked { ui.emit(UiAction::ForkWorld(im.world.clone())); }
                ui.tooltip("Keep the world as it arrived and play a copy");
                go_worlds = tag(ui, "Shelf", Rect::new(b.right() - 104.0 - 124.0 - 76.0, fy, 70.0, 36.0), Tag::Quiet).clicked;
            } else {
                done = tag(ui, "Close", Rect::new(b.right() - 100.0, fy, 100.0, 36.0), Tag::Plain).clicked;
            }
        });
    });
    if go_worlds { h.lib.selected.clone_from(&im.world); h.back(); h.open(Screen::MyWorlds); }
    SheetResponse { visible: resp.visible, close: resp.close || done }
}

pub(super) fn creations(h: &mut HomeUi, ui: &mut Ui, data: &HomeData, app: &AppSettings, open: bool) -> SheetResponse {
    let lib = &mut h.lib;
    let mut done = false;
    let cs = &data.creations;
    lib.prep_creations(data);
    let sel = lib.cselected.and_then(|t| cs.iter().find(|c| c.thing == t));
    let r = object_rect(ui);
    let resp = ui.overlay("specimens", r, Material::None, open, 0.46, |ui, r| {
        // The board: undyed cloth stretched in a plain wooden frame.
        let gw = r.w - NOTE_W - 28.0;
        let board = Rect::new(r.x, r.y, gw, r.h);
        ui.stuff(board, Stuff::Wood).radius(2.0).lift(8.0).thick(4.0).seed(41).draw();
        let cloth = board.inset(11.0);
        ui.fill(cloth.inset(-1.5), 1.0, rgba(0x20160C, 0.5));
        ui.stuff(cloth, Stuff::Canvas).seed(43).draw();
        let b = cloth.inset_xy(18.0, 14.0);
        on_paper(ui, |ui| {
            let th = ui.th;
            ui.text(b.x, b.y, "Creations", TextStyle::BookTitle, th.ink1);
            let mut names: [&str; 6] = [""; 6];
            for (i, k) in KINDS.iter().enumerate() { names[i] = k.0; }
            words_row(ui, "kinds", Rect::new(b.x - 8.0, b.y + 40.0, b.w - 230.0, 28.0), &names, &mut lib.kind, TextStyle::BookCaption);
            ui.put(Rect::new(b.right() - 220.0, b.y + 36.0, 220.0, 36.0)).search_field("creation_search", &mut lib.cquery, "Find one");
            let grid = Rect::new(b.x, b.y + 82.0, b.w, b.h - 82.0 - 46.0);
            if cs.is_empty() {
                ui.text_in(Rect::new(grid.x, grid.y + 70.0, grid.w, 30.0), "Nothing pinned yet", TextStyle::BookTitle, th.ink1, Align::Center);
                hand_in(ui, Rect::new(grid.x, grid.y + 106.0, grid.w, 26.0), "Fuse or describe something in a world, then keep it.", th.ink2, Align::Center);
            } else if lib.corder.is_empty() {
                ui.text_in(Rect::new(grid.x, grid.y + 70.0, grid.w, 30.0), "Nothing of that kind", TextStyle::BookTitle, th.ink1, Align::Center);
            }
            let cols = ((grid.w + 14.0) / (132.0 + 14.0)).floor().max(1.0) as usize;
            let cw = ((grid.w - 14.0 * (cols as f32 - 1.0)) / cols as f32).floor();
            let mut pick = None;
            ui.scroll("specimen_grid", grid, |ui| {
                for chunk in lib.corder.chunks(cols) {
                    let rr = ui.alloc(0.0, 158.0);
                    // Rows out of sight take their space and nothing else (500 specimens stay cheap).
                    if rr.bottom() < grid.y - 12.0 || rr.y > grid.bottom() + 12.0 { continue; }
                    for (ci, &i) in chunk.iter().enumerate() {
                        let c = &cs[i];
                        let chosen = Some(c.thing) == lib.cselected;
                        ui.push_id((c.thing.kind as u8, c.thing.key.as_str()), |ui| {
                            let seed = c.thing.key.stable_hash() as u32;
                            // Pinned by hand: each card hangs a little differently.
                            let card = Rect::new(rr.x + ci as f32 * (cw + 14.0) + (h01(seed, 2) - 0.5) * 5.0, rr.y + 8.0 + h01(seed, 4) * 7.0, cw, 138.0);
                            let id = ui.id("card");
                            let resp = ui.interact_r(id, card, 3.0);
                            let lift = ui.spring("lift", if chosen { 1.0 } else if resp.hovered { 0.5 } else { 0.0 }, 0.3, 0.7);
                            let card = card.offset(0.0, -3.0 * lift);
                            // Hanging from one pin, so it turns a little about it.
                            let turn = (h01(seed, 9) - 0.5) * 0.07;
                            ui.with_rot(turn, [card.x + card.w * 0.5, card.y + 7.0], |ui| {
                            scrap(ui, card, seed, 2.0 + 3.0 * lift);
                            specimen(ui, Rect::new(card.x + (card.w - 74.0) * 0.5, card.y + 14.0, 74.0, 74.0), &mut lib.csketch[i], c, seed);
                            let name = safe(&c.name, 48);
                            let nr = Rect::new(card.x + 8.0, card.y + 90.0, card.w - 16.0, 24.0);
                            hand_in(ui, nr, &name, th.ink1, Align::Center);
                            ui.text_in(Rect::new(card.x + 8.0, card.y + 113.0, card.w - 16.0, 18.0), c.thing.kind.label(), TextStyle::BookCaption, th.ink3, Align::Center);
                            if chosen { let w = (hand_w(ui, &name) + 22.0).min(nr.w + 6.0); ink_ring(ui, Rect::new(nr.x + (nr.w - w) * 0.5, nr.y, w, nr.h), RED_INK, 1.0); }
                            pin(ui, card.x + card.w * 0.5, card.y + 7.0);
                            });
                            if resp.hovered { ui.cursor = Cursor::Pointer; }
                            if resp.clicked { pick = Some(c.thing); ui.sound("click"); }
                        });
                    }
                }
                ui.space(8.0);
            });
            if pick.is_some() { lib.cselected = pick; lib.confirm_cdelete = false; }
            done = tag(ui, "Back", Rect::new(b.x, b.bottom() - 36.0, 90.0, 36.0), Tag::Plain).clicked;
        });

        // The label for the chosen specimen.
        let nr = Rect::new(r.right() - NOTE_W, r.y, NOTE_W, r.h);
        if let Some(c) = sel {
            let foot = note(ui, "specimen_note", nr, 33, |ui, aw| {
                let th = ui.th;
                let t = ui.alloc(aw, 108.0);
                let mut slot = None; specimen(ui, Rect::new(t.x + (t.w - 104.0) * 0.5, t.y + 2.0, 104.0, 104.0), &mut slot, c, 7);
                let name = safe(&c.name, 48);
                ui.label(&name, TextStyle::BookTitle, th.ink1);
                lib.buf.clear(); lib.buf.push_str(c.thing.kind.label());
                if !c.origin.is_empty() { lib.buf.push_str(", from "); lib.buf.push_str(&safe(&c.origin, 32)); }
                ui.label(&lib.buf, TextStyle::BookCaption, th.ink3);
                if !c.made_from.is_empty() { let s = safe(&c.made_from, 120); hand_par(ui, &s, th.ink2); }
                if !c.props.is_empty() { heading(ui, "What it is"); ui.prop_bars(&c.props[..c.props.len().min(6)]); }
                if !c.behaviours.is_empty() { heading(ui, "What it does"); for s in c.behaviours.iter().take(3) { let s = safe(s, 160); hand_par(ui, &s, th.ink1); } }
                if !c.limits.is_empty() { heading(ui, "Limits"); for s in c.limits.iter().take(4) { let s = safe(s, 120); hand_par(ui, &s, th.warn); } }
            });
            let bring = Rect::new(foot.right() - 166.0, foot.y - 6.0, 166.0, 44.0);
            on_paper(ui, |ui| {
                if data.in_game { if tag(ui, "Bring into World", bring, Tag::Stamp).clicked { ui.emit(UiAction::BringCreation(c.thing)); } }
                else if data.worlds.is_empty() { ui.disabled("Make a world first", |ui| { tag(ui, "Bring into World", bring, Tag::Stamp); }); }
                else if tag(ui, "Bring into World", bring, Tag::Stamp).clicked {
                    // One world: it can only mean that one. More: ask which.
                    if let [w] = data.worlds.as_slice() { bring_to(ui, c, w); } else { lib.bring = true; }
                }
            });
            if tag(ui, "Export", Rect::new(foot.x - 10.0, foot.y, 62.0, 36.0), Tag::Quiet).clicked { ui.emit(UiAction::ExportCreation(c.thing)); }
            if tag(ui, "Unpin", Rect::new(foot.x + 52.0, foot.y, 54.0, 36.0), Tag::Quiet).clicked { lib.confirm_cdelete = true; }
            ui.tooltip("Remove it from your library");
        }
    });
    if let Some(c) = sel {
        let mut title = String::with_capacity(64);
        title.push_str("Unpin \u{201C}"); title.push_str(&safe(&c.name, 28)); title.push_str("\u{201D} for good?");
        let (mut yes, mut no) = (false, false);
        let m = slip(ui, "confirm_delete_creation", &title, lib.confirm_cdelete && open, |ui| {
            let th = ui.th;
            ui.paragraph("It leaves your library. Worlds that already hold it keep it.", TextStyle::Book, th.ink2);
            ui.space(6.0);
            let r = ui.alloc(0.0, 40.0);
            yes = tag(ui, "Unpin it", Rect::new(r.right() - 120.0, r.y, 120.0, 38.0), Tag::Red).clicked;
            no = tag(ui, "Keep it", Rect::new(r.right() - 120.0 - 100.0, r.y, 90.0, 38.0), Tag::Quiet).clicked;
        });
        if yes { ui.emit(UiAction::DeleteCreation(c.thing)); lib.cselected = None; }
        if yes || no || m.close { lib.confirm_cdelete = false; }
        // Which world gets it: the six played most recently, newest first.
        let mut title = String::with_capacity(64);
        title.push_str("Where should \u{201C}"); title.push_str(&safe(&c.name, 24)); title.push_str("\u{201D} go?");
        let mut to = None;
        let mut order: [usize; 6] = [usize::MAX; 6];
        let mut n = 0;
        for _ in 0..6.min(data.worlds.len()) {
            let best = (0..data.worlds.len()).filter(|i| !order[..n].contains(i)).max_by_key(|&i| (data.worlds[i].id == app.last_world, data.worlds[i].last_played));
            if let Some(i) = best { order[n] = i; n += 1; }
        }
        let mut never = false;
        let m = slip(ui, "bring_where", &title, lib.bring && open, |ui| {
            let th = ui.th;
            for &i in &order[..n] {
                let w = &data.worlds[i];
                let r = ui.alloc(0.0, 34.0);
                let name = safe(&w.name, 32);
                ui.push_id(("to", w.id.as_str()), |ui| {
                    let id = ui.id("w"); let resp = ui.interact_r(id, r, 6.0);
                    hand_in(ui, Rect::new(r.x + 8.0, r.y, r.w * 0.6, r.h), &name, th.ink1, Align::Left);
                    lib.buf.clear(); world_line(w, &mut lib.buf);
                    ui.text_in(Rect::new(r.x + r.w * 0.5, r.y, r.w * 0.5 - 6.0, r.h), &lib.buf, TextStyle::BookCaption, th.ink3, Align::Right);
                    if resp.hovered || resp.focused { ink_ring(ui, r.inset_xy(0.0, 2.0), INK, 0.9); ui.cursor = Cursor::Pointer; } else { rule(ui, r.x + 6.0, r.bottom() - 1.0, r.w - 12.0); }
                    if resp.clicked { to = Some(i); }
                });
            }
            hand_label(ui, "It will be in your pack the next time you play there.", th.ink2);
            let r = ui.alloc(0.0, 38.0);
            never = tag(ui, "Never mind", Rect::new(r.right() - 112.0, r.y, 112.0, 36.0), Tag::Quiet).clicked;
        });
        if let Some(i) = to { bring_to(ui, c, &data.worlds[i]); }
        if to.is_some() || never || m.close { lib.bring = false; }
    }
    SheetResponse { visible: resp.visible, close: (resp.close && !h.lib.confirm_cdelete && !h.lib.bring) || done }
}

fn bring_to(ui: &mut Ui, c: &CreationCard, w: &WorldCard) {
    ui.emit(UiAction::BringCreationTo { thing: c.thing, world: w.id.clone() });
    let mut s = String::from("Waiting for you in "); s.push_str(&safe(&w.name, 28)); s.push('.');
    ui.toast(&s, ToastKind::Good);
}
