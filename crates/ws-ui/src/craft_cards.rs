//! What the Craft page shows: one card per thing (not one per recipe), sorted into a few plain groups. Basics is a short fixed
//! list; Tools is a ladder, a row each for wood, stone and the metals; the rest only list what the pack can go towards.
use crate::game::GameUi;
use ws_types::*;

/// One card. `of` is the material of a tool on the ladder, `Thing::default()` when the recipe has none or any will do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Card { pub recipe: usize, pub of: Thing, pub known: bool, /** rounds the pack has enough for */ pub n: u32, pub station: bool }
impl Card { pub fn ready(&self) -> bool { self.known && self.n > 0 && self.station } }

pub(crate) const GROUPS: [&str; 6] = ["Basics", "Tools", "Build", "Food", "Wear", "More"];
/// The first dozen things worth making, in the order a new player needs them.
const BASICS: [(&str, bool); 12] = [("plank", true), ("stick", false), ("bench", true), ("torch", true), ("bedroll", true), ("hearth", true), ("crate", true), ("door", true), ("ladder", true), ("cord", false), ("kiln", true), ("fence", true)];
const LADDER: [(&str, bool); 5] = [("plank", true), ("stone", true), ("russet", false), ("bellmetal", false), ("harrow", false)];
const COLUMNS: [&str; 4] = ["pick", "axe", "spade", "blade"];

fn thing((k, block): (&str, bool)) -> Thing { let k = Sym::new(k); if block { Thing::block(k) } else { Thing::item(k) } }
fn group_of(reg: &Registry, t: Thing) -> usize {
    match t.kind {
        ThingKind::Block => 2,
        ThingKind::Item => match reg.item(t.key) { Some(d) => match d.role { ItemRole::Tool | ItemRole::Weapon | ItemRole::Bow | ItemRole::Ammo | ItemRole::Shield => 1, ItemRole::Food => 3, ItemRole::Armor => 4, _ => 5 }, None => 5 },
        _ => 5,
    }
}
/// Plain words for a tag in a recipe.
pub(crate) fn any_of(tag: &str) -> &str { match tag { "trunk" => "log, from any tree", "leaf" => "leaves", "dye" => "dye", t => t } }
/// The rung of a tool in one word, for a name like "Stone Pick".
pub(crate) fn rung<'a>(reg: &'a Registry, of: Sym) -> &'a str { if of.as_str() == "plank" { "Wood" } else if !reg.item_ix.contains_key(&of) && reg.is_rock(Thing::block(of)) { "Stone" } else if of.is_none() { "" } else if reg.item_ix.contains_key(&of) { reg.name(Thing::item(of)) } else { reg.name(Thing::block(of)) } }

