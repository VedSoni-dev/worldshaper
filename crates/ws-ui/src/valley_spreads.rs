//! Three more spreads of the one book (docs/PEAK.md): Loose Threads (clue cards pinned to the page and tied with red
//! thread), Errands (letters and notes from people) and What You Have Met (drawings that go from faint pencil to full ink
//! the more is known of a creature, a plant or a stone).
use crate::draw::*;
use crate::game::{tmp, GameUi};
use crate::icons::Icon;
use crate::scribe::Typeface;
use crate::sketch::Sketch;
use crate::valley::*;
use crate::widgets::*;
use std::fmt::Write;
use ws_types::*;

const NOTE_INK: u32 = 0x3A3350;
const THREAD: u32 = 0xB3261C;
const PER: usize = 12;
fn h01(i: u32, k: u32) -> f32 { crate::soft::hash2(i as i32, k as i32, 23) }
fn key_seed(k: Sym) -> u32 { use std::hash::{Hash, Hasher}; let mut h = rustc_hash::FxHasher::default(); k.hash(&mut h); h.finish() as u32 }
/// A line a thread revealed travels as a clue with no sketch and the two cards it joins.
fn is_line(c: &ClueView) -> bool { c.sketch.is_none() && c.links.len() == 2 }
/// Where the n-th card of a spread sits: six to a page, a little crooked. Returns the card and its tilt.
fn card_at(slot: usize, seed: u32, l: Rect, rr: Rect) -> (Rect, f32) {
    let (page, top) = if slot < 6 { (l, l.y + 72.0) } else { (rr, rr.y + 4.0) }; let k = slot % 6; let cw = page.w * 0.5;
    let cx = page.x + cw * ((k % 2) as f32 + 0.5) + (h01(seed, 1) - 0.5) * 34.0; let cy = top + (k / 2) as f32 * 116.0 + 54.0 + (h01(seed, 2) - 0.5) * 14.0;
    (Rect::new((cx - 44.0).round(), (cy - 53.0).round(), 100.0, 108.0), (h01(seed, 3) - 0.5) * 0.11)
}
fn pin_of(c: Rect) -> [f32; 2] { [c.center()[0], c.y + 8.0] }
/// Red thread between two pins, hanging a little.
fn thread(ui: &mut Ui, a: [f32; 2], b: [f32; 2], sag: f32, alpha: f32, seed: u32) {
    let d = ((b[0] - a[0]).hypot(b[1] - a[1])).max(1.0); let s = sag * (10.0 + d * 0.08); let pen = Pen::new(InkKind::Thread, 1.7, rgba(THREAD, alpha)).seed(seed).wobble(0.0);
    ui.stroke_path(&pen, &[a, [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5 + s], b]);
}

