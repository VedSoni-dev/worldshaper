//! World History (the one light surface: a two-page book in a serif face) and the map drawn on the same paper.
//! The book answers three things for every change: what, why, and how to undo it.
use crate::draw::*;
use crate::game::{layout, tmp, GameUi, Overlay};
use crate::icons::Icon;
use crate::text::TextStyle;
use crate::widgets::*;
use std::fmt::Write;
use std::hash::Hasher;
use std::sync::Arc;
use ws_types::*;

pub(crate) const HEADER: u32 = u32::MAX;
const CAUSES: [CauseKind; 9] = [CauseKind::Deed, CauseKind::Words, CauseKind::Creation, CauseKind::Neglect, CauseKind::Belief, CauseKind::Magic, CauseKind::Director, CauseKind::Setting, CauseKind::Origin];

pub(crate) fn day_of(tick: u64, s: &WorldSettings) -> u64 { tick / s.ticks_per_day().max(1) + 1 }
fn status_word(s: LawStatus) -> &'static str { match s { LawStatus::Active => "ACTIVE", LawStatus::Locked => "LOCKED", LawStatus::Reverted => "REVERTED", LawStatus::Expired => "FADED" } }
pub(crate) fn dial_sentence(d: &DialMod) -> crate::game::Tmp {
    let l = d.dial.label();
    if matches!(d.dial, Dial::SkyTint | Dial::GrassTint | Dial::WaterTint) { tmp!("The {l} changes.") } else if d.v == 0 { tmp!("There is no more {l}.") } else if d.v > 100 { tmp!("{}{}: {}% of what it was.", l[..1].to_uppercase(), &l[1..], d.v) } else { tmp!("{}{}: {}% of what it was.", l[..1].to_uppercase(), &l[1..], d.v) }
}

impl GameUi {
    pub(crate) fn book(&mut self, ui: &mut Ui, snap: &Snapshot, hud: &HudView) {
        let open = self.overlay == Overlay::History; let r = layout::book(ui.canvas());
        let resp = if ui.valley() { let area = Rect::new(r.x - 12.0, r.y - 12.0, r.w + 112.0, r.h + 24.0); ui.overlay("book", area, Material::None, open, 0.42, |ui, _| ui.with_rot(-0.018, r.center(), |ui| self.v_book_body(ui, r, snap, hud))) }
            else { ui.overlay("book", r, Material::Paper, open, 0.22, |ui, r| self.book_body(ui, r, snap, hud)) };
        if !resp.visible { self.confirm = None; return; }
        if resp.close && self.confirm.is_none() { self.close(); ui.sound("page"); }
        // Revert asks first, and says what else leans on this law.
        let Some(id) = self.confirm else { return };
        let Some(law) = hud.laws.iter().find(|l| l.id == id) else { self.confirm = None; return };
        let deps: Vec<&Law> = hud.laws.iter().filter(|l| l.id != id && l.status != LawStatus::Reverted && l.cause.from.contains(&law.entry)).take(8).collect();
        let (mut cancel, mut go) = (false, false); let title = tmp!("Revert \u{201C}{}\u{201D}?", law.name.chars().take(60).collect::<String>());
        let m = ui.modal("revert", &title, true, |ui| {
            let th = ui.th;
            ui.paragraph("The world turns back what this law changed. It settles over about a day, and the revert is written in the book, so you can restore it.", TextStyle::Body, th.ink2);
            if !deps.is_empty() {
                ui.section("LATER LAWS THAT GREW FROM IT");
                for (i, d) in deps.iter().enumerate() { let mut on = self.also >> i & 1 == 1; ui.push_id(i, |ui| { ui.toggle(&tmp!("Also revert {}", d.name), &mut on); }); if on { self.also |= 1 << i } else { self.also &= !(1 << i) } }
            }
            ui.space(8.0);
            ui.row_rev(36.0, 8.0, |ui| { if ui.button("Revert", ButtonKind::Danger).clicked { go = true; }
            if ui.button("Cancel", ButtonKind::Normal).clicked { cancel = true; } });
        });
        if go {
            ui.emit(UiAction::Command(Command::LawStatus { law: id, status: LawStatus::Reverted }));
            for (i, d) in deps.iter().enumerate() { if self.also >> i & 1 == 1 { ui.emit(UiAction::Command(Command::LawStatus { law: d.id, status: LawStatus::Reverted })); } }
            ui.sound("law");
        }
        if go || cancel || m.close { self.confirm = None; self.also = 0; }
    }

