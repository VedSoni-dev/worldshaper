//! The Nine Leaves as things that can be held, lost, hidden and given away. One of each exists. ws-sim says where each one is
//! (`set_page`), this file remembers and minds. A page nobody can find any more washes up where lost things go.
use super::{defs::*, Story};
use serde::{Deserialize, Serialize};
use ws_types::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Where { /** in the crate it was found in, or on its way into your hands */ #[default] Out, Pack, Ground, Crate, /** carried off by an animal */ Beast(Sym), With(EntityId, Sym), /** on its tray in front of the great book */ Tray, Lost }
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Page { pub leaf: Sym, pub place: Where, pub at: BlockPos, pub since: u64, /** its giver has been heard from */ pub told: bool }

/// "leaf_heat" -> the item "page_heat", and back.
pub fn page_of(leaf: Sym) -> Sym { leaf.as_str().strip_prefix("leaf_").and_then(|s| Sym::try_new(&format!("page_{s}"))).unwrap_or_default() }
pub fn leaf_of(item: Sym) -> Option<Sym> { let k = Sym::try_new(&format!("leaf_{}", item.as_str().strip_prefix("page_")?))?; story_lib().clue(k).filter(|c| c.leaf.is_some()).map(|c| c.key) }

impl Story {
    pub fn page(&self, leaf: Sym) -> Option<&Page> { self.pages.iter().find(|p| p.leaf == leaf) }
    /// The first time a page leaves its box or a pair of hands: from now on it is somewhere. False when it already is.
    pub fn issue(&mut self, leaf: Sym, at: BlockPos, tick: u64) -> bool { if self.page(leaf).is_some() || leaf_of(page_of(leaf)).is_none() { return false; } self.pages.push(Page { leaf, at, since: tick, ..Default::default() }); true }
    /// ws-sim has looked: this is where it is now.
    pub fn set_page(&mut self, w: &dyn WorldRead, leaf: Sym, place: Where, at: BlockPos) {
        let tick = w.tick(); let seed = w.seed(); let Some(i) = self.pages.iter().position(|p| p.leaf == leaf) else { return };
        let was = self.pages[i].place; self.pages[i].at = at; if was == place { return; }
        // a page still in the crate it was found in has not been lost by anybody
        if was == Where::Out && matches!(place, Where::Lost | Where::Crate) { return; }
        self.pages[i].place = place; self.pages[i].since = tick; self.pages[i].told = false; self.sig += 1;
        if place == Where::Pack && !self.knows(leaf) { self.pending.push(leaf); return; }
        if !self.has(leaf) { return; }
        let n = story_lib().clue(leaf).and_then(|c| c.leaf.as_ref()).map(|l| l.n).unwrap_or(0); let title = format!("Leaf {n}"); let spot = crate::echo::place_name(w, at);
        let pool = match place { Where::Pack => "page_back", Where::Ground => "page_down", Where::Crate => "page_hidden", Where::Beast(_) => "page_beast", Where::Lost => "page_lost", _ => return };
        let mut l = self.voice(pool, seed).replace("{place}", &spot); if let Where::Beast(k) = place { l = l.replace("{beast}", &w.registry().species(k).map(|d| d.name.to_lowercase()).unwrap_or_else(|| "something".into())); }
        self.say(&title, &l);
    }
    /// The player put a page into somebody's hands.
    pub(super) fn give_page(&mut self, w: &dyn WorldRead, item: Sym, to: EntityId, who: Sym, ops: &mut Vec<Op>) {
        let Some(leaf) = leaf_of(item) else { return }; let Some(p) = self.pages.iter_mut().find(|p| p.leaf == leaf) else { return }; let at = w.entity(to).map(|e| BlockPos::from_vec(e.pos)).unwrap_or_default();
        *p = Page { leaf, place: Where::With(to, who), at, since: w.tick(), told: false }; self.sig += 1;
        let Some(l) = story_lib().clue(leaf).and_then(|c| c.leaf.as_ref()) else { return };
        // the one who says it was never so is handed the proof
        let text = if l.denier == who { l.denial.clone() } else { self.voice("page_given", w.seed()) };
        ops.push(Op::Speech { who: to, text: text.clone(), mood: Mood::Awe, reply: true }); self.out.talk.push((to, text)); if l.denier == who { self.denied |= 1 << l.n; }
    }
    /// Asked for it back.
    pub(super) fn ask_back(&mut self, w: &dyn WorldRead, to: EntityId, words: &str, ops: &mut Vec<Op>) {
        if !super::has_words(words, &["back".into(), "page".into(), "leaf".into()]) { return; } let Some(p) = self.pages.iter().find(|p| matches!(p.place, Where::With(id, _) if id == to)).copied() else { return };
        ops.push(Op::GiveItem { to: EntityId::PLAYER, thing: Thing::item(page_of(p.leaf)), count: 1 }); let text = self.voice("page_returned", w.seed());
        ops.push(Op::Speech { who: to, text: text.clone(), mood: Mood::Content, reply: true }); self.out.talk.push((to, text)); if let Some(x) = self.pages.iter_mut().find(|x| x.leaf == p.leaf) { x.place = Where::Out; x.since = w.tick(); }
    }
    /// A holder who dies drops it; one who has had it a day has done something with it.
    pub(super) fn mind_pages(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let day = w.settings().ticks_per_day().max(1); let tick = w.tick();
        for i in 0..self.pages.len() {
            let p = self.pages[i]; let Where::With(_, who) = p.place else { continue }; if p.told || tick < p.since + day { continue; }
            self.pages[i].told = true; let Some(l) = story_lib().clue(p.leaf).and_then(|c| c.leaf.as_ref()).filter(|l| !l.given.is_empty()) else { continue };
            let name = self.name_of(who); let text = super::once(l.given.replace("{who}", &name), &name); let title = format!("Leaf {} in other hands", l.n);
            self.say(&title, &text); ops.push(Op::Record(Box::new(HistoryEntry { tick, kind: EntryKind::Discovery, title, text, cause: self.cause(&format!("You gave a torn page to {name}."), p.at), weight: 45, ..Default::default() })));
        }
    }
    pub(super) fn drop_from_the_dead(&mut self, who: EntityId, at: BlockPos, ops: &mut Vec<Op>) {
        for p in self.pages.iter_mut().filter(|p| matches!(p.place, Where::With(id, _) if id == who)) { p.place = Where::Out; p.at = at; self.sig += 1; ops.push(Op::GiveItem { to: who, thing: Thing::item(page_of(p.leaf)), count: 1 }); }
    }
    /// How many are with the player.
    pub fn in_pack(&self) -> usize { self.pages.iter().filter(|p| p.place == Where::Pack).count() }
    /// Lines for the ribbon about pages that are known and not in the pack.
    pub(super) fn strays(&self) -> Vec<String> {
        self.pages.iter().filter(|p| self.has(p.leaf)).filter_map(|p| { let n = story_lib().clue(p.leaf)?.leaf.as_ref()?.n; let far = super::bearing(self.at, p.at);
            Some(match p.place { Where::With(_, k) => format!("Leaf {n} is with {}. Ask for it back.", self.name_of(k)), Where::Ground => format!("Leaf {n} is lying on the ground, {far}."), Where::Crate => format!("Leaf {n} is in a crate, {far}."), Where::Beast(_) => format!("Leaf {n} was carried off, {far}."), Where::Lost => format!("Leaf {n} is lost. Lost things come ashore."), _ => return None }) }).collect()
    }
}