impl GameUi {
    // ---------- Loose Threads ----------
    pub(crate) fn v_threads(&mut self, ui: &mut Ui, l: Rect, rr: Rect, hud: &HudView, reg: &Registry) {
        let ink = rgb(INK); let ink2 = rgba(INK, 0.72); let note = rgba(NOTE_INK, 0.95);
        let cards = hud.clues.iter().filter(|c| !is_line(c)).count(); let tied: usize = hud.clues.iter().filter(|c| !is_line(c)).map(|c| c.links.len()).sum::<usize>() / 2; let pages = cards.div_ceil(PER).max(1); self.book_page = self.book_page.min(pages - 1);
        ui.write(l.x, l.y - 6.0, "Loose threads", Typeface::Fell, 30.0, ink);
        let line = if cards == 0 { tmp!("Nothing odd yet. Give it time.") } else if tied == 0 { tmp!("{} odd thing{}. None of them tied to another.", cards, if cards == 1 { "" } else { "s" }) } else { tmp!("{} odd things, {} thread{} that hold{}.", cards, tied, if tied == 1 { "" } else { "s" }, if tied == 1 { "s" } else { "" }) };
        ui.hand(l.x + 2.0, l.y + 31.0, &line, Typeface::Note, 21.0, rgba(NOTE_INK, 0.92), 1.0, 12);
        let index_of = |k: Sym| hud.clues.iter().filter(|c| !is_line(c)).position(|c| c.key == k); let first = self.book_page * PER;
        let place = |i: usize, k: Sym| card_at(i - first, key_seed(k), l, rr); let on_page = |i: usize| i >= first && i < first + PER;
        // What the pointer or the keys just did to a card.
        let input = ui.input(); let (pressed, released, mouse) = (input.pressed[0], input.released[0], ui.mouse()); let by_mouse = ui.input_kind() == InputKind::Mouse;
        let mut act: Option<Sym> = None; let mut under: Option<Sym> = None; let mut hovered: Option<Sym> = None;
        for (i, c) in hud.clues.iter().filter(|c| !is_line(c)).enumerate().skip(first).take(PER) {
            let (r, rot) = place(i, c.key); let seed = key_seed(c.key); let id = ui.id(&tmp!("clue{}", c.key.as_str())); let resp = ui.interact_r(id, r, 3.0); let hv = ui.hover_t(id, resp.hovered || self.thread_from == c.key); let sel = self.clue_sel == c.key;
            if r.contains(mouse) { under = Some(c.key); } if resp.hovered || (resp.focused && !by_mouse) { hovered = Some(c.key); }
            if resp.clicked && !by_mouse { act = Some(c.key); }
            ui.with_rot(rot, pin_of(r), |ui| {
                ui.stuff(r.offset(0.0, -2.0 * hv), Stuff::Paper).radius(2.0).lift(2.0 + 3.0 * hv).curl(0.5).tint(mix(rgb(0xEFE6CF), rgb(0xFCF6E6), h01(seed, 5))).seed(seed).draw();
                let p = ui.presence(&tmp!("cluein{}", c.key.as_str()), true);
                ui.sketch(Rect::new(r.x + 24.0, r.y + 15.0 - 2.0 * hv, 52.0, 50.0), &Sketch::of_key(c.sketch, reg), &Pen::ink(1.15).seed(seed).progress(p));
                // The whole title: one line, two, or three small ones.
                let (size, step) = if ui.face_measure(&c.title, Typeface::Fell, 14.0) <= (r.w - 8.0) * 1.8 { (14.0, 15.0) } else { (12.5, 12.0) };
                ui.face_lines(&c.title, Typeface::Fell, size, r.w - 8.0); let lines = std::mem::take(&mut ui.lines); let n = lines.len().min(3); let top = r.y + 85.0 - 2.0 * hv - n as f32 * step * 0.5;
                for (i, (a, b)) in lines.iter().take(n).enumerate() { ui.write_in(Rect::new(r.x + 3.0, top + i as f32 * step, r.w - 6.0, 16.0), c.title[*a as usize..*b as usize].trim(), Typeface::Fell, size, ink, Align::Center); }
                ui.lines = lines;
                if sel { ui.stroke_line(&Pen::new(InkKind::Ink, 1.2, rgb(RED_INK)).seed(seed).wobble(0.4), [r.x + 14.0, r.bottom() - 4.0], [r.right() - 14.0, r.bottom() - 5.0]); }
            });
            ui.vp_pin(pin_of(r)); if resp.hovered { ui.cursor = Cursor::Pointer; }
        }
        if by_mouse { if pressed { act = under; if under.is_none() && (l.contains(mouse) || rr.contains(mouse)) { self.thread_from = Sym::NONE; } } else if released && self.thread_from.is_some() && under.is_some_and(|u| u != self.thread_from) { act = under; } }
        if let Some(k) = act {
            if self.thread_from.is_none() { self.thread_from = k; self.clue_sel = k; ui.sound("click"); }
            else if self.thread_from == k { if pressed { self.thread_from = Sym::NONE; } }
            else { let a = self.thread_from; ui.emit(UiAction::Command(Command::LinkClues { a, b: k })); self.thread_try = (a, k, 0.0); self.thread_from = Sym::NONE; self.clue_sel = k; ui.sound("page"); }
        }
        if self.thread_from.is_some() && ui.key(UiKey::Escape) { self.thread_from = Sym::NONE; }
        // Threads that hold.
        let linked = |a: &ClueView, b: Sym| a.links.contains(&b);
        for (i, c) in hud.clues.iter().filter(|c| !is_line(c)).enumerate().skip(first).take(PER) {
            let pa = pin_of(place(i, c.key).0);
            for other in c.links.iter() { let Some(j) = index_of(*other) else { continue }; let back = hud.clues.iter().find(|x| x.key == *other).is_some_and(|x| linked(x, c.key)); if back && j < i && on_page(j) { continue; }
                if on_page(j) { thread(ui, pa, pin_of(place(j, *other).0), 1.0, 0.95, key_seed(c.key) ^ key_seed(*other)); }
                else { let dir = if j < first { -1.0 } else { 1.0 }; let end = [pa[0] + dir * 46.0, pa[1] + 22.0]; thread(ui, pa, end, 0.6, 0.9, key_seed(c.key)); ui.stroke_line(&Pen::new(InkKind::Thread, 1.2, rgba(THREAD, 0.7)).wobble(0.6), end, [end[0] + dir * 7.0, end[1] + 6.0]); } }
        }
        // What a thread that held made me write is read at the foot of the page, for the card in hand: written across the board it
        // would lie on the other cards.
        // The thread in the hand, and one that was tried.
        if self.thread_from.is_some() && let Some(i) = index_of(self.thread_from).filter(|i| on_page(*i)) {
            let pa = pin_of(place(i, self.thread_from).0); let to = if by_mouse { mouse } else { hovered.and_then(index_of).filter(|j| on_page(*j) && *j != i).map(|j| pin_of(place(j, hovered.unwrap_or(Sym::NONE)).0)).unwrap_or([pa[0] + 30.0, pa[1] + 40.0]) };
            thread(ui, pa, to, 1.3, 0.9, 5); ui.blot(Rect::new(to[0] - 2.0, to[1] - 2.0, 4.0, 4.0), rgb(THREAD), 0.3, 2);
        }
        let (ta, tb, age) = self.thread_try;
        if ta.is_some() {
            let holds = hud.clues.iter().any(|c| (c.key == ta && linked(c, tb)) || (c.key == tb && linked(c, ta)));
            if holds || age > 1.5 { self.thread_try = (Sym::NONE, Sym::NONE, 0.0); }
            else if let (Some(i), Some(j)) = (index_of(ta).filter(|i| on_page(*i)), index_of(tb).filter(|j| on_page(*j))) { let f = ((age - 0.45) / 0.9).clamp(0.0, 1.0); let (a, b) = (pin_of(place(i, ta).0), pin_of(place(j, tb).0));
                // It does not hold: one end lets go and the thread falls.
                let end = [b[0] + (a[0] - b[0]) * f * 0.6, b[1] + f * f * 120.0]; thread(ui, a, end, 1.0 + f * 3.0, 0.9 * (1.0 - f * f), 7); }
        }
        // The card in hand, read out at the foot of the right page.
        let foot = Rect::new(rr.x, rr.y + 366.0, rr.w, rr.h - 366.0); let show = hovered.or(if self.clue_sel.is_some() { Some(self.clue_sel) } else { None }).and_then(|k| hud.clues.iter().find(|c| c.key == k));
        ui.stroke_line(&Pen::pencil(0.9).color(rgba(GRAPHITE, 0.4)).seed(8), [foot.x, foot.y - 6.0], [foot.right(), foot.y - 5.0]);
        if ta.is_some() && age > 0.5 { ui.hand(foot.x, foot.y + 6.0, "That does not hold.", Typeface::Note, 22.0, note, 1.0, 3); }
        else if self.thread_from.is_some() { ui.write_max(foot.x, foot.y, show.map(|c| c.title.as_str()).unwrap_or(""), Typeface::Fell, 19.0, ink, foot.w); ui.hand(foot.x, foot.y + 28.0, "The thread is in your hand. Where does it go?", Typeface::Note, 21.0, note, 1.0, 4); }
        else if let Some(c) = show {
            ui.write_max(foot.x, foot.y, &c.title, Typeface::Fell, 19.0, ink, foot.w);
            // The note in full, set as small as it must be; under it, what its thread says.
            let said = hud.clues.iter().rfind(|x| is_line(x) && x.links.contains(&c.key)).map(|x| if x.text.is_empty() { x.title.as_str() } else { x.text.as_str() }); let room = rr.bottom() - foot.y - 26.0;
            let (mut size, mut step) = (18.0f32, 20.0f32); while size > 12.5 && ui.face_wrap_height(&c.text, Typeface::Note, size, step, foot.w) + said.map_or(0.0, |t| 6.0 + ui.face_wrap_height(t, Typeface::Note, size, step, foot.w - 14.0)) > room { size -= 1.0; step -= 1.1; }
            let h = ui.write_wrap(Rect::new(foot.x, foot.y + 26.0, foot.w, 0.0), &c.text, Typeface::Note, size, step, note, 12, 1.0);
            if let Some(t) = said { let y = foot.y + 32.0 + h; let th = ui.write_wrap(Rect::new(foot.x + 14.0, y, foot.w - 14.0, 0.0), t, Typeface::Note, size, step, rgb(THREAD), 8, 1.0); ui.stroke_line(&Pen::new(InkKind::Thread, 1.6, rgb(THREAD)).wobble(0.0), [foot.x + 4.0, y + 2.0], [foot.x + 4.0, y + th - 2.0]); }
        }
        else if cards > 0 { ui.write_wrap(Rect::new(foot.x, foot.y + 4.0, foot.w, 0.0), "Tie two that belong together: press one, then the other, or drag the thread across. If it holds I will say why.", Typeface::TextItalic, 15.5, 20.0, ink2, 3, 1.0); }
        else { ui.sketch(Rect::new(l.x + l.w * 0.5 - 50.0, l.y + 170.0, 100.0, 96.0), &Sketch::Chair, &Pen::pencil(1.1).color(rgba(GRAPHITE, 0.45)).progress(0.7)); ui.write_wrap(Rect::new(foot.x, foot.y + 4.0, foot.w, 0.0), "When something is wrong in a way you cannot name, I will draw it here.", Typeface::TextItalic, 15.5, 20.0, ink2, 3, 1.0); }
        if pages > 1 { let y = l.bottom() - 26.0; ui.write_in(Rect::new(l.x + 40.0, y, 80.0, 22.0), &tmp!("{} of {}", self.book_page + 1, pages), Typeface::TextItalic, 15.0, ink2, Align::Center);
            ui.enabled_if(self.book_page > 0, "", |ui| { if ui.put(Rect::new(l.x, y - 3.0, 28.0, 28.0)).icon_button(Icon::ChevronLeft, "Earlier cards").clicked { self.book_page -= 1; ui.sound("page"); } });
            ui.enabled_if(self.book_page + 1 < pages, "", |ui| { if ui.put(Rect::new(l.x + 130.0, y - 3.0, 28.0, 28.0)).icon_button(Icon::ChevronRight, "Later cards").clicked { self.book_page += 1; ui.sound("page"); } }); }
    }