    pub(crate) fn rebuild_rows(&mut self, hud: &HudView) {
        let mut h = rustc_hash::FxHasher::default(); h.write(self.book_search.as_bytes()); h.write_usize(self.book_tab); h.write_usize(hud.laws.len());
        let key = (Arc::as_ptr(&hud.history) as usize, hud.history.len(), self.book_filter, h.finish());
        if key == self.book_key { return; }
        self.book_key = key; self.book_rows.clear();
        let needle = self.book_search.to_lowercase(); let f = self.book_filter;
        let pass = |c: &Cause, title: &str, text: &str| (f == 0 || f >> (c.kind as u64) & 1 == 1) && (needle.is_empty() || title.to_lowercase().contains(&needle) || text.to_lowercase().contains(&needle) || c.line.to_lowercase().contains(&needle));
        match self.book_tab {
            1 => { for (i, l) in hud.laws.iter().enumerate().rev() { if pass(&l.cause, &l.name, &l.text) { self.book_rows.push((1, i as u32)); } } }
            _ => {
                let deeds = self.book_tab == 3; let mut last_day = u64::MAX;
                for (i, e) in hud.history.iter().enumerate().rev() {
                    if deeds && !(e.cause.actor_id == EntityId::PLAYER || e.cause.actor.eq_ignore_ascii_case("you")) { continue; }
                    if !pass(&e.cause, &e.title, &e.text) { continue; }
                    let d = day_of(e.tick, &hud.settings); if d != last_day { last_day = d; self.book_rows.push((HEADER, d as u32)); }
                    self.book_rows.push((0, i as u32));
                }
            }
        }
    }

