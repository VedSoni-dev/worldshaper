//! How the player comes by spells. Nobody starts with the grimoire: two spells are in the book, the rest are
//! watched (two clean casts), read (a page in a bookshelf), bought (a lesson from a magician), stumbled on
//! (a sentence of known glyphs that turns out to have a name) or seen going wrong (a flipped verb teaches the verb).
//! `hint` / `hints` tell the UI what is known about every spell and what to do next.
use super::{glyphs::{self, Glyphs}, tune, CasterKind, MagicState};
use serde::{Deserialize, Serialize};
use ws_types::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Source { #[default] Start, Witness, Book, Lesson, Experiment, Made }
impl Source { pub fn label(self) -> &'static str { match self { Source::Start => "You have always known it.", Source::Witness => "Learned by watching.", Source::Book => "From a page in a bookshelf.", Source::Lesson => "Taught to you, for a price.", Source::Experiment => "Found by trying the sentence.", Source::Made => "Your own making." } } }
/// What the player has gathered about one spell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lore { /** clean casts watched */ pub seen: u8, pub known: bool, pub source: Source, pub tick: u64 }
/// One row of the spell book's "all spells" page.
#[derive(Clone, Debug, PartialEq)]
pub struct SpellHint {
    pub key: Sym, /** empty until the player has seen it cast, or met someone who knows it */ pub name: String, pub known: bool, /** known and within the player's rank */ pub castable: bool,
    /** clean casts watched, out of `need` */ pub seen: u8, pub need: u8, /** which of form, verb, subject the player can already say */ pub glyphs: [bool; 3], pub rank: u8, pub cost: u16, pub color: u32,
    /** a magician the player has met who has it in their book */ pub teacher: String, /** one plain sentence: where it came from, or what to do next */ pub how: String,
}
/// What a magician will teach and for how much.
#[derive(Clone, Debug, PartialEq)]
pub struct Lesson { pub spell: Sym, pub name: String, pub price: (Thing, u16), pub rank: u8, /** false = they will not teach it now; `why` says why */ pub ok: bool, pub why: String }

fn fee(reg: &Registry) -> Thing { let t = Thing::item(sym!("essence")); if reg.exists(t) { t } else { Thing::default() } }

impl MagicState {
    /// The spells in someone's book. For the player this is everything they have learned, in the order they learned it.
    pub fn known(&self, id: EntityId) -> &[SpellDef] { self.casters.get(&id.0).map_or(&[], |c| &c.book) }
    /// Spells the player learned since the last call (watching, pages, lessons, lucky sentences). The sim adds them to the hotbar book.
    pub fn take_learned(&mut self) -> Vec<SpellDef> { std::mem::take(&mut self.learned) }
    pub fn lore(&self, key: Sym) -> Lore { self.lore.get(&key).copied().unwrap_or_default() }

    /// The player now has this spell. False when they had it already.
    pub(super) fn grant(&mut self, w: &dyn WorldRead, spell: &SpellDef, source: Source, ops: &mut Vec<Op>) -> bool {
        self.enroll(w, EntityId::PLAYER); let mut s = spell.clone(); glyphs::compile(&mut s); let g = Glyphs::of(&s);
        let Some(c) = self.casters.get_mut(&EntityId::PLAYER.0) else { return false };
        c.learn_glyphs(&g);
        if c.knows_spell(g.hash()) || c.book.len() >= tune::BOOK { return false; }
        let rank = c.rank; c.book.push(s.clone());
        let l = self.lore.entry(s.key).or_default(); l.known = true; l.source = source; l.tick = w.tick();
        let later = if g.rank() > rank { format!(" It needs rank {}; you are rank {rank}.", g.rank()) } else { String::new() };
        ops.push(Op::Toast { title: s.name.clone(), text: format!("{}{later}", source.label()), icon: sym!("rune") });
        if self.learned.len() < 32 { self.learned.push(s); }
        self.stats.learned += 1; true
    }
    /// The player watched someone cast. Clean: a sighting, and the glyphs. Turned (a flip, a wrong noun): the glyph it turned into.
    pub(super) fn sighting(&mut self, w: &dyn WorldRead, caster: EntityId, spell: &SpellDef, clean: bool, turned: bool, ops: &mut Vec<Op>) {
        if !clean && !turned { return; }
        self.enroll(w, EntityId::PLAYER); let g = Glyphs::of(spell); let who = self.name_of(w, caster);
        let Some(c) = self.casters.get_mut(&EntityId::PLAYER.0) else { return };
        let had = (c.forms, c.verbs, c.subjects); let fresh = c.learn_glyphs(&g);
        if !clean { // only what went wrong was new to see
            if fresh { let what = if c.verbs != had.1 { g.verb.label() } else if c.subjects != had.2 { g.subject.name() } else { g.form.label() };
                ops.push(Op::Toast { title: "You saw it go wrong".into(), text: format!("{} {} came out as {what}. You know that glyph now.", super::whose(&who), spell.name), icon: sym!("rune") });
                self.asides.push(format!("    You saw it turn, and know the glyph {what} now.")); }
            return;
        }
        let Some(def) = w.registry().spell(spell.key).filter(|d| Glyphs::of(d).hash() == g.hash()).cloned() else { // a sentence of their own: the glyphs are all there is to take away
            if fresh { ops.push(Op::Toast { title: "You watched closely".into(), text: format!("You can say the glyphs of {} now: {}.", spell.name, glyphs::sentence(&g)), icon: sym!("rune") }); }
            return;
        };
        if c.knows_spell(g.hash()) { return; }
        let l = self.lore.entry(def.key).or_default(); l.seen = l.seen.saturating_add(1).min(9); let seen = l.seen;
        if seen >= tune::SIGHTINGS { if self.grant(w, &def, Source::Witness, ops) { self.asides.push(format!("    You have watched {} often enough. It is in your book.", def.name)); } }
        else { ops.push(Op::Toast { title: def.name.clone(), text: format!("You watched {who} cast it. Once more and you will have it."), icon: sym!("rune") }); self.asides.push(format!("    You watched closely: {seen} of {} toward learning {}.", tune::SIGHTINGS, def.name)); }
    }
    /// A clean cast of a sentence the player put together: if the registry has a name for it, they have found that spell.
    pub(super) fn found_by_trying(&mut self, w: &dyn WorldRead, g: &Glyphs, ops: &mut Vec<Op>) -> Option<String> {
        if self.casters.get(&EntityId::PLAYER.0).is_some_and(|c| c.knows_spell(g.hash())) { return None; }
        let def = w.registry().spells.iter().find(|d| Glyphs::of(d).hash() == g.hash())?.clone();
        self.grant(w, &def, Source::Experiment, ops).then(|| format!(" That sentence has a name: {}. It is in your book.", def.name))
    }
    /// Bookshelves within two steps of the player: each holds at most one page, read once.
    pub(super) fn browse(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let reg = w.registry(); let shelf = reg.block_id(sym!("bookshelf")); if shelf.is_air() { return; }
        let Some(p) = w.entity(EntityId::PLAYER) else { return }; let c = BlockPos::from_vec(p.pos);
        for dy in -1..=2 { for dz in -2..=2 { for dx in -2..=2 {
            let at = c.offset(dx, dy, dz); if w.cell(at).block() != shelf || self.shelves.contains(&at) { continue; }
            if self.shelves.len() >= 512 { self.shelves.remove(0); } self.shelves.push(at);
            let h = rng::hash_pos(w.seed() ^ 0x4D40, at.x, at.y, at.z);
            let rank = self.casters.get(&EntityId::PLAYER.0).map_or(0, |c| c.rank);
            // every second shelf is almanacs; the others hold a page no more than two ranks beyond the reader
            let pages: Vec<&SpellDef> = reg.spells.iter().filter(|s| !self.lore(s.key).known && Glyphs::of(s).rank() <= rank + 2 && !s.tags.contains(&sym!("start"))).collect();
            if h.is_multiple_of(2) || pages.is_empty() { self.note(w, "You look along a bookshelf: almanacs, recipes, nothing with glyphs in it.".into()); continue; }
            let def = pages[(h >> 8) as usize % pages.len()].clone();
            if self.grant(w, &def, Source::Book, ops) { ops.push(Op::Fx { at, fx: sym!("glow_motes"), color: def.color, sound: sym!("page") }); self.note(w, format!("You find a page in a bookshelf: {}. {}", def.name, def.lore)); }
        } } }
    }

    /// What this magician would teach the player, cheapest first. Price is in essence: one, plus one per rank of the spell.
    pub fn lessons(&self, w: &dyn WorldRead, magician: EntityId) -> Vec<Lesson> {
        let Some(m) = self.casters.get(&magician.0).filter(|m| !matches!(m.kind, CasterKind::Player | CasterKind::Innate)) else { return vec![] };
        let (reg, me) = (w.registry(), self.casters.get(&EntityId::PLAYER.0)); let standing = self.standing(EntityId::PLAYER, magician);
        let mut out: Vec<Lesson> = m.book.iter().filter(|s| !me.is_some_and(|c| c.knows_spell(Glyphs::of(s).hash()))).map(|s| {
            let rank = Glyphs::of(s).rank(); let n = (1 + rank as u16).saturating_sub((standing >= 2) as u16).max(1);
            let (ok, why) = if standing < 0 { (false, format!("{} has not forgotten the last time.", m.name)) } else if s.tags.contains(&sym!("curse")) && standing < 1 { (false, format!("{} does not teach that to strangers.", m.name)) } else { (true, String::new()) };
            Lesson { spell: s.key, name: s.name.clone(), price: (fee(reg), if fee(reg).key.is_none() { 0 } else { n }), rank, ok, why }
        }).collect();
        out.sort_by(|a, b| (a.price.1, a.name.as_str()).cmp(&(b.price.1, b.name.as_str()))); out
    }
    /// Pay for a lesson. `has` = how many of the price item the player carries (the caller knows the pack). On Ok the item is taken and the spell is the player's.
    pub fn buy_lesson(&mut self, w: &dyn WorldRead, magician: EntityId, spell: Sym, has: u16, ops: &mut Vec<Op>) -> Result<SpellDef, String> {
        let l = self.lessons(w, magician).into_iter().find(|l| l.spell == spell).ok_or("They do not know that spell, or you already do.")?;
        if !l.ok { return Err(l.why); }
        let (who, reg) = (self.name_of(w, magician), w.registry());
        if let (Some(a), Some(b)) = (w.entity(magician), w.entity(EntityId::PLAYER)) && a.pos.distance(b.pos) > 8.0 { return Err(format!("{who} is too far away to teach.")); }
        if has < l.price.1 { return Err(format!("{who} wants {} for {}. You have {has}.", super::count_words(l.price.1, reg.name(l.price.0)), l.name)); }
        let def = self.casters.get(&magician.0).and_then(|m| m.book.iter().find(|s| s.key == spell)).cloned().ok_or("They do not know that spell.")?;
        if !self.grant(w, &def, Source::Lesson, ops) { return Err("You already know it.".into()); }
        if l.price.1 > 0 { ops.push(Op::TakeItem { from: EntityId::PLAYER, thing: l.price.0, count: l.price.1 }); }
        let say = ["Say it after me. No. Again.", "Slower. It is a spell, not a sneeze.", "There. Now do not do it indoors."][rng::hash2(w.tick(), magician.0 as u64) as usize % 3];
        ops.push(Op::Speech { who: magician, text: say.into(), mood: Mood::Content, reply: true });
        self.note(w, format!("{who} taught you {} for {}. {who}: \"{say}\"", def.name, super::count_words(l.price.1, reg.name(l.price.0))));
        self.close_deal(w, EntityId::PLAYER, magician, def.key, l.price, true);
        Ok(def)
    }

    /// What the player knows about one spell, and the next step toward it.
    pub fn hint(&self, w: &dyn WorldRead, key: Sym) -> Option<SpellHint> {
        let me = self.casters.get(&EntityId::PLAYER.0); let d = w.registry().spell(key).or_else(|| me.and_then(|c| c.book.iter().find(|s| s.key == key)))?;
        Some(self.hint_of(w, d))
    }
    fn hint_of(&self, w: &dyn WorldRead, d: &SpellDef) -> SpellHint {
        let (g, me, lore) = (Glyphs::of(d), self.casters.get(&EntityId::PLAYER.0), self.lore(d.key));
        let free = w.settings().mode == GameMode::Creative; let my_rank = me.map_or(0, |c| c.rank);
        let known = free || me.is_some_and(|c| c.knows_spell(g.hash()));
        let glyphs = match me { Some(c) => [c.forms & 1 << g.form as u8 != 0, c.verbs & 1 << g.verb as u16 != 0, c.subjects & 1 << g.subject as u64 != 0], None => [false; 3] };
        let teacher = self.casters.iter().find(|(id, m)| **id != EntityId::PLAYER.0 && m.kind != CasterKind::Innate && m.knows_spell(g.hash())).map_or(String::new(), |(_, m)| m.name.clone());
        let named = known || lore.seen > 0 || !teacher.is_empty() || glyphs == [true; 3];
        let fee_name = w.registry().name(fee(w.registry())).to_lowercase();
        let how = if known && g.rank() > my_rank && !free { format!("In your book. It needs rank {}; you are rank {my_rank}.", g.rank()) }
            else if known { lore.source.label().to_string() }
            else if glyphs == [true; 3] { format!("You know every glyph of it. Try the sentence: {}, power {}.", glyphs::sentence(&g), g.power) }
            else if lore.seen > 0 { format!("Watched {} of {} times. See it cast cleanly again.", lore.seen, tune::SIGHTINGS) }
            else if !teacher.is_empty() { format!("{teacher} knows it. Watch them cast it, or pay for a lesson ({} {fee_name}).", 1 + g.rank()) }
            else { let n = glyphs.iter().filter(|x| **x).count(); if n == 0 { "Nobody you have met knows this one. Bookshelves sometimes hold a page.".to_string() } else { format!("You know {n} of its 3 glyphs. Bookshelves and other magicians have the rest.") } };
        SpellHint { key: d.key, name: if named { d.name.clone() } else { String::new() }, known, castable: known && (free || g.rank() <= my_rank), seen: lore.seen, need: tune::SIGHTINGS, glyphs, rank: g.rank(), cost: g.cost(), color: d.color, teacher, how }
    }
    /// Every spell of this world: the player's own first (as learned), then the ones they are closest to, then the rest by rank.
    pub fn hints(&self, w: &dyn WorldRead) -> Vec<SpellHint> {
        let mut out: Vec<SpellHint> = w.registry().spells.iter().map(|d| self.hint_of(w, d)).collect();
        if let Some(c) = self.casters.get(&EntityId::PLAYER.0) { for d in &c.book { if w.registry().spell(d.key).is_none() { out.push(self.hint_of(w, d)); } } }
        let near = |h: &SpellHint| h.seen as usize * 4 + h.glyphs.iter().filter(|x| **x).count() + !h.teacher.is_empty() as usize;
        out.sort_by(|a, b| b.known.cmp(&a.known).then(near(b).cmp(&near(a))).then(a.rank.cmp(&b.rank)).then(a.key.cmp(&b.key))); out
    }
}