    // ---------- Errands ----------
    pub(crate) fn v_errands(&mut self, ui: &mut Ui, l: Rect, rr: Rect, hud: &HudView, reg: &Registry) {
        let ink = rgb(INK); let ink2 = rgba(INK, 0.72); let note = rgba(NOTE_INK, 0.95); let open = hud.quests.iter().filter(|q| !q.done).count();
        ui.write(l.x, l.y - 6.0, "Errands", Typeface::Fell, 30.0, ink);
        let line = if hud.quests.is_empty() { tmp!("Nobody has asked anything of you. Enjoy it.") } else if open == 0 { tmp!("All done. For now.") } else { tmp!("{} open. Nobody is counting but me.", open) };
        ui.hand(l.x + 2.0, l.y + 31.0, &line, Typeface::Note, 21.0, rgba(NOTE_INK, 0.92), 1.0, 12);
        if hud.quests.iter().all(|q| q.key != self.quest_sel) { self.quest_sel = hud.quests.iter().find(|q| !q.done).or(hud.quests.first()).map(|q| q.key).unwrap_or(Sym::NONE); }
        // Letters and notes, laid one on another down the page.
        for (i, q) in hud.quests.iter().take(7).enumerate() {
            let row = Rect::new(l.x - 4.0, l.y + 68.0 + i as f32 * 58.0, l.w + 8.0, 54.0); let seed = key_seed(q.key); let id = ui.id(&tmp!("errand{}", q.key.as_str())); let resp = ui.interact_r(id, row, 3.0); let hv = ui.hover_t(id, resp.hovered); let sel = self.quest_sel == q.key;
            let env = Rect::new(row.x + 6.0, row.y + 7.0, 54.0, 38.0);
            ui.with_rot((h01(seed, 1) - 0.5) * 0.12, env.center(), |ui| {
                ui.stuff(env.offset(0.0, -1.5 * hv), Stuff::Paper).radius(1.5).lift(1.5 + 2.0 * hv).tint(if q.story { rgb(0xE9DCC0) } else { rgb(0xF8F1E0) }).seed(seed).draw();
                // Folded in three, and sealed if it matters to the struck page.
                let pen = Pen::ink(0.8).color(rgba(INK, 0.45)).seed(seed).wobble(0.2); ui.stroke_poly(&pen, &[[env.x + 1.0, env.y + 2.0 - 1.5 * hv], [env.center()[0], env.y + 20.0 - 1.5 * hv], [env.right() - 1.0, env.y + 2.0 - 1.5 * hv]], false);
                if q.story { ui.seal([env.center()[0], env.y + 21.0 - 1.5 * hv], 5.5, rgb(WAX), seed, 0.6); }
            });
            let x = row.x + 74.0; let tw = ui.write_max(x, row.y + 5.0, &q.title, Typeface::Fell, 19.0, if q.done { ink2 } else { ink }, row.w - 104.0);
            if q.done { ui.ink_strike(x, x + tw, row.y + 18.0, 1.0, rgba(INK, 0.6), seed); ui.ink_tick([row.right() - 16.0, row.y + 18.0], 14.0, 1.0, ink, seed); } else if q.pinned { ui.vp_pin([row.right() - 16.0, row.y + 16.0]); }
            let n = q.steps.iter().filter(|s| s.1).count(); let sub = if q.from.is_empty() { tmp!("{} of {} done", n, q.steps.len()) } else if q.steps.is_empty() { tmp!("from {}", q.from) } else { tmp!("from {}, {} of {}", q.from, n, q.steps.len()) };
            ui.write_max(x, row.y + 29.0, &sub, Typeface::TextItalic, 14.5, ink2, row.w - 90.0);
            if sel { ui.ink_tick([row.x - 12.0, row.y + 20.0], 13.0, 1.0, rgb(RED_INK), 3); }
            if resp.hovered { ui.cursor = Cursor::Pointer; } if resp.clicked && !sel { self.quest_sel = q.key; ui.sound("page"); }
        }
        let Some(q) = hud.quests.iter().find(|q| q.key == self.quest_sel) else {
            ui.sketch(Rect::new(rr.x + rr.w * 0.5 - 60.0, rr.y + 120.0, 120.0, 110.0), &Sketch::Page, &Pen::pencil(1.1).color(rgba(GRAPHITE, 0.45)).progress(0.6));
            ui.write_wrap(Rect::new(rr.x + 30.0, rr.y + 250.0, rr.w - 60.0, 0.0), "People will ask things of you, for their own reasons. Their letters end up here.", Typeface::TextItalic, 16.0, 21.0, ink2, 3, 1.0); return; };
        // The letter itself, laid in the book: their words in their hand.
        let seed = key_seed(q.key); let body_h = ui.face_wrap_height(&q.text, Typeface::Hand, 16.5, 22.0, rr.w - 44.0).min(22.0 * 7.0); let letter = Rect::new(rr.x - 2.0, rr.y + 2.0, rr.w + 2.0, 74.0 + body_h + if q.from.is_empty() { 0.0 } else { 26.0 });
        ui.with_rot((h01(seed, 2) - 0.5) * 0.03, letter.center(), |ui| {
            ui.stuff(letter, Stuff::Paper).edge(Edge::Deckle).radius(2.0).lift(3.0).curl(0.4).tint(if q.story { rgb(0xEFE3C8) } else { rgb(0xFBF5E6) }).seed(seed).draw();
            for k in 1..3 { let y = letter.y + letter.h * k as f32 / 3.0; ui.stroke_line(&Pen::pencil(0.8).color(rgba(GRAPHITE, 0.25)).seed(k as u32).wobble(0.2), [letter.x + 4.0, y], [letter.right() - 4.0, y + 1.0]); }
            ui.write_max(letter.x + 20.0, letter.y + 12.0, &q.title, Typeface::Fell, 23.0, ink, letter.w - 80.0);
            let p = ui.presence(&tmp!("letter{}", q.key.as_str()), true); ui.write_wrap(Rect::new(letter.x + 20.0, letter.y + 48.0, letter.w - 44.0, 0.0), &q.text, Typeface::Hand, 16.5, 22.0, rgb(0x2B3550), 7, p);
            if !q.from.is_empty() { let s = tmp!("\u{2014} {}", q.from); let w = ui.face_measure(&s, Typeface::Hand, 17.5); ui.hand(letter.right() - 24.0 - w, letter.bottom() - 34.0, &s, Typeface::Hand, 17.5, rgb(0x2B3550), 1.4, seed); }
            let sk = Sketch::of_words(&q.title, reg); if !matches!(sk, Sketch::Unknown | Sketch::Person) { ui.sketch(Rect::new(letter.right() - 58.0, letter.y + 8.0, 40.0, 38.0), &sk, &Pen::ink(1.0).seed(seed)); }
            if q.story { ui.seal([letter.right() - 22.0, letter.bottom() - 16.0], 12.0, rgb(WAX), seed, 0.8); }
        });
        // What it comes to, ticked as it is done.
        let mut y = letter.bottom() + 16.0; let by = rr.bottom() - 36.0;
        for (i, (what, done)) in q.steps.iter().take(6).enumerate() { if y + 24.0 > by - 26.0 { break; } let c = [rr.x + 9.0, y + 11.0]; ui.ink_box(c, 13.0, rgba(GRAPHITE, 0.7), i as u32);
            let tw = ui.write_max(rr.x + 28.0, y, what, Typeface::Text, 16.5, if *done { ink2 } else { ink }, rr.w - 36.0); if *done { let p = ui.presence(&tmp!("step{}-{i}", q.key.as_str()), true); ui.ink_tick(c, 14.0, p, ink, i as u32); let _ = tw; } y += 25.0; }
        if q.story && y + 22.0 < by - 6.0 { ui.hand(rr.x + 2.0, y + 2.0, "This one is about the struck page.", Typeface::Note, 20.0, note, 1.0, 5); }
        if q.done { ui.hand(rr.x + 2.0, by + 4.0, "Done. I wrote down how.", Typeface::Note, 21.0, note, 1.0, 6); return; }
        ui.put(Rect::new(rr.x - 4.0, by, rr.w + 8.0, 36.0)).row_h(36.0, 10.0, |ui| {
            if ui.button_icon(if q.pinned { "Unpin" } else { "Pin it" }, Icon::Pin, ButtonKind::Normal).clicked { ui.emit(UiAction::Command(Command::PinQuest(q.key))); ui.sound("click"); }
            if q.at.is_some() && ui.button("On the map", ButtonKind::Quiet).clicked { self.overlay = crate::game::Overlay::Map; }
            if ui.button("Let it go", ButtonKind::Quiet).clicked { ui.emit(UiAction::Command(Command::DropQuest(q.key))); ui.sound("page"); }
        });
    }