    fn book_body(&mut self, ui: &mut Ui, r: Rect, snap: &Snapshot, hud: &HudView) {
        let th = ui.th; let _ = snap; let mid = r.x + r.w * 0.5;
        ui.vline(mid, r.y + 16.0, r.h - 32.0, th.hairline);
        let lp = Rect::new(r.x + 28.0, r.y + 22.0, r.w * 0.5 - 52.0, r.h - 44.0); let rp = Rect::new(mid + 26.0, r.y + 22.0, r.w * 0.5 - 54.0, r.h - 44.0);
        ui.text(lp.x, lp.y, "World History", TextStyle::BookTitle, th.ink1);
        if ui.put(Rect::new(r.right() - 36.0, r.y + 8.0, 28.0, 28.0)).icon_button(Icon::Close, "Close").clicked { self.close(); }
        let old_tab = self.book_tab;
        ui.put(Rect::new(lp.x, lp.y + 38.0, lp.w, 36.0)).segmented("", &mut self.book_tab, &["Timeline", "Laws", "Forming", "Your deeds"]);
        if old_tab != self.book_tab { ui.sound("page"); }
        let foot = { let (a, l, rv) = hud.laws.iter().fold((0, 0, 0), |c, x| match x.status { LawStatus::Active => (c.0 + 1, c.1, c.2), LawStatus::Locked => (c.0, c.1 + 1, c.2), LawStatus::Reverted => (c.0, c.1, c.2 + 1), _ => c }); tmp!("Laws: {a} active \u{00B7} {l} locked \u{00B7} {rv} reverted") };
        ui.text(lp.x, lp.bottom() - 16.0, &foot, TextStyle::BookCaption, th.ink2);
        // Export: the whole history as plain text on the clipboard.
        if ui.put(Rect::new(lp.right() - 26.0, lp.bottom() - 22.0, 26.0, 26.0)).icon_button(Icon::Copy, "Copy the history as text").clicked {
            let mut out = String::new();
            for e in hud.history.iter() { let _ = writeln!(out, "Day {} \u{2014} {} ({}). {} {}", day_of(e.tick, &hud.settings), e.title, e.cause.kind.label(), e.text, e.cause.line); }
            ui.copy_text(&out); ui.toast("History copied as text", ToastKind::Good);
        }
        let list = Rect::new(lp.x - 8.0, lp.y + 84.0, lp.w + 16.0, lp.h - 84.0 - 26.0);
        if self.book_tab == 2 { self.forming_pages(ui, list, rp, hud); return; }
        // Search and cause filters.
        ui.put(Rect::new(lp.x, list.y, 150.0, 30.0)).search_field("book-search", &mut self.book_search, "Search");
        for (i, k) in CAUSES.iter().enumerate() {
            let (icon, col) = ui.th.cause_paper(*k); let br = Rect::new(lp.x + 158.0 + i as f32 * 26.0, list.y + 3.0, 24.0, 24.0); let on = self.book_filter >> (*k as u64) & 1 == 1;
            let id = ui.id(k.label()); let resp = ui.interact_r(id, br, 12.0);
            ui.fill(br, 12.0, if on { fade(col, 0.2) } else if resp.hovered { th.fill0 } else { CLEAR }); ui.icon(br.centered(15.0, 15.0), icon, if on || self.book_filter == 0 { col } else { th.ink_off });
            if resp.clicked { self.book_filter ^= 1 << (*k as u64); } ui.tooltip(k.label());
        }
        self.rebuild_rows(hud);
        // What the right page shows: the chosen entry or law, else the newest.
        let (entry, law) = if self.book_tab == 1 {
            let law = hud.laws.iter().find(|l| l.id == self.book_law).or(hud.laws.last());
            (law.and_then(|l| hud.history.iter().rev().find(|e| e.id == l.entry)), law)
        } else {
            let entry = hud.history.iter().rev().find(|e| e.id == self.book_sel).or_else(|| self.book_rows.iter().find(|r| r.0 == 0).map(|r| &hud.history[r.1 as usize]));
            let law = if self.book_law.0 != 0 { hud.laws.iter().find(|l| l.id == self.book_law) } else { entry.and_then(|e| e.law).and_then(|id| hud.laws.iter().find(|l| l.id == id)) };
            (entry, law)
        };
        let (cur_entry, cur_law) = (entry.map(|e| e.id).unwrap_or(EntryId(0)), law.map(|l| l.id).unwrap_or(LawId(0)));
        let lr = Rect::new(list.x, list.y + 40.0, list.w, list.h - 40.0);
        if self.book_rows.is_empty() { ui.text_wrap(Rect::new(lp.x, lr.y + 12.0, lp.w, 0.0), if hud.history.is_empty() { "Nothing has been written yet. The world is as it began." } else { "Nothing matches." }, TextStyle::BookItalic, th.ink2, 3); }
        // Virtual list: only the rows in view are laid out. Day headers are shorter than entries.
        let rows = std::mem::take(&mut self.book_rows); const RH: f32 = 46.0; const HH: f32 = 28.0;
        let off = ui.scroll_offset("book-list");
        ui.scroll("book-list", lr, |ui| {
            let (mut y, mut skipped, mut after, mut started) = (0.0f32, 0.0f32, 0.0f32, false);
            for (kind, ix) in rows.iter() {
                let h = if *kind == HEADER { HH } else { RH };
                if y + h < off - 4.0 { y += h; skipped = y; continue; }
                if y > off + lr.h + 4.0 { after += h; y += h; continue; }
                if !started { ui.space(skipped); started = true; }
                y += h; let row = ui.alloc(0.0, h); ui.space(-8.0);
                if *kind == HEADER { let w = ui.text(row.x + 8.0, row.y + 9.0, &tmp!("DAY {ix}"), TextStyle::Caption, th.ink2); ui.hline(row.x + 16.0 + w, row.y + 16.0, row.w - 24.0 - w, th.hairline); continue; }
                let (title, line, cause, status, sel) = if *kind == 1 { let l = &hud.laws[*ix as usize]; (l.name.as_str(), l.text.as_str(), l.cause.kind, Some(l.status), cur_law == l.id) }
                    else { let e = &hud.history[*ix as usize]; (e.title.as_str(), if e.cause.line.is_empty() { e.text.as_str() } else { e.cause.line.as_str() }, e.cause.kind, e.law.and_then(|id| hud.laws.iter().find(|l| l.id == id)).map(|l| l.status), cur_entry == e.id) };
                let id = ui.id(&tmp!("row{kind}-{ix}")); let resp = ui.interact(id, row.inset_xy(0.0, 1.0));
                ui.fill(row.inset_xy(0.0, 1.0), 8.0, if sel { th.fill_press } else if resp.hovered { th.fill0 } else { CLEAR });
                let (icon, col) = ui.th.cause_paper(cause); ui.fill(Rect::new(row.x + 8.0, row.y + 9.0, 28.0, 28.0), 14.0, fade(col, 0.14)); ui.icon(Rect::new(row.x + 14.0, row.y + 15.0, 16.0, 16.0), icon, col);
                let stamp = status.filter(|s| *s != LawStatus::Active).map(status_word).unwrap_or(""); let sw = if stamp.is_empty() { 0.0 } else { ui.measure(stamp, TextStyle::Caption) + 18.0 };
                ui.text_max(row.x + 46.0, row.y + 3.0, title, TextStyle::BookEm, if status == Some(LawStatus::Reverted) { th.ink3 } else { th.ink1 }, row.w - 58.0 - sw);
                ui.text_max(row.x + 46.0, row.y + 26.0, line, TextStyle::Caption, th.ink2, row.w - 58.0);
                if !stamp.is_empty() { let sr = Rect::new(row.right() - sw - 6.0, row.y + 8.0, sw, 18.0); let hw = ui.hair() * 2.0; ui.stroke(sr, 4.0, th.ink3, hw); ui.text_in(sr, stamp, TextStyle::Caption, th.ink2, Align::Center); }
                if resp.hovered { ui.cursor = Cursor::Pointer; }
                if resp.clicked { ui.sound("page"); if *kind == 1 { let l = &hud.laws[*ix as usize]; self.book_law = l.id; self.book_sel = l.entry; } else { self.book_sel = hud.history[*ix as usize].id; self.book_law = LawId(0); } }
            }
            ui.space(after + 20.0);
        });
        self.book_rows = rows;
        // The list slips under the edge of the page instead of being cut.
        ui.gradient(Rect::new(lr.x, lr.bottom() - 20.0, lr.w, 20.0), 0.0, fade(th.paper, 0.0), th.paper);
        if entry.is_none() && law.is_none() { ui.text_wrap(Rect::new(rp.x, rp.y + 60.0, rp.w, 0.0), "Every change in this world is written here with its cause. Choose an entry to read it.", TextStyle::Book, th.ink2, 4); return; }
        self.entry_page(ui, rp, hud, entry, law);
    }