impl GameUi {
    /// How much of a tool material the pack has: the biggest single stack of it, since a tool is cut from one stuff.
    pub(crate) fn stock(&self, of: Thing, hud: &HudView) -> u32 { hud.slots.iter().take(ARMOR_AT).filter(|s| !s.is_empty() && self.reg.same_stuff(of, s.thing)).map(|s| s.count as u32).max().unwrap_or(0) }
    /// How often a recipe can be made, counting its material too.
    pub(crate) fn card(&self, i: usize, of: Thing, hud: &HudView) -> Card {
        let r = &self.reg.recipes[i]; let (mut n, station) = self.can_make(r, hud);
        if r.material_units > 0 {
            let each = r.material_units as u32;
            // a recipe can want planks both as its material and as an ingredient: count those together
            let m = if of.key.is_some() { let also: u32 = r.inputs.iter().filter(|(ing, _)| *ing == Ingredient::Exact(of)).map(|x| x.1 as u32).sum(); self.stock(of, hud) / (each + also) }
                else { hud.slots.iter().take(ARMOR_AT).filter(|s| !s.is_empty() && self.reg.makes(r, s.thing)).map(|s| s.count as u32 / each).max().unwrap_or(0) };
            n = n.min(m);
        }
        Card { recipe: i, of, known: self.knows(r, hud), n, station }
    }
    /// The best way to make `t` right now: one that is ready, else the first one known.
    fn card_for(&self, t: Thing, of: Thing, hud: &HudView) -> Option<Card> {
        let mut best: Option<(u32, Card)> = None;
        for (i, r) in self.reg.recipes.iter().enumerate().filter(|(_, r)| r.output.0 == t) {
            let c = self.card(i, of, hud); let has = r.inputs.iter().filter(|(ing, _)| self.have(ing, hud) > 0).count() as u32;
            let score = c.ready() as u32 * 1000 + c.known as u32 * 400 + (c.n > 0) as u32 * 200 + has * 10;
            if best.is_none_or(|b| score > b.0) { best = Some((score, c)); }
        }
        best.map(|b| b.1)
    }
    /// Work the cards out again when the pack, the group or the search has changed.
    pub(crate) fn sort_cards(&mut self, hud: &HudView) {
        let mut sig = crate::guide::pack_sig(hud, self.reg.version) ^ (self.craft_group as u64) << 7 ^ (self.craft_can as u64) << 3; for b in self.craft_search.bytes() { sig = (sig ^ b as u64).wrapping_mul(0x100_0000_01B3); }
        if sig == self.cards_sig { return; }
        self.cards_sig = sig; let mut cards = std::mem::take(&mut self.cards); cards.clear();
        let reg = self.reg.clone(); let needle = self.craft_search.trim().to_lowercase();
        if needle.is_empty() && self.craft_group == 0 { cards.extend(BASICS.iter().filter_map(|b| self.card_for(thing(*b), Thing::default(), hud))); }
        else {
            let ladder = needle.is_empty() && self.craft_group == 1;
            if ladder { for (row, m) in LADDER.iter().enumerate() { let of = thing(*m);
                // wood, stone and the first metal always show the way; the others once you have any
                if row > 2 && self.stock(of, hud) == 0 { continue; }
                for c in COLUMNS { cards.extend(self.card_for(Thing::item(Sym::new(c)), of, hud)); } } }
            let fixed = cards.len(); let mut seen: rustc_hash::FxHashSet<Thing> = Default::default();
            for r in &reg.recipes {
                let t = r.output.0;
                if ladder && t.kind == ThingKind::Item && COLUMNS.contains(&t.key.as_str()) || seen.contains(&t) { continue; }
                if needle.is_empty() { if group_of(&reg, t) != self.craft_group || !r.inputs.iter().any(|(ing, _)| self.have(ing, hud) > 0) { continue; } } else if !self.knows(r, hud) || !reg.name(t).to_lowercase().contains(&needle) { continue; }
                seen.insert(t); cards.extend(self.card_for(t, Thing::default(), hud));
            }
            cards[fixed..].sort_by_key(|c| (!c.ready(), !c.known, c.n == 0));
        }
        if self.craft_can { cards.retain(|c| c.ready()); }
        self.cards = cards;
    }
    pub(crate) fn chosen(&self, c: &Card) -> bool { self.craft_sel == self.reg.recipes[c.recipe].key && self.craft_of == c.of }
    pub(crate) fn choose(&mut self, c: &Card) { self.craft_sel = self.reg.recipes[c.recipe].key; self.craft_of = c.of; self.craft_n = 1; self.craft_material = 255; }
    /// Keep a card chosen: the first one when the last choice is not on the page any more. The slot of a ladder tool's material is looked up here.
    pub(crate) fn keep_choice(&mut self, hud: &HudView) {
        if self.craft_sel.is_none() || self.reg.recipe(self.craft_sel).is_none() || self.craft_was != self.craft_group { self.craft_was = self.craft_group; if let Some(c) = self.cards.first().copied() { self.choose(&c); } }
        let Some(units) = self.reg.recipe(self.craft_sel).map(|r| r.material_units as u32 * self.craft_n.max(1) as u32) else { return };
        if self.craft_of.key.is_some() { self.craft_material = hud.slots.iter().take(ARMOR_AT).position(|s| !s.is_empty() && self.reg.same_stuff(self.craft_of, s.thing) && s.count as u32 >= units).map(|i| i as u8).unwrap_or(255); }
        else if self.craft_material != 255 && !hud.slots.get(self.craft_material as usize).is_some_and(|s| !s.is_empty() && self.reg.recipe(self.craft_sel).is_some_and(|r| self.reg.makes(r, s.thing))) { self.craft_material = 255; }
    }
    /// A picture for "any log": one you carry, else the first the valley has.
    pub(crate) fn example(&self, tag: Sym, hud: &HudView) -> Thing {
        if let Some(s) = hud.slots.iter().take(ARMOR_AT).find(|s| !s.is_empty() && self.reg.tags(s.thing).contains(&tag)) { return s.thing; }
        self.reg.blocks.iter().find(|b| b.key.is_some() && b.tags.contains(&tag)).map(|b| Thing::block(b.key)).or_else(|| self.reg.items.iter().find(|i| i.tags.contains(&tag)).map(|i| Thing::item(i.key))).unwrap_or_default()
    }
    /// "Stone Pick", "Torch".
    pub(crate) fn card_name(&self, r: &RecipeDef, of: Thing) -> String { let n = self.reg.name(r.output.0); if of.key.is_some() { format!("{} {n}", rung(&self.reg, of.key)) } else { n.to_string() } }
    /// Why the Make button is off, as something to do about it. Empty when it is not.
    pub(crate) fn craft_block(&self, r: &RecipeDef, c: &Card) -> String {
        if !c.known { "Pick up what it is made of to learn this".into() }
        else if c.n == 0 { "Gather what is in red first".into() }
        else if !c.station { format!("Stand next to a {} to make this", r.station.label().to_lowercase()) }
        else { String::new() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_basic_and_rung_exists() {
        let reg = &ws_content::content().registry;
        for b in BASICS { assert!(reg.recipes.iter().any(|r| r.output.0 == thing(b)), "{b:?}"); }
        for m in LADDER { let of = thing(m); assert!(reg.exists(of), "{m:?}"); for c in COLUMNS { let r = reg.recipes.iter().find(|r| r.output.0 == Thing::item(Sym::new(c))).unwrap(); assert!(r.material_units > 0 && reg.makes(r, of), "{c} of {m:?}"); } }
        // any rock from the ground will do for the stone rung, ore will not
        for k in ["stone", "deepstone", "rubble", "chalk"] { let t = Thing::block(Sym::new(k)); assert!(reg.same_stuff(thing(LADDER[1]), t), "{k}"); assert_eq!(rung(reg, t.key), "Stone"); assert_eq!(reg.tool_props(t.key).get(Prop::Hard), 50); }
        assert!(!reg.is_rock(Thing::block(Sym::new("russet_ore"))));
        // each rung digs the next one: wood takes stone, stone takes the first ore, the first ore's metal takes the second
        let bite = |k: &str| reg.tool_props(Sym::new(k)).get(Prop::Hard); let hard = |k: &str| reg.props(Thing::block(Sym::new(k))).get(Prop::Hard);
        assert!(bite("plank") >= hard("stone")); assert!(bite("plank") < hard("russet_ore")); assert!(bite("stone") >= hard("russet_ore")); assert!(bite("russet") >= hard("wen_ore")); assert!(bite("bellmetal") >= hard("harrow_ore"));
    }
}