    // ---------- What you have met ----------
    fn met_kind(t: Thing, reg: &Registry) -> usize {
        match t.kind { ThingKind::Creature => 0,
            ThingKind::Block => if reg.block_by_key(t.key).is_some_and(|d| d.tags.iter().any(|g| matches!(g.as_str(), "trunk" | "leaf" | "sapling" | "plant" | "crop" | "flower" | "grass" | "fungus" | "herb" | "vine"))) { 1 } else { 2 },
            ThingKind::Item => if reg.item(t.key).is_some_and(|d| matches!(d.role, ItemRole::Seed | ItemRole::Food)) { 1 } else { 3 }, _ => 3 }
    }
    /// 0..1: how much of a thing has been learned. Meeting it is an outline; carrying it, making it and what the book says of it fill it in.
    pub(crate) fn knowledge(&self, t: Thing, hud: &HudView) -> f32 {
        let told = hud.history.iter().rev().take(600).filter(|e| e.cause.thing == Some(t)).take(3).count() as f32; let held = hud.slots.iter().any(|s| !s.is_empty() && s.thing == t);
        (0.3 + told * 0.16 + if held { 0.24 } else { 0.0 } + if self.is_made(t) || hud.creations.contains(&t) { 0.4 } else { 0.0 }).min(1.0)
    }
    /// A drawing as far as it is known: the whole of it faint, and as much inked over as has been learned.
    fn known_sketch(ui: &mut Ui, r: Rect, sk: &Sketch, k: f32, seed: u32, w: f32) {
        if k < 0.98 { ui.sketch(r, sk, &Pen::pencil(w).seed(seed).color(rgba(GRAPHITE, 0.4 + 0.2 * k))); }
        if k > 0.34 { ui.sketch(r, sk, &Pen::ink(w * 1.05).seed(seed).progress(((k - 0.3) / 0.7).clamp(0.0, 1.0))); }
    }
    pub(crate) fn v_met(&mut self, ui: &mut Ui, l: Rect, rr: Rect, hud: &HudView, reg: &Registry) {
        let ink = rgb(INK); let ink2 = rgba(INK, 0.72); let note = rgba(NOTE_INK, 0.95); const GRID: usize = 16;
        ui.write(l.x, l.y - 6.0, "What you have met", Typeface::Fell, 30.0, ink);
        let kind = self.met_kind_sel.min(3); let count = hud.met.iter().filter(|t| reg.exists(**t) && Self::met_kind(**t, reg) == kind).count();
        let line = match (kind, count) { (_, 0) => tmp!("None of those yet. Go outside."), (0, n) => tmp!("{} of {} beasts. The rest keep away.", n, reg.species.len().max(n)), (1, n) => tmp!("{} growing things. I pressed none of them.", n), (2, n) => tmp!("{} kinds of ground. All of it underfoot.", n), (_, n) => tmp!("{} things that are neither.", n) };
        ui.hand(l.x + 2.0, l.y + 31.0, &line, Typeface::Note, 21.0, rgba(NOTE_INK, 0.92), 1.0, 12);
        let mut k = kind; if ui.put(Rect::new(l.x - 6.0, l.y + 58.0, l.w + 8.0, 32.0)).segmented("", &mut k, &["Beasts", "Growing", "Stones", "Things"]).changed { self.met_kind_sel = k; self.book_page = 0; self.met_sel = None; }
        let pages = count.div_ceil(GRID).max(1); self.book_page = self.book_page.min(pages - 1);
        if self.met_sel.is_none_or(|t| Self::met_kind(t, reg) != kind || !hud.met.contains(&t)) { self.met_sel = hud.met.iter().copied().find(|t| reg.exists(*t) && Self::met_kind(*t, reg) == kind); }
        for (i, t) in hud.met.iter().copied().filter(|t| reg.exists(*t) && Self::met_kind(*t, reg) == kind).skip(self.book_page * GRID).take(GRID).enumerate() {
            let cell = Rect::new(l.x + (i % 4) as f32 * (l.w / 4.0), l.y + 100.0 + (i / 4) as f32 * 86.0, l.w / 4.0 - 4.0, 82.0); let seed = key_seed(t.key); let id = ui.id(&tmp!("met{}{}", t.kind as u8, t.key.as_str())); let resp = ui.interact_r(id, cell, 3.0); let hv = ui.hover_t(id, resp.hovered); let sel = self.met_sel == Some(t);
            let kn = self.knowledge(t, hud); Self::known_sketch(ui, Rect::new(cell.center()[0] - 27.0, cell.y + 2.0 - 2.0 * hv, 54.0, 52.0), &Sketch::of_thing(t, reg), kn, seed, 1.0);
            ui.write_in(Rect::new(cell.x, cell.y + 56.0, cell.w, 18.0), reg.name(t), Typeface::Fell, 13.5, if kn > 0.45 { ink } else { rgba(GRAPHITE, 0.8) }, Align::Center);
            if sel { ui.stroke_line(&Pen::new(InkKind::Ink, 1.2, rgb(RED_INK)).seed(seed).wobble(0.4), [cell.x + 12.0, cell.bottom() - 5.0], [cell.right() - 12.0, cell.bottom() - 6.0]); }
            if resp.hovered { ui.cursor = Cursor::Pointer; } if resp.clicked && !sel { self.met_sel = Some(t); ui.sound("page"); }
        }
        if pages > 1 { let y = l.bottom() - 26.0; ui.write_in(Rect::new(l.x + 40.0, y, 80.0, 22.0), &tmp!("{} of {}", self.book_page + 1, pages), Typeface::TextItalic, 15.0, ink2, Align::Center);
            ui.enabled_if(self.book_page > 0, "", |ui| { if ui.put(Rect::new(l.x, y - 3.0, 28.0, 28.0)).icon_button(Icon::ChevronLeft, "Earlier").clicked { self.book_page -= 1; ui.sound("page"); } });
            ui.enabled_if(self.book_page + 1 < pages, "", |ui| { if ui.put(Rect::new(l.x + 130.0, y - 3.0, 28.0, 28.0)).icon_button(Icon::ChevronRight, "Later").clicked { self.book_page += 1; ui.sound("page"); } }); }
        // The one being looked at, as large as the page allows.
        let Some(t) = self.met_sel else { ui.sketch(Rect::new(rr.x + rr.w * 0.5 - 60.0, rr.y + 120.0, 120.0, 110.0), &Sketch::Eye, &Pen::pencil(1.1).color(rgba(GRAPHITE, 0.45)).progress(0.7)); ui.write_wrap(Rect::new(rr.x + 30.0, rr.y + 250.0, rr.w - 60.0, 0.0), "I draw what you have seen. The more you learn of a thing, the more of it I ink in.", Typeface::TextItalic, 16.0, 21.0, ink2, 3, 1.0); return; };
        let kn = self.knowledge(t, hud); let seed = key_seed(t.key); let grow = ui.spring("met-kn", kn, 0.6, 1.0).clamp(0.0, 1.0);
        Self::known_sketch(ui, Rect::new(rr.x + rr.w * 0.5 - 100.0, rr.y - 4.0, 200.0, 176.0), &Sketch::of_thing(t, reg), grow, seed, 1.5);
        let mut y = rr.y + 180.0; let w = ui.write_max(rr.x, y, reg.name(t), Typeface::Fell, 27.0, ink, rr.w - 90.0);
        let how = if kn < 0.45 { "glimpsed" } else if kn < 0.75 { "known a little" } else { "known well" }; ui.write(rr.x + w + 12.0, y + 9.0, how, Typeface::TextItalic, 15.5, ink2); y += 38.0;
        let lore = self.lore(t);
        if kn >= 0.55 && !lore.is_empty() { y += ui.write_wrap(Rect::new(rr.x, y, rr.w, 0.0), lore, Typeface::TextItalic, 15.5, 20.0, ink2, 3, 1.0) + 8.0; }
        else { y += ui.write_wrap(Rect::new(rr.x, y, rr.w, 0.0), if kn < 0.45 { "I have only the outline. Go and look again." } else { "Half a drawing. Carry one, or watch what it does." }, Typeface::Note, 20.0, 22.0, note, 2, 1.0) + 8.0; }
        // What it is like: one line for every part of it that has been learned.
        let n = ((kn * 5.0).round() as usize).min(5); let props = reg.props(t).top(n); let by = rr.bottom() - 36.0;
        if !props.is_empty() && y + 22.0 * props.len() as f32 <= by - 4.0 { ui.area_gap(Rect::new(rr.x, y, rr.w.min(330.0), 24.0 * props.len() as f32), 0.0, |ui| ui.prop_bars(&props)); y += 24.0 * props.len() as f32 + 4.0; }
        if n < 5 && y + 20.0 <= by - 4.0 { ui.write(rr.x + 2.0, y, &tmp!("{} more thing{} about it I do not know.", 5 - n, if n == 4 { "" } else { "s" }), Typeface::TextItalic, 14.5, rgba(GRAPHITE, 0.85)); y += 24.0; }
        // Where the book speaks of it.
        let mut go = None;
        for e in hud.history.iter().rev().take(600).filter(|e| e.cause.thing == Some(t)).take(2) { if y + 24.0 > by - 4.0 { break; } let row = Rect::new(rr.x - 4.0, y, rr.w + 4.0, 24.0); let id = ui.id(&tmp!("told{}", e.id.0)); let resp = ui.interact_r(id, row, 3.0); let hv = ui.hover_t(id, resp.hovered);
            ui.icon(Rect::new(row.x + 4.0, row.y + 4.0, 15.0, 15.0), Icon::Book, ink2); ui.write_max(row.x + 26.0, row.y + 1.0, &e.title, Typeface::Text, 16.0, ink, row.w - 30.0); if hv > 0.02 { ui.stroke_line(&Pen::ink(1.0).color(rgba(INK, hv)).wobble(0.4).seed(e.id.0 as u32), [row.x + 26.0, row.bottom() - 2.0], [row.right() - 6.0, row.bottom() - 2.0]); }
            if resp.hovered { ui.cursor = Cursor::Pointer; } if resp.clicked { go = Some(e.id); } y += 25.0; }
        if let Some(id) = go { self.book_sel = id; self.book_law = LawId(0); self.book_tab = 0; self.book_page = 0; }
        if matches!(t.kind, ThingKind::Item | ThingKind::Block) { let pinned = self.guide.pinned() == Some(t);
            if ui.put(Rect::new(rr.x, by, 180.0, 36.0)).button_icon(if pinned { "Stop looking for it" } else { "How do I get one?" }, Icon::Pin, ButtonKind::Normal).clicked { self.guide.pin(if pinned { None } else { Some(t) }); if !pinned { ui.toast("Pinned under your compass", ToastKind::Good); } } }
    }
}