    fn entry_page(&mut self, ui: &mut Ui, rp: Rect, hud: &HudView, entry: Option<&HistoryEntry>, law: Option<&Law>) {
        let th = ui.th; let cause = law.map(|l| &l.cause).or(entry.map(|e| &e.cause)); let Some(cause) = cause else { return };
        let title = law.map(|l| l.name.as_str()).or(entry.map(|e| e.title.as_str())).unwrap_or(""); let tick = entry.map(|e| e.tick).or(law.map(|l| l.born)).unwrap_or(0);
        let kind = entry.map(|e| e.kind.label()).unwrap_or("Law");
        let buttons = law.is_some(); let page = Rect::new(rp.x, rp.y + 2.0, rp.w, rp.h - if buttons { 48.0 } else { 0.0 });
        let reg = self.reg.clone(); let mut jump = None;
        ui.scroll("entry", page, |ui| {
            ui.label(&tmp!("{} \u{00B7} DAY {}", kind.to_uppercase(), day_of(tick, &hud.settings)), TextStyle::Caption, th.ink2);
            ui.space(-4.0); ui.paragraph(title, TextStyle::BookTitle, th.ink1);
            // Status and the cause mark: glyph, word and colour together.
            let (icon, col) = ui.th.cause_paper(cause.kind); let row = ui.alloc(0.0, 24.0);
            ui.icon(Rect::new(row.x, row.y + 4.0, 16.0, 16.0), icon, col); let w = ui.text(row.x + 22.0, row.y + 3.0, cause.kind.label(), TextStyle::CalloutEm, col);
            if let Some(l) = law { let s = status_word(l.status); let sw = ui.measure(s, TextStyle::Caption) + 18.0 + if l.status == LawStatus::Locked { 16.0 } else { 0.0 }; let sr = Rect::new(row.x + 34.0 + w, row.y + 3.0, sw, 18.0);
                let c = match l.status { LawStatus::Active => th.good, LawStatus::Locked => th.ink1, _ => th.ink3 }; let hw = ui.hair() * 2.0; ui.stroke(sr, 4.0, c, hw);
                if l.status == LawStatus::Locked { ui.icon(Rect::new(sr.x + 6.0, sr.y + 3.0, 12.0, 12.0), Icon::Lock, c); ui.text_in(Rect::new(sr.x + 16.0, sr.y, sr.w - 16.0, sr.h), s, TextStyle::Caption, c, Align::Center); } else { ui.text_in(sr, s, TextStyle::Caption, c, Align::Center); } }
            let text = law.map(|l| l.text.as_str()).filter(|t| !t.is_empty()).or(entry.map(|e| e.text.as_str())).unwrap_or("");
            if !text.is_empty() { ui.space(2.0); ui.paragraph(text, TextStyle::Book, th.ink1); }
            // Because.
            ui.section("BECAUSE");
            if !cause.line.is_empty() { ui.paragraph(&cause.line, TextStyle::Book, th.ink1); }
            if !cause.counts.is_empty() { let row = ui.alloc(0.0, 22.0); let mut x = row.x; for (label, n) in cause.counts.iter().take(4) { let s = tmp!("{n}"); let w = ui.text(x, row.y + 1.0, &s, TextStyle::BookEm, th.ink1); let lw = ui.text_max(x + w + 5.0, row.y + 6.0, label, TextStyle::Caption, th.ink2, (row.right() - x - w - 5.0).max(0.0)); x += w + lw + 18.0; if x > row.right() - 40.0 { break; } } }
            let place = tmp!("{} \u{00B7} at {}, {}, {}", crate::game::cap(if cause.actor.is_empty() { "the world" } else { cause.actor.as_str() }), cause.at.x, cause.at.y, cause.at.z); ui.label(&place, TextStyle::Caption, th.ink2);
            for from in cause.from.iter().take(4) { if let Some(e) = hud.history.iter().rev().find(|e| e.id == *from) { ui.push_id(from.0, |ui| { let row = ui.alloc(0.0, 28.0); let id = ui.id("chain"); let resp = ui.interact(id, row); ui.fill(row, 6.0, if resp.hovered { th.fill0 } else { CLEAR }); ui.icon(Rect::new(row.x + 4.0, row.y + 7.0, 14.0, 14.0), Icon::Undo, th.ink2); ui.text_in(Rect::new(row.x + 24.0, row.y, row.w - 28.0, row.h), &e.title, TextStyle::BookItalic, th.ink1, Align::Left); if resp.hovered { ui.cursor = Cursor::Pointer; }
            if resp.clicked { jump = Some(e.id); } }); ui.space(-6.0); } }
            // What it does.
            if let Some(l) = law && (!l.dials.is_empty() || !l.mods.is_empty() || !l.rules.is_empty()) {
                ui.section("WHAT IT DOES");
                for d in l.dials.iter().take(4) { ui.paragraph(&dial_sentence(d), TextStyle::Book, th.ink1); ui.space(-6.0); }
                for m in l.mods.iter().take(4) { let who = if m.sel.id.is_some() { reg.name(Thing::creature(m.sel.id)).to_lowercase() } else if m.sel.tag.is_some() { format!("everything {}", m.sel.tag) } else { "everything".to_owned() }; let verb = match m.op { Math::Add | Math::Max => "more", Math::Sub | Math::Min => "less", Math::Set => "now" }; ui.paragraph(&tmp!("{} is {} {}.", crate::game::cap(&who), verb, m.prop.name().to_lowercase()), TextStyle::Book, th.ink1); ui.space(-6.0); }
                if !l.rules.is_empty() { ui.paragraph(&tmp!("{} new behaviour{} in the world.", l.rules.len(), if l.rules.len() == 1 { "" } else { "s" }), TextStyle::Book, th.ink1); }
                if let Some(x) = l.expires { ui.label(&tmp!("Fades on day {}", day_of(x, &hud.settings)), TextStyle::Caption, th.ink2); }
            }
            if let Some(b) = entry.and_then(|e| e.believed.as_deref()) && !b.is_empty() { ui.section("WHAT THE VILLAGE SAYS"); ui.paragraph(b, TextStyle::BookItalic, th.ink1); }
            ui.space(12.0);
        });
        ui.gradient(Rect::new(page.x, page.bottom() - 16.0, page.w, 16.0), 0.0, fade(th.paper, 0.0), th.paper);
        if let Some(j) = jump { self.book_sel = j; self.book_law = LawId(0); ui.sound("page"); }
        // How to undo it.
        let Some(l) = law else { return }; let by = rp.bottom() - 36.0; let pinned = self.pinned == Some(l.id);
        let emit = |ui: &mut Ui, s: LawStatus| { ui.emit(UiAction::Command(Command::LawStatus { law: l.id, status: s })); ui.sound("law"); };
        ui.put(Rect::new(rp.x, by, rp.w, 36.0)).row_h(36.0, 8.0, |ui| {
            match l.status {
                LawStatus::Active => { if ui.button_icon("Revert", Icon::Undo, ButtonKind::Primary).clicked { self.confirm = Some(l.id); self.also = 0; }
                if ui.button_icon("Lock", Icon::Lock, ButtonKind::Normal).clicked { emit(ui, LawStatus::Locked); } ui.tooltip("Nothing may change or remove a locked law"); }
                LawStatus::Locked => { if ui.button_icon("Unlock", Icon::Unlock, ButtonKind::Primary).clicked { emit(ui, LawStatus::Active); } ui.disabled("Unlock first", |ui| { ui.button_icon("Revert", Icon::Undo, ButtonKind::Normal); }); }
                LawStatus::Reverted | LawStatus::Expired => { if ui.button_icon("Restore", Icon::Redo, ButtonKind::Primary).clicked { emit(ui, LawStatus::Active); } }
            }
            if l.status != LawStatus::Reverted && l.status != LawStatus::Expired && ui.button_icon(if pinned { "Unpin" } else { "Pin" }, Icon::Pin, ButtonKind::Quiet).clicked { self.pinned = if pinned { None } else { Some(l.id) }; }
        });
    }

