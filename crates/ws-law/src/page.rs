//! One page per law. The omen, the law and everything that later happens to it are the same book entry, which grows.
//! Entries keep their id and their place, so anything that points at them (other causes, the Director's cursor) stays right.
use crate::state::*;
use crate::{book, inst, LawState};
use ws_types::*;

impl LawState {
    pub(crate) fn entry_ix(&self, id: EntryId) -> Option<usize> { if id.0 == 0 { None } else { self.history.iter().rposition(|h| h.id == id) } }
    pub(crate) fn day(&self, tick: u64) -> u64 { book::day_of(tick, self.core.day_ticks) }

    /// What the page says: the law as it was enacted, then what happened to it, oldest notes dropped first when the page is full.
    fn page_text(m: &LawMeta) -> String {
        let mut notes: Vec<&str> = m.notes.iter().map(|s| s.as_str()).collect();
        while notes.len() > 1 && m.base.chars().count() + notes.iter().map(|n| n.chars().count() + 1).sum::<usize>() > PAGE_LEN { notes.remove(0); }
        let mut t = m.base.clone();
        for n in notes { if !t.is_empty() { t.push(' '); } t.push_str(n); }
        t
    }

    /// Something happened to law `i`: add a dated line to its page. `fresh` makes a page for a law that has none (only for things
    /// somebody chose to do; a borrowed law wearing off is not worth a page of its own).
    pub(crate) fn page_note(&mut self, i: usize, tick: u64, what: &str, weight: u8, fresh: bool) {
        let day = self.day(tick);
        let (Some(l), Some(m)) = (self.laws.get(i), self.core.meta.get_mut(i)) else { return };
        m.notes.push(text::clean(&format!("Day {day}: {what}"), 200));
        if m.notes.len() > NOTE_CAP { m.notes.remove(0); }
        let text = text::clean(&Self::page_text(m), PAGE_LEN);
        let kind = match l.status { LawStatus::Reverted => EntryKind::Revert, LawStatus::Expired => EntryKind::Death, _ => EntryKind::Law };
        let (id, entry, name, cause, own) = (l.id, l.entry, l.name.clone(), l.cause.clone(), !l.tags.iter().any(|t| t.as_str() == "director"));
        match self.entry_ix(entry) {
            Some(ix) => { let h = &mut self.history[ix]; h.text = text; if own { h.kind = kind; h.weight = weight; } }
            None if fresh => { let e = self.push_entry(tick, kind, name, text, cause, Some(id), weight); self.laws[i].entry = e; }
            None => {}
        }
    }

    /// The text a law's page opens with.
    pub(crate) fn page_base(&self, law: &Law, how: How, grew_from: &str, first_tick: u64, tick: u64, omen: &str, dated: bool) -> String {
        let mut text = match how { How::Turning => "At the first sunset a bell rang once, and this became true. ".to_string(), How::Escalation if !grew_from.is_empty() => format!("{grew_from} grew into this. "), _ => String::new() };
        text.push_str(&law.text);
        if !law.cause.line.is_empty() { text.push_str(" Because "); text.push_str(&inst::lower_first(&law.cause.line)); }
        if dated {
            let (d1, d2) = (self.day(first_tick), self.day(tick));
            // The omen is part of the story when there is room for it.
            let with_omen = format!(" First seen on day {d1} ({}), law since day {d2}.", inst::lower_first(omen));
            if !omen.is_empty() && text.chars().count() + with_omen.chars().count() <= 400 { text.push_str(&with_omen); } else if text.chars().count() <= 400 { text.push_str(&format!(" First seen on day {d1}, law since day {d2}.")); }
        }
        if law.strength < START_STRENGTH && text.chars().count() <= 400 { text.push_str(" It is faint for now. It grows if you keep at it."); }
        text::clean(&text, 440)
    }

    /// A law tagged `director` already has an entry: the one the Director wrote for the event. Find it so the law has a page.
    pub(crate) fn adopt_page(&mut self, law: &Law) -> EntryId {
        let from = self.history.len().saturating_sub(400);
        let hit = self.history[from..].iter().rev().find(|h| h.law.is_none() && !h.cause.line.is_empty() && h.cause.line == law.cause.line && h.kind != EntryKind::Omen).or_else(|| self.history[from..].iter().rev().find(|h| law.cause.from.contains(&h.id)));
        hit.map(|h| h.id).unwrap_or(EntryId(0))
    }
}
