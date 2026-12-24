//! World History in the valley style: a thick book lying open at a slight angle. Leather boards, a page block that grows on
//! the left as history grows, a gutter, cloth ribbons for its parts. Laws are inked in with a small drawing of their subject;
//! forming ones are pencil. The chronicler's notes sit in the margin. Lock = a wax seal pressed on the entry. Revert = the
//! line struck through in red. What the village wrongly believes is scribbled in another hand. Gifts have their own spread.
use crate::draw::*;
use crate::game::{cap, tmp, GameUi, Tmp};
use crate::game_book::{day_of, dial_sentence, HEADER};
use crate::icons::Icon;
use crate::scribe::Typeface;
use crate::sketch::Sketch;
use crate::valley::*;
use crate::widgets::*;
use std::fmt::Write;
use ws_types::*;

const NOTE_INK: u32 = 0x3A3350;
const VILLAGE_INK: u32 = 0x1F3A5F;

/// What the chronicler writes beside an entry: dry, short, and always the real numbers.
fn margin_note(c: &Cause) -> Tmp {
    if let Some((label, n)) = c.counts.first() { return if *n == 0 { tmp!("No {}. None.", label) } else { tmp!("{} {}. I counted.", n, label) }; }
    match c.kind {
        CauseKind::Deed => tmp!("Your doing."), CauseKind::Words => tmp!("You said it. They listened."), CauseKind::Creation => tmp!("You made this. I only write it down."), CauseKind::Neglect => tmp!("Nobody did anything. That was the cause."),
        CauseKind::Belief => tmp!("They believe it. That is enough."), CauseKind::Magic => tmp!("It went wrong. It usually does."), CauseKind::Director => tmp!("Nobody's fault, for once."), CauseKind::Setting => tmp!("You changed the rules. Noted."), CauseKind::Origin => tmp!("It was always so."),
    }
}
pub(crate) fn gift_sketch<'a>(g: Gift, reg: &'a Registry) -> Sketch<'a> {
    match g { Gift::Joining => Sketch::Stone, Gift::Imagining => Sketch::Book, Gift::Kinship => Sketch::of_thing(Thing::creature(Sym::new("wolf")), reg), Gift::Spellcraft => Sketch::Spell, Gift::Raising => Sketch::House,
        Gift::Lightness => Sketch::of_thing(Thing::creature(Sym::new("fenhen")), reg), Gift::Weathering => Sketch::Water, Gift::Voice => Sketch::Person, Gift::Lawspeaking => Sketch::Bell }
}