    /// Laws that may be coming, with the sign to look for and how near they are.
    fn forming_pages(&mut self, ui: &mut Ui, list: Rect, rp: Rect, hud: &HudView) {
        let th = ui.th;
        if hud.pressures.is_empty() { ui.text_wrap(Rect::new(list.x + 8.0, list.y + 12.0, list.w - 16.0, 0.0), "Nothing is gathering. The world is at rest.", TextStyle::BookItalic, th.ink2, 3); return; }
        self.pressure_sel = self.pressure_sel.min(hud.pressures.len() - 1); let mut sel = self.pressure_sel;
        ui.scroll("forming", list, |ui| { for (i, p) in hud.pressures.iter().enumerate() {
            let row = ui.alloc(0.0, 54.0); ui.space(-6.0); let id = ui.id(&tmp!("p{i}")); let resp = ui.interact(id, row);
            ui.fill(row, 8.0, if sel == i { th.fill_press } else if resp.hovered { th.fill0 } else { CLEAR });
            let (icon, col) = ui.th.cause_paper(p.kind); ui.fill(Rect::new(row.x + 8.0, row.y + 9.0, 28.0, 28.0), 14.0, fade(col, 0.14)); ui.icon(Rect::new(row.x + 14.0, row.y + 15.0, 16.0, 16.0), icon, col);
            ui.text_max(row.x + 46.0, row.y + 4.0, &p.title, TextStyle::BookEm, th.ink1, row.w - 104.0); ui.text_in(Rect::new(row.right() - 54.0, row.y + 8.0, 46.0, 18.0), &tmp!("{}%", p.pct.min(100)), TextStyle::Num, th.ink2, Align::Right);
            ui.meter(p.pct as f32 / 100.0, col, Rect::new(row.x + 46.0, row.y + 36.0, row.w - 58.0, 4.0));
            if resp.clicked { sel = i; ui.sound("page"); }
        } });
        self.pressure_sel = sel; let p = &hud.pressures[sel]; let (icon, col) = ui.th.cause_paper(p.kind);
        ui.area(Rect::new(rp.x, rp.y, rp.w, rp.h), |ui| {
            ui.label("FORMING", TextStyle::Caption, th.ink2); ui.space(-4.0); ui.paragraph(&p.title, TextStyle::BookTitle, th.ink1);
            let row = ui.alloc(0.0, 24.0); ui.icon(Rect::new(row.x, row.y + 4.0, 16.0, 16.0), icon, col); ui.text(row.x + 22.0, row.y + 3.0, p.kind.label(), TextStyle::CalloutEm, col);
            if !p.hint.is_empty() { ui.section("THE SIGN TO WATCH FOR"); ui.paragraph(&p.hint, TextStyle::Book, th.ink1); }
            ui.section("HOW NEAR"); let m = ui.alloc(0.0, 6.0); ui.meter(p.pct as f32 / 100.0, col, m);
            ui.paragraph(if p.pct >= 80 { "Close. It will become a law soon unless something changes." } else if p.pct >= 40 { "Gathering. Keep going and it becomes a law; stop and it fades." } else { "Faint. It may never come to anything." }, TextStyle::BookItalic, th.ink2);
        });
    }

    // ---------- Map ----------
    pub(crate) fn map(&mut self, ui: &mut Ui, snap: &Snapshot, hud: &HudView) {
        if ui.valley() { return self.v_map(ui, snap, hud); }
        let open = self.overlay == Overlay::Map; let r = layout::book(ui.canvas());
        let resp = ui.overlay("map", r, Material::Paper, open, 0.22, |ui, r| {
            let th = ui.th; let m = Rect::new(r.x + 24.0, r.y + 24.0, r.h - 48.0, r.h - 48.0); let side = Rect::new(m.right() + 28.0, r.y + 22.0, r.right() - m.right() - 56.0, r.h - 44.0);
            if ui.put(Rect::new(r.right() - 36.0, r.y + 8.0, 28.0, 28.0)).icon_button(Icon::Close, "Close").clicked { self.close(); }
            let metres = [128.0, 512.0, 2048.0][self.map_zoom.min(2)]; let k = m.w / metres; let p = snap.player.pos; let c = m.center();
            let at = |x: f32, z: f32| [c[0] + (x - p.x) * k, c[1] + (z - p.z) * k];
            let hw = ui.hair(); ui.boxed(m, 10.0, th.fill0, th.hairline, hw);
            ui.clip(m.inset(1.0), |ui| {
                if let Some((img, centre, across)) = self.map_image { let s = across * k; let o = at(centre[0], centre[1]); ui.image(Rect::new(o[0] - s * 0.5, o[1] - s * 0.5, s, s), img, 0.0); }
                // Grid: 32 m columns up close, 128 m regions further out.
                let step = if metres <= 128.0 { 32.0 } else if metres <= 512.0 { 128.0 } else { 512.0 };
                let (x0, z0) = (((p.x - metres * 0.5) / step).floor() * step, ((p.z - metres * 0.5) / step).floor() * step); let n = (metres / step) as i32 + 2;
                for i in 0..n { let a = at(x0 + i as f32 * step, z0 + i as f32 * step); ui.vline(a[0].round(), m.y, m.h, th.hairline); ui.hline(m.x, a[1].round(), m.w, th.hairline); }
                // Where laws hold.
                for l in hud.laws.iter().filter(|l| l.status != LawStatus::Reverted).take(64) {
                    let (_, col) = ui.th.cause_paper(l.cause.kind);
                    match l.scope { LawScope::Sphere { center, r } => { let o = at(center.x as f32, center.z as f32); let rr = (r as f32 * k).max(4.0); let b = Rect::new(o[0] - rr, o[1] - rr, rr * 2.0, rr * 2.0); ui.boxed(b, rr, fade(col, 0.1), fade(col, 0.6), 1.0); }
                        LawScope::Region(reg) => { let (cx, cz) = reg.center(); let o = at(cx as f32 - 64.0, cz as f32 - 64.0); ui.boxed(Rect::new(o[0], o[1], 128.0 * k, 128.0 * k), 4.0, fade(col, 0.1), fade(col, 0.5), 1.0); } LawScope::World => {} }
                }
                // Where things happened.
                for e in hud.history.iter().rev().take(160) { if e.cause.at == BlockPos::default() { continue; } let o = at(e.cause.at.x as f32, e.cause.at.z as f32); if !m.contains(o) { continue; } let (icon, col) = ui.th.cause_paper(e.cause.kind); ui.fill(Rect::new(o[0] - 9.0, o[1] - 9.0, 18.0, 18.0), 9.0, th.paper); ui.icon(Rect::new(o[0] - 7.0, o[1] - 7.0, 14.0, 14.0), icon, col); }
                for e in snap.ents.iter().take(400) { let o = at(e.pos.x, e.pos.z); if !m.contains(o) { continue; } match e.kind { EntKind::Villager => ui.fill(Rect::new(o[0] - 3.0, o[1] - 3.0, 6.0, 6.0), 3.0, th.ink1), EntKind::Creature => ui.fill(Rect::new(o[0] - 1.5, o[1] - 1.5, 3.0, 3.0), 1.5, th.ink3), _ => {} } }
                // You, and where you face.
                let you = rgb(0xB5651D); let (dx, dz) = (self.yaw.sin(), -self.yaw.cos());
                for i in 1..=4 { let s = 2.6 - i as f32 * 0.4; ui.fill(Rect::new(c[0] + dx * i as f32 * 5.0 - s, c[1] + dz * i as f32 * 5.0 - s, s * 2.0, s * 2.0), s, fade(you, 1.0 - i as f32 * 0.18)); }
                ui.fill(Rect::new(c[0] - 6.0, c[1] - 6.0, 12.0, 12.0), 6.0, th.paper); ui.fill(Rect::new(c[0] - 4.5, c[1] - 4.5, 9.0, 9.0), 4.5, you);
            });
            ui.icon(Rect::new(m.right() - 26.0, m.y + 8.0, 16.0, 16.0), Icon::North, th.ink2); ui.text(m.right() - 40.0, m.y + 7.0, "N", TextStyle::Caption, th.ink2);
            let scale = tmp!("{} m", (metres / 4.0) as u32); ui.fill(Rect::new(m.x + 12.0, m.bottom() - 14.0, m.w / 4.0, 2.0), 1.0, th.ink2); ui.text(m.x + 12.0, m.bottom() - 32.0, &scale, TextStyle::Caption, th.ink2);
            ui.area(side, |ui| {
                ui.label("Map", TextStyle::BookTitle, th.ink1);
                ui.label(&tmp!("{} \u{00B7} {}, {}, {}", if hud.biome.is_empty() { "Unknown land" } else { hud.biome.as_str() }, hud.pos.x, hud.pos.y, hud.pos.z), TextStyle::Caption, th.ink2);
                ui.space(6.0); ui.segmented("", &mut self.map_zoom, &["Near", "Far", "Region"]);
                ui.section("ON THE MAP");
                let legend = |ui: &mut Ui, col: Color, big: f32, text: &str| { let row = ui.alloc(0.0, 22.0); ui.fill(Rect::new(row.x + 8.0 - big * 0.5, row.y + 11.0 - big * 0.5, big, big), big * 0.5, col); ui.text(row.x + 24.0, row.y + 2.0, text, TextStyle::Callout, ui.th.ink1); ui.space(-6.0); };
                legend(ui, rgb(0xB5651D), 9.0, "You"); legend(ui, th.ink1, 6.0, "People"); legend(ui, th.ink3, 4.0, "Creatures");
                let row = ui.alloc(0.0, 22.0); let (icon, col) = ui.th.cause_paper(CauseKind::Deed); ui.icon(Rect::new(row.x + 1.0, row.y + 4.0, 14.0, 14.0), icon, col); ui.text(row.x + 24.0, row.y + 2.0, "Where something changed", TextStyle::Callout, th.ink1);
                ui.section("NEAREST CHANGES");
                let mut near: Vec<(f32, &HistoryEntry)> = hud.history.iter().rev().take(400).filter(|e| e.cause.at != BlockPos::default()).map(|e| (((e.cause.at.x as f32 - p.x).powi(2) + (e.cause.at.z as f32 - p.z).powi(2)).sqrt(), e)).collect();
                near.sort_by(|a, b| a.0.total_cmp(&b.0)); let mut go = None;
                if near.is_empty() { ui.paragraph("Nothing has left a mark yet.", TextStyle::BookItalic, th.ink2); }
                for (d, e) in near.iter().take(4) { ui.push_id(e.id.0, |ui| { if ui.list_row("near", Some(ui.th.cause_paper(e.cause.kind).0), &e.title, "", &tmp!("{} m", *d as u32)).clicked { go = Some(e.id); } }); ui.space(-6.0); }
                if let Some(id) = go { self.book_sel = id; self.book_law = LawId(0); self.book_tab = 0; self.overlay = Overlay::History; }
            });
        });
        if resp.close { self.close(); }
    }
}