impl GameUi {
    fn subject<'a>(&self, title: &str, c: &Cause, reg: &'a Registry) -> Sketch<'a> { match c.thing { Some(t) if reg.exists(t) => Sketch::of_thing(t, reg), _ => { let s = Sketch::of_words(title, reg); if matches!(s, Sketch::Unknown) { Sketch::of_words(&c.line, reg) } else { s } } } }

    pub(crate) fn v_book_body(&mut self, ui: &mut Ui, r: Rect, snap: &Snapshot, hud: &HudView) {
        let ink = rgb(INK); let reg = self.reg.clone(); let mid = r.x + r.w * 0.5;
        ui.stuff(r.inset(-9.0), Stuff::Leather).edge(Edge::Stitched).radius(7.0).lift(12.0).thick(5.0).seed(77).draw();
        // Ribbons come out from between the pages on the right.
        // One object, a ribbon for each part of it: the history, the mystery, what people ask, what was met, what was earned.
        let tabs = [("Timeline", 0x8E2F2Au32, 0usize), ("Laws", 0x27365E, 1), ("Forming", 0x6E6A5C, 2), ("Your deeds", 0x7A5A1E, 3), ("Threads", 0x6B2440, 5), ("Errands", 0x2F5E6B, 6), ("Met", 0x55612E, 7), ("Gifts", 0x3F6B4E, 4)];
        for (i, (name, col, tab)) in tabs.iter().enumerate() {
            let on = self.book_tab == *tab; let cy = r.y + 46.0 + i as f32 * 36.0; let id = ui.id(name); let resp = ui.interact_r(id, Rect::new(r.right() - 2.0, cy - 13.0, 86.0, 26.0), 4.0);
            let ext = ui.spring(name, if on { 82.0 } else if resp.hovered { 72.0 } else { 62.0 }, 0.25, 0.8); let l = 40.0 + ext; let cx = r.right() - 40.0 + l * 0.5;
            ui.stuff(Rect::new(cx - 12.0, cy - l * 0.5, 24.0, l), Stuff::Cloth).edge(Edge::Notched).rot(-std::f32::consts::FRAC_PI_2).tint(if on { rgb(*col) } else { mix(rgb(*col), rgb(0x2A1C10), 0.28) }).lift(2.0).seed(i as u32).draw();
            ui.write(r.right() + 10.0, cy - 10.0, name, Typeface::FellSc, 13.5, rgba(CREAM, if on { 1.0 } else { 0.8 }));
            if resp.hovered { ui.cursor = Cursor::Pointer; }
            if resp.clicked && !on { self.book_tab = *tab; self.book_page = 0; self.thread_from = Sym::NONE; ui.sound("page"); }
        }
        // The page blocks: thicker on the left the more has happened.
        let left_n = (1 + hud.history.len() / 5).min(6) as i32;
        for i in (1..=left_n).rev() { let o = i as f32; ui.stuff(Rect::new(r.x + 3.0 - o * 1.5, r.y + 3.0 + o * 1.1, 437.0, r.h - 6.0), Stuff::Paper).radius(2.0).tint(rgb(0xD9CDB4)).seed(20 + i as u32).draw(); }
        for i in (1..=7 - left_n).rev() { let o = i as f32; ui.stuff(Rect::new(mid + o * 1.5, r.y + 3.0 + o * 1.1, 437.0, r.h - 6.0), Stuff::Paper).radius(2.0).tint(rgb(0xD9CDB4)).seed(30 + i as u32).draw(); }
        let lp = Rect::new(r.x + 3.0, r.y + 3.0, 437.0, r.h - 6.0); let rp = Rect::new(mid, r.y + 3.0, 437.0, r.h - 6.0);
        ui.stuff(lp, Stuff::Paper).radius(2.0).seed(5).curl(0.15).lift(1.0).draw(); ui.stuff(rp, Stuff::Paper).radius(2.0).seed(6).curl(0.55).lift(1.0).draw();
        ui.blot(Rect::new(mid - 26.0, r.y - 30.0, 52.0, r.h + 60.0), rgba(0x2A1C10, 0.2), 1.0, 3); ui.blot(Rect::new(mid - 9.0, r.y - 30.0, 18.0, r.h + 60.0), rgba(0x2A1C10, 0.16), 1.0, 4);
        ui.stroke_line(&Pen::ink(0.8).color(rgba(INK, 0.4)).wobble(0.0), [mid, r.y + 5.0], [mid, r.bottom() - 5.0]);
        let l = Rect::new(lp.x + 36.0, lp.y + 24.0, lp.w - 36.0 - 34.0, lp.h - 46.0); let rr = Rect::new(rp.x + 34.0, rp.y + 24.0, rp.w - 34.0 - 36.0, rp.h - 46.0);
        // A page that has just been turned to settles in.
        let turn = ui.presence(&tmp!("turn{}-{}", self.book_tab, self.book_page), true);
        match self.book_tab { 2 => ui.with_alpha(turn, |ui| self.v_forming(ui, l, rr, hud, &reg)), 4 => ui.with_alpha(turn, |ui| self.v_gifts(ui, l, rr, hud, &reg)), 5 => ui.with_alpha(turn, |ui| self.v_threads(ui, l, rr, hud, &reg)), 6 => ui.with_alpha(turn, |ui| self.v_errands(ui, l, rr, hud, &reg)), 7 => ui.with_alpha(turn, |ui| self.v_met(ui, l, rr, hud, &reg)), _ => self.v_list_and_entry(ui, l, rr, lp, snap, hud, &reg, turn) }
        let _ = ink;
        if ui.put(Rect::new(r.right() - 30.0, r.y + 8.0, 24.0, 24.0)).icon_button(Icon::Close, "Close the book").clicked { self.close(); }
    }

    #[allow(clippy::too_many_arguments)]
    fn v_list_and_entry(&mut self, ui: &mut Ui, l: Rect, rr: Rect, lp: Rect, snap: &Snapshot, hud: &HudView, reg: &Registry, turn: f32) {
        let ink = rgb(INK); let ink2 = rgba(INK, 0.72); let ink3 = rgba(INK, 0.5); let red = rgb(RED_INK);
        ui.write(l.x, l.y - 6.0, "World History", Typeface::Fell, 30.0, ink);
        let (act, sealed, struck) = hud.laws.iter().fold((0, 0, 0), |c, x| match x.status { LawStatus::Active => (c.0 + 1, c.1, c.2), LawStatus::Locked => (c.0 + 1, c.1 + 1, c.2), LawStatus::Reverted => (c.0, c.1, c.2 + 1), _ => c });
        let line = if sealed + struck == 0 { tmp!("Day {}. {} law{} stand{}.", snap.sky.day + 1, act, if act == 1 { "" } else { "s" }, if act == 1 { "s" } else { "" }) } else { tmp!("Day {}. {} laws stand, {} sealed, {} struck out.", snap.sky.day + 1, act, sealed, struck) };
        ui.hand(l.x + 2.0, l.y + 31.0, &line, Typeface::Note, 21.0, rgba(NOTE_INK, 0.92), 1.0, 4);
        ui.put(Rect::new(l.right() - 118.0, l.y - 2.0, 118.0, 30.0)).search_field("book-search", &mut self.book_search, "Search");
        let before = self.book_key; self.rebuild_rows(hud); if self.book_key != before { self.book_page = 0; }
        let rows = std::mem::take(&mut self.book_rows); let total = rows.iter().filter(|x| x.0 != HEADER).count(); const PER: usize = 7; let pages = total.div_ceil(PER).max(1); self.book_page = self.book_page.min(pages - 1);
        // What the right page shows.
        let (entry, law) = if self.book_tab == 1 { let law = hud.laws.iter().find(|x| x.id == self.book_law).or(hud.laws.last()); (law.and_then(|x| hud.history.iter().rev().find(|e| e.id == x.entry)), law) } else {
            let entry = hud.history.iter().rev().find(|e| e.id == self.book_sel).or_else(|| rows.iter().find(|x| x.0 == 0).map(|x| &hud.history[x.1 as usize]));
            let law = if self.book_law.0 != 0 { hud.laws.iter().find(|x| x.id == self.book_law) } else { entry.and_then(|e| e.law).and_then(|id| hud.laws.iter().find(|x| x.id == id)) }; (entry, law) };
        let (cur_entry, cur_law) = (entry.map(|e| e.id).unwrap_or(EntryId(0)), law.map(|x| x.id).unwrap_or(LawId(0)));
        if total == 0 { ui.write_wrap(Rect::new(l.x, l.y + 84.0, l.w, 0.0), if hud.history.is_empty() { "Nothing has been written yet. The world is as it began." } else if !self.book_search.trim().is_empty() { "Nothing by that name." } else if self.book_tab == 1 { "No laws yet. Do one thing often enough, or say it to enough people, and the world will make it a rule." } else if self.book_tab == 3 { "Nothing of yours is written yet. It will be." } else { "Nothing here yet." }, Typeface::TextItalic, 17.0, 23.0, ink2, 3, 1.0); }
        let mut last_day = u64::MAX;
        ui.with_alpha(turn, |ui| for (shown, (kind, ix)) in rows.iter().filter(|x| x.0 != HEADER).skip(self.book_page * PER).take(PER).enumerate() {
            let row = Rect::new(l.x - 6.0, l.y + 66.0 + shown as f32 * 53.0, l.w + 12.0, 51.0);
            let (title, sub, cause, status, sel, tick) = if *kind == 1 { let x = &hud.laws[*ix as usize]; (x.name.as_str(), x.text.as_str(), &x.cause, Some(x.status), cur_law == x.id, x.born) }
                else { let e = &hud.history[*ix as usize]; (e.title.as_str(), if e.cause.line.is_empty() { e.text.as_str() } else { e.cause.line.as_str() }, &e.cause, e.law.and_then(|id| hud.laws.iter().find(|x| x.id == id)).map(|x| x.status), cur_entry == e.id, e.tick) };
            let id = ui.id(&tmp!("row{kind}-{ix}")); let resp = ui.interact_r(id, row, 3.0); let hv = ui.hover_t(id, resp.hovered); let seed = ix.wrapping_mul(13) + 7;
            let struck = status == Some(LawStatus::Reverted); let pen = if struck { Pen::ink(1.0).color(ink3) } else { Pen::ink(1.05) };
            ui.sketch(Rect::new(row.x + 4.0, row.y + 3.0, 42.0, 44.0), &self.subject(title, cause, reg), &pen.seed(seed));
            // Omens are sentences: a long title is set smaller before it is cut, and only the day's first row gives way to the date.
            let day = day_of(tick, &hud.settings); let room = row.w - 58.0 - if day != last_day { 56.0 } else { 0.0 }; let full = ui.face_measure(title, Typeface::Fell, 19.5); let size = if full > room { (19.5 * room / full).max(15.0) } else { 19.5 };
            let tw = ui.write_max(row.x + 56.0, row.y + 1.0 + (19.5 - size) * 0.8, title, Typeface::Fell, size, if struck { ink3 } else { ink }, room);
            if struck { let y = row.y + 15.0; ui.stroke_path(&Pen::new(InkKind::Ink, 1.5, red).seed(seed), &[[row.x + 53.0, y + 1.0], [row.x + 56.0 + tw * 0.4, y - 1.0], [row.x + 56.0 + tw * 0.75, y + 1.5], [row.x + 60.0 + tw, y - 0.5]]); }
            ui.write_max(row.x + 56.0, row.y + 27.0, sub, Typeface::TextItalic, 14.5, ink2, row.w - 62.0);
            if day != last_day { last_day = day; ui.write_in(Rect::new(row.right() - 60.0, row.y + 4.0, 56.0, 14.0), &tmp!("Day {day}"), Typeface::FellSc, 12.0, ink3, Align::Right); }
            if status == Some(LawStatus::Locked) { ui.seal([row.right() - 12.0, row.y + 32.0], 7.0, rgb(WAX), seed, 1.0); }
            if sel { ui.stroke_path(&Pen::new(InkKind::Ink, 1.6, red).seed(3), &[[row.x - 12.0, row.y + 12.0], [row.x - 7.0, row.y + 20.0], [row.x + 0.0, row.y + 6.0]]); ui.stroke_path(&Pen::ink(0.9).seed(seed), &[[row.x + 56.0, row.y + 25.5], [row.x + 56.0 + tw * 0.5, row.y + 26.5], [row.x + 56.0 + tw, row.y + 25.0]]); }
            else if hv > 0.05 { ui.stroke_path(&Pen::pencil(1.0).seed(seed).progress(hv), &[[row.x + 56.0, row.y + 25.5], [row.x + 56.0 + tw * 0.5, row.y + 26.5], [row.x + 56.0 + tw, row.y + 25.0]]); }
            if resp.hovered { ui.cursor = Cursor::Pointer; }
            if resp.clicked { ui.sound("page"); if *kind == 1 { let x = &hud.laws[*ix as usize]; self.book_law = x.id; self.book_sel = x.entry; } else { self.book_sel = hud.history[*ix as usize].id; self.book_law = LawId(0); } }
        });
        self.book_rows = rows;
        // Turning pages: the corners, or the wheel.
        let fy = l.bottom() - 16.0; self.page_cool = (self.page_cool - ui.dt()).max(0.0); let wheel = if lp.contains(ui.mouse()) && self.page_cool == 0.0 { ui.input().scroll[1] } else { 0.0 };
        let mut go = 0i32; if pages > 1 {
            ui.write_in(Rect::new(l.x, fy, l.w, 16.0), &tmp!("page {} of {}", self.book_page + 1, pages), Typeface::TextItalic, 13.5, ink3, Align::Center);
            ui.enabled_if(self.book_page > 0, "", |ui| { if ui.put(Rect::new(l.x - 8.0, fy - 6.0, 26.0, 26.0)).icon_button(Icon::ChevronLeft, "Earlier page").clicked { go = -1; } });
            ui.enabled_if(self.book_page + 1 < pages, "", |ui| { if ui.put(Rect::new(l.right() - 18.0, fy - 6.0, 26.0, 26.0)).icon_button(Icon::ChevronRight, "Later page").clicked { go = 1; } });
            if wheel > 0.5 { go = -1; } else if wheel < -0.5 { go = 1; }
        }
        if go != 0 { let p = (self.book_page as i32 + go).clamp(0, pages as i32 - 1) as usize; if p != self.book_page { self.book_page = p; self.page_cool = 0.22; ui.sound("page"); } }
        if ui.put(Rect::new(l.x + 30.0, fy - 6.0, 26.0, 26.0)).icon_button(Icon::Copy, "Copy the history as text").clicked {
            let mut out = String::new(); for e in hud.history.iter() { let _ = writeln!(out, "Day {} \u{2014} {} ({}). {} {}", day_of(e.tick, &hud.settings), e.title, e.cause.kind.label(), e.text, e.cause.line); } ui.copy_text(&out); ui.toast("History copied as text", ToastKind::Good);
        }
        if entry.is_none() && law.is_none() { ui.write_wrap(Rect::new(rr.x, rr.y + 70.0, rr.w, 0.0), "Every change in this world is written here with its cause.", Typeface::TextItalic, 18.0, 25.0, ink2, 4, 1.0); return; }
        self.v_entry(ui, rr, hud, entry, law, reg);
    }

    fn v_entry(&mut self, ui: &mut Ui, rr: Rect, hud: &HudView, entry: Option<&HistoryEntry>, law: Option<&Law>, reg: &Registry) {
        let ink = rgb(INK); let ink2 = rgba(INK, 0.72); let red = rgb(RED_INK);
        let Some(cause) = law.map(|x| &x.cause).or(entry.map(|e| &e.cause)) else { return };
        let title = law.map(|x| x.name.as_str()).or(entry.map(|e| e.title.as_str())).unwrap_or(""); let tick = entry.map(|e| e.tick).or(law.map(|x| x.born)).unwrap_or(0);
        let kind = entry.map(|e| e.kind.label()).unwrap_or("Law"); let status = law.map(|x| x.status); let struck = status == Some(LawStatus::Reverted); let limit = rr.bottom() - if law.is_some() { 50.0 } else { 6.0 };
        let key = law.map(|x| x.id.0).unwrap_or(0);
        ui.write(rr.x, rr.y - 4.0, &tmp!("{} \u{00B7} Day {}", kind, day_of(tick, &hud.settings)), Typeface::FellSc, 13.5, ink2);
        // The drawing of what it is about, top right.
        let pic = Rect::new(rr.right() - 108.0, rr.y - 2.0, 108.0, 100.0); ui.sketch(pic, &self.subject(title, cause, reg), &Pen::ink(1.25).seed(key * 7 + 3).color(if struck { rgba(INK, 0.5) } else { ink }));
        let tw = rr.w - 118.0;
        // an omen is a whole sentence: long titles are set smaller, never cut
        let (size, line) = if ui.face_wrap_height(title, Typeface::Fell, 28.0, 31.0, tw) > 3.0 * 31.0 { (21.0, 24.0) } else { (28.0, 31.0) };
        let th = ui.write_wrap(Rect::new(rr.x, rr.y + 16.0, tw, 0.0), title, Typeface::Fell, size, line, if struck { rgba(INK, 0.55) } else { ink }, 5, 1.0);
        if struck {
            // Struck through in red; the ink has soaked in.
            let p = ui.presence(&tmp!("strike{key}"), true); let lines = (th / line).round() as usize;
            ui.face_lines(title, Typeface::Fell, size, tw); let n = ui.lines.len().min(lines.max(1));
            for i in 0..n { let (a, b) = ui.lines[i]; let w = ui.face_measure(&title[a as usize..b as usize], Typeface::Fell, size); let y = rr.y + 16.0 + i as f32 * line + line * 0.61;
                ui.blot(Rect::new(rr.x - 6.0, y - 7.0, (w + 12.0) * p, 14.0), rgba(RED_INK, 0.13), 0.5, key + i as u32);
                ui.stroke_path(&Pen::new(InkKind::Ink, 2.0, red).seed(key + i as u32).progress(p), &[[rr.x - 4.0, y + 1.0], [rr.x + w * 0.3, y - 1.5], [rr.x + w * 0.65, y + 1.5], [rr.x + w + 5.0, y - 1.0]]); }
            ui.hand(rr.x + 2.0, rr.y + 20.0 + th, "Struck out. The world is turning it back.", Typeface::Note, 20.0, rgba(RED_INK, 0.9), 1.0, key);
        }
        let mut y = rr.y + 22.0 + th + if struck { 26.0 } else { 0.0 };
        let (icon, col) = ui.th.cause_paper(cause.kind); ui.icon(Rect::new(rr.x, y + 2.0, 16.0, 16.0), icon, col); ui.write(rr.x + 22.0, y, cause.kind.label(), Typeface::TextItalic, 15.5, col); y += 26.0;
        y = y.max(rr.y + 104.0);
        let text = law.map(|x| x.text.as_str()).filter(|t| !t.is_empty()).or(entry.map(|e| e.text.as_str())).unwrap_or("");
        // where the page only repeats its cause, the cause is enough
        let text = if cause.line.is_empty() { text } else { text.strip_prefix(cause.line.as_str()).unwrap_or(text).trim_start() };
        if !text.is_empty() { y += ui.write_wrap(Rect::new(rr.x, y, rr.w, 0.0), text, Typeface::Text, 17.5, 23.0, ink, 4, 1.0) + 10.0; }
        if y < limit - 84.0 {
            let w = ui.write(rr.x, y, "Because", Typeface::FellSc, 13.5, ink2); ui.stroke_line(&Pen::ink(0.8).color(rgba(INK, 0.3)).wobble(0.0), [rr.x + w + 8.0, y + 10.0], [rr.x + w + 60.0, y + 10.0]); y += 22.0;
            if !cause.line.is_empty() { y += ui.write_wrap(Rect::new(rr.x, y, rr.w, 0.0), &cause.line, Typeface::Text, 17.5, 23.0, ink, 3, 1.0); }
            // Who and where, then the chronicler's margin under it.
            y += 2.0; ui.write_max(rr.x, y, &tmp!("{}, at {}, {}", cap(if cause.actor.is_empty() { "the world" } else { cause.actor.as_str() }), cause.at.x, cause.at.z), Typeface::TextItalic, 13.5, rgba(INK, 0.62), rr.w); y += 24.0;
            let note = margin_note(cause); let nw = ui.face_measure(&note, Typeface::Note, 22.0); let nx = (rr.right() - nw - 4.0).max(rr.x + 20.0);
            ui.with_rot(-0.035, [nx + nw * 0.5, y + 14.0], |ui| { ui.hand(nx, y + 2.0, &note, Typeface::Note, 22.0, rgba(NOTE_INK, 0.92), 1.0, key + 11); }); y += 40.0;
        }
        let mut jump = None;
        for from in cause.from.iter().take(2) { if y > limit - 26.0 { break; }
        if let Some(e) = hud.history.iter().rev().find(|e| e.id == *from) {
            let row = Rect::new(rr.x, y, rr.w, 22.0); let id = ui.id(&tmp!("from{}", from.0)); let resp = ui.interact_r(id, row, 3.0);
            ui.icon(Rect::new(row.x, row.y + 3.0, 14.0, 14.0), Icon::Undo, ink2); let w = ui.write_max(row.x + 20.0, row.y, &e.title, Typeface::TextItalic, 15.5, ink, row.w - 22.0);
            if resp.hovered { ui.cursor = Cursor::Pointer; ui.stroke_line(&Pen::pencil(1.0), [row.x + 20.0, row.bottom() - 2.0], [row.x + 20.0 + w, row.bottom() - 2.5]); }
            if resp.clicked { jump = Some(e.id); } y += 23.0;
        } }
        if let Some(x) = law && y < limit - 44.0 && (!x.dials.is_empty() || !x.mods.is_empty() || !x.rules.is_empty()) {
            y += 6.0; let w = ui.write(rr.x, y, "What it does", Typeface::FellSc, 13.5, ink2); ui.stroke_line(&Pen::ink(0.8).color(rgba(INK, 0.3)).wobble(0.0), [rr.x + w + 8.0, y + 10.0], [rr.x + w + 60.0, y + 10.0]); y += 22.0;
            for d in x.dials.iter().take(2) { if y > limit - 22.0 { break; } ui.write_max(rr.x, y, &dial_sentence(d), Typeface::Text, 17.0, ink, rr.w); y += 22.0; }
            for m in x.mods.iter().take(3) { if y > limit - 22.0 { break; } let who = if m.sel.id.is_some() { reg.name(Thing::creature(m.sel.id)).to_lowercase() } else if m.sel.tag.is_some() { m.sel.tag.as_str().replace('_', " ") } else { "everything".to_owned() }; let verb = match m.op { Math::Add | Math::Max => "more", Math::Sub | Math::Min => "less", Math::Set => "a new" };
                ui.write_max(rr.x, y, &tmp!("{}: {} {}.", cap(&who), verb, m.prop.name().to_lowercase()), Typeface::Text, 17.0, ink, rr.w); y += 22.0; }
        }
        // What the village says instead, in someone else's hand.
        if let Some(b) = entry.and_then(|e| e.believed.as_deref()) && !b.is_empty() && y < limit - 30.0 {
            y += 8.0; ui.with_rot(0.022, [rr.x + rr.w * 0.5, y + 12.0], |ui| { let h = ui.write_wrap(Rect::new(rr.x + 10.0, y, rr.w - 20.0, 0.0), b, Typeface::Hand, 16.0, 20.0, rgba(VILLAGE_INK, 0.95), 2, 1.0);
                ui.stroke_path(&Pen::new(InkKind::Ink, 1.0, rgba(VILLAGE_INK, 0.8)).seed(key + 5).wobble(1.0), &[[rr.x + 8.0, y + h + 2.0], [rr.x + rr.w * 0.3, y + h + 4.0], [rr.x + rr.w * 0.55, y + h + 1.0], [rr.x + rr.w * 0.7, y + h + 3.5]]); });
        }
        if let Some(j) = jump { self.book_sel = j; self.book_law = LawId(0); ui.sound("page"); }
        // The seal on a locked law.
        if status == Some(LawStatus::Locked) { let p = ui.presence(&tmp!("seal{key}"), true); let c = [pic.x + 12.0, pic.bottom() - 22.0]; ui.seal(c, 21.0 * (1.25 - 0.25 * p), rgb(WAX), key + 2, p); ui.icon(Rect::new(c[0] - 9.0, c[1] - 9.0, 18.0, 18.0), Icon::Lock, rgba(0x4A0F0A, 0.75 * p)); }
        // How to undo it: red ink, or wax.
        let Some(x) = law else { return }; let by = rr.bottom() - 36.0; let pinned = self.pinned == Some(x.id);
        let emit = |ui: &mut Ui, s: LawStatus| { ui.emit(UiAction::Command(Command::LawStatus { law: x.id, status: s })); ui.sound("law"); };
        ui.put(Rect::new(rr.x - 4.0, by, rr.w + 8.0, 36.0)).row_h(36.0, 10.0, |ui| {
            match x.status {
                LawStatus::Active => {
                    if ui.button_icon("Strike out", Icon::Undo, ButtonKind::Danger).clicked { self.confirm = Some(x.id); self.also = 0; }
                    let b = ui.button("    Seal it", ButtonKind::Normal); ui.seal([b.rect.x + 19.0, b.rect.center()[1]], 7.5, rgb(WAX), 9, 0.0); if b.clicked { emit(ui, LawStatus::Locked); }
                    ui.tooltip("Nothing may change or remove a sealed law");
                }
                LawStatus::Locked => { if ui.button_icon("Break the seal", Icon::Unlock, ButtonKind::Normal).clicked { emit(ui, LawStatus::Active); } ui.disabled("Break the seal first", |ui| { ui.button_icon("Strike out", Icon::Undo, ButtonKind::Quiet); }); }
                LawStatus::Reverted | LawStatus::Expired => { if ui.button_icon("Write it back", Icon::Pencil, ButtonKind::Primary).clicked { emit(ui, LawStatus::Active); } }
            }
            if x.status != LawStatus::Reverted && x.status != LawStatus::Expired && ui.button_icon(if pinned { "Unpin" } else { "Pin" }, Icon::Pin, ButtonKind::Quiet).clicked { self.pinned = if pinned { None } else { Some(x.id) }; }
        });
    }

    /// Laws that may be coming: pencil, darker the nearer they are.
    fn v_forming(&mut self, ui: &mut Ui, l: Rect, rr: Rect, hud: &HudView, reg: &Registry) {
        let ink = rgb(INK); let ink2 = rgba(INK, 0.72);
        ui.write(l.x, l.y - 6.0, "Forming", Typeface::Fell, 30.0, ink);
        ui.hand(l.x + 2.0, l.y + 31.0, if hud.pressures.is_empty() { "Nothing is gathering. For now." } else { "Not yet true. In pencil, to be safe." }, Typeface::Note, 21.0, rgba(NOTE_INK, 0.92), 1.0, 6);
        if hud.pressures.is_empty() { return; }
        self.pressure_sel = self.pressure_sel.min(hud.pressures.len() - 1);
        for (i, p) in hud.pressures.iter().enumerate().take(6) {
            let row = Rect::new(l.x - 6.0, l.y + 70.0 + i as f32 * 62.0, l.w + 12.0, 58.0); let id = ui.id(&tmp!("press{i}")); let resp = ui.interact_r(id, row, 3.0); let near = (p.pct as f32 / 100.0).clamp(0.0, 1.0);
            let col = mix(rgba(GRAPHITE, 0.5), rgb(0x34302C), near); let pen = Pen::new(InkKind::Pencil, 1.2 + 0.5 * near, mix(rgba(GRAPHITE, 0.7), rgb(0x2B2826), near)).seed(i as u32 * 5 + 2).progress(0.3 + 0.7 * near);
            ui.sketch(Rect::new(row.x + 4.0, row.y + 4.0, 46.0, 48.0), &Sketch::of_words(&p.title, reg), &pen);
            let tw = ui.write_max(row.x + 60.0, row.y + 2.0, &p.title, Typeface::Fell, 19.5, col, row.w - 64.0); ui.write_max(row.x + 60.0, row.y + 28.0, &p.hint, Typeface::TextItalic, 14.5, mix(rgba(GRAPHITE, 0.55), ink2, near), row.w - 64.0);
            if self.pressure_sel == i { ui.stroke_path(&Pen::new(InkKind::Ink, 1.6, rgb(RED_INK)).seed(3), &[[row.x - 12.0, row.y + 12.0], [row.x - 7.0, row.y + 20.0], [row.x, row.y + 6.0]]); }
            else if resp.hovered { ui.stroke_line(&Pen::pencil(1.0), [row.x + 60.0, row.y + 26.0], [row.x + 60.0 + tw, row.y + 25.5]); }
            if resp.hovered { ui.cursor = Cursor::Pointer; }
            if resp.clicked { self.pressure_sel = i; ui.sound("page"); }
        }
        let p = &hud.pressures[self.pressure_sel]; let near = (p.pct as f32 / 100.0).clamp(0.0, 1.0); let col = mix(rgba(GRAPHITE, 0.6), rgb(0x34302C), near);
        ui.write(rr.x, rr.y - 4.0, "Not yet a law", Typeface::FellSc, 13.5, ink2);
        ui.sketch(Rect::new(rr.x + rr.w * 0.5 - 90.0, rr.y + 96.0, 180.0, 160.0), &Sketch::of_words(&p.title, reg), &Pen::new(InkKind::Pencil, 1.6 + 0.6 * near, col).seed(self.pressure_sel as u32 * 5 + 2).progress(0.25 + 0.75 * near));
        let th = ui.write_wrap(Rect::new(rr.x, rr.y + 16.0, rr.w, 0.0), &p.title, Typeface::Fell, 28.0, 31.0, col, 2, 1.0);
        let (icon, c) = ui.th.cause_paper(p.kind); ui.icon(Rect::new(rr.x, rr.y + 24.0 + th, 16.0, 16.0), icon, c); ui.write(rr.x + 22.0, rr.y + 22.0 + th, p.kind.label(), Typeface::TextItalic, 15.5, c);
        let mut y = rr.y + 276.0; let w = ui.write(rr.x, y, "The sign to watch for", Typeface::FellSc, 13.5, ink2); ui.stroke_line(&Pen::ink(0.8).color(rgba(INK, 0.3)).wobble(0.0), [rr.x + w + 8.0, y + 10.0], [rr.x + w + 60.0, y + 10.0]); y += 22.0;
        y += ui.write_wrap(Rect::new(rr.x, y, rr.w, 0.0), &p.hint, Typeface::Text, 17.5, 23.0, ink, 3, 1.0) + 14.0;
        ui.with_rot(-0.03, [rr.x + 100.0, y + 12.0], |ui| { ui.hand(rr.x + 8.0, y, if p.pct >= 80 { "Soon. Unless something changes." } else if p.pct >= 40 { "Gathering. Stop, and it fades." } else { "Probably nothing. Probably." }, Typeface::Note, 23.0, rgba(NOTE_INK, 0.92), 1.0, 9); });
    }

    /// The Gifts spread: each one earned is an inked plate; the rest are pencil shapes with a hint.
    fn v_gifts(&mut self, ui: &mut Ui, l: Rect, rr: Rect, hud: &HudView, reg: &Registry) {
        let ink = rgb(INK); let ink2 = rgba(INK, 0.72); let all = hud.mode == GameMode::Creative || hud.settings.powers == Powers::Given;
        let earned = hud.gifts.iter().filter(|g| g.level > 0).count();
        ui.write(l.x, l.y - 6.0, "Gifts", Typeface::Fell, 30.0, ink);
        let line = if all { tmp!("All of them, from the start. Lucky.") } else if hud.settings.powers == Powers::None { tmp!("None in this world. Hands only.") } else if earned == 0 { tmp!("None yet. They are not given. They are met.") } else { tmp!("{} so far. The rest are rumours.", earned) };
        ui.hand(l.x + 2.0, l.y + 31.0, &line, Typeface::Note, 21.0, rgba(NOTE_INK, 0.92), 1.0, 12);
        for (i, g) in Gift::ALL.iter().enumerate() {
            let page = if i < 5 { l } else { rr }; let k = if i < 5 { i } else { i - 5 }; let y0 = if i < 5 { page.y + 68.0 } else { page.y + 2.0 };
            let row = Rect::new(page.x, y0 + k as f32 * 76.0, page.w, 70.0); let view = hud.gifts.iter().find(|v| v.gift == *g); let level = if all { 3 } else { view.map(|v| v.level).unwrap_or(0) }; let pct = view.map(|v| v.pct).unwrap_or(0) as f32 / 100.0;
            let plate = Rect::new(row.x, row.y + 2.0, 62.0, 64.0);
            if level > 0 {
                ui.stroke_rect(&Pen::ink(1.0).seed(i as u32 + 40), plate); ui.sketch(plate.inset(5.0), &gift_sketch(*g, reg), &Pen::ink(1.2).seed(i as u32 * 3 + 1));
                let w = ui.write(row.x + 76.0, row.y, g.label(), Typeface::Fell, 21.0, ink);
                for d in 0..3 { let c = [row.x + 88.0 + w + d as f32 * 11.0, row.y + 15.0]; if d < level { ui.stroke_line(&Pen::ink(4.2).wobble(0.0), c, [c[0] + 0.02, c[1]]); } else { ui.stroke_circle(&Pen::ink(0.9).seed(d as u32), c, 2.6); } }
                let can = view.map(|v| v.can.as_str()).filter(|s| !s.is_empty()).unwrap_or(if all { "Everything it can do." } else { "" }); ui.write_wrap(Rect::new(row.x + 76.0, row.y + 26.0, row.w - 80.0, 0.0), can, Typeface::Text, 15.5, 19.0, ink, 2, 1.0);
            } else {
                ui.sketch(plate.inset(5.0), &gift_sketch(*g, reg), &Pen::new(InkKind::Pencil, 1.1, rgba(GRAPHITE, 0.42 + 0.3 * pct)).seed(i as u32 * 3 + 1).progress(0.35 + 0.5 * pct));
                ui.write(row.x + 76.0, row.y, "?", Typeface::Fell, 21.0, rgba(GRAPHITE, 0.55));
                let hint = view.map(|v| v.hint.as_str()).filter(|s| !s.is_empty()).unwrap_or("Nobody has told me how."); ui.write_wrap(Rect::new(row.x + 76.0, row.y + 26.0, row.w - 80.0, 0.0), hint, Typeface::TextItalic, 15.0, 19.0, rgba(GRAPHITE, 0.8), 2, 1.0);
            }
        }
        // Wonder, bottom right.
        let jar = Rect::new(rr.x + 6.0, rr.bottom() - 92.0, 44.0, 64.0); self.wonder_jar(ui, jar, hud.wonder, 1.0, true);
        ui.write(jar.right() + 14.0, jar.y + 6.0, &tmp!("Wonder {}", hud.wonder), Typeface::Fell, 21.0, ink);
        ui.write_wrap(Rect::new(jar.right() + 14.0, jar.y + 32.0, rr.w - 70.0, 0.0), "From the first time you see, make or survive a thing. Never from doing it again.", Typeface::TextItalic, 14.5, 18.0, ink2, 3, 1.0);
    }

    /// A small jar of light: the more wonder, the fuller. `on_paper`: drawn in ink; otherwise for the HUD, over the world.
    pub(crate) fn wonder_jar(&mut self, ui: &mut Ui, r: Rect, wonder: u16, alpha: f32, on_paper: bool) {
        let line = if on_paper { rgb(INK) } else { rgb(CREAM) }; let fill = (wonder as f32 / 60.0).sqrt().clamp(0.06, 1.0);
        ui.with_alpha(alpha, |ui| {
            let (x0, x1, top, bot) = (r.x + r.w * 0.12, r.right() - r.w * 0.12, r.y + r.h * 0.2, r.bottom() - 2.0); let c = [r.center()[0], bot - (bot - top) * (0.2 + 0.5 * fill)];
            let glow = r.w * (0.5 + 0.9 * fill); ui.light(Rect::new(c[0] - glow, c[1] - glow, glow * 2.0, glow * 2.0), rgba(0xFFD98A, if on_paper { 0.35 } else { 0.5 }), 0.98, 4);
            ui.blot(Rect::new(c[0] - r.w * 0.22, c[1] - r.w * 0.22, r.w * 0.44, r.w * 0.44), rgba(0xFFE9B0, 0.95), 0.5, 2);
            for i in 0..(2 + (fill * 5.0) as u32) { let a = i as f32 * 2.4 + ui.time() * 0.5; let rad = r.w * (0.16 + 0.05 * (i % 3) as f32); let p = [c[0] + a.cos() * rad, c[1] + (a * 1.3).sin() * rad * 0.8 + 3.0]; ui.blot(Rect::new(p[0] - 1.6, p[1] - 1.6, 3.2, 3.2), rgba(0xFFF4D0, 0.9), 0.4, i); }
            let pen = Pen::new(InkKind::Ink, 1.3, line).seed(8).wobble(0.3);
            ui.with_text_shadow(|ui| { let _ = ui; });
            ui.stroke_path(&pen, &[[x0 + 4.0, top - 3.0], [x0 + 2.0, top + 4.0], [x0 - 1.0, top + 12.0], [x0, bot - 6.0], [x0 + 6.0, bot], [x1 - 6.0, bot], [x1, bot - 6.0], [x1 + 1.0, top + 12.0], [x1 - 2.0, top + 4.0], [x1 - 4.0, top - 3.0]]);
            ui.stroke_path(&pen, &[[x0 + 1.0, top - 4.0], [c[0], top - 6.0], [x1 - 1.0, top - 4.0]]); ui.stroke_path(&pen, &[[x0 + 2.0, top - 9.0], [c[0], top - 11.0], [x1 - 2.0, top - 9.0]]); ui.stroke_line(&pen, [x0 + 2.0, top - 9.0], [x0 + 1.0, top - 4.0]); ui.stroke_line(&pen, [x1 - 2.0, top - 9.0], [x1 - 1.0, top - 4.0]);
            ui.stroke_path(&Pen::new(InkKind::Ink, 0.9, fade(line, 0.6)).seed(3), &[[x1 - 6.0, top + 14.0], [x1 - 5.0, (top + bot) * 0.5], [x1 - 7.0, bot - 12.0]]);
        });
    }
}
