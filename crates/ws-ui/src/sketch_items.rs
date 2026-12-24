//! Ink drawings of items, by silhouette. The silhouette is chosen the way ws-render chooses the model for the icon
//! (`ItemDef::icon`, else words in the key, else role, tool and armour slot), so the drawing in the book and the thing in the
//! pack are recognisably the same object. Drawn in a unit square, y down, light from the upper left, shade hatched lower right.
use crate::sketch::{find_ci, Sk};
use ws_types::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemInk {
    Pick, Axe, Spade, Sickle, Hoe, Blade, Dagger, Spear, Maul, Bow, Arrow, Shield, Helm, Vest, Leggings, Boots, Bucket, Pot, Bowl, Bottle, Book, Scroll, Stick, Cord, Cloth, Ingot, Dust, Gem, Feather, Hide, Bone, Fang, Egg, Meat, Fish,
    Bread, Grain, Root, Berry, Gourd, Seed, Orb, Stone, Tuft, Lump, Torch, Lantern, Bell, Key, Horn, Drum, Flute, Net, Bomb, Crown, Pouch, Hook, Shell, Drop,
}
use ItemInk as I;

/// Exact icon keys and words found inside item keys. Earlier rows win; long words before the short ones they contain.
const NAMES: &[(&str, ItemInk)] = &[
    ("pick", I::Pick), ("axe", I::Axe), ("spade", I::Spade), ("shovel", I::Spade), ("dibber", I::Spade), ("sickle", I::Sickle), ("scythe", I::Sickle), ("billhook", I::Sickle), ("hoe", I::Hoe), ("rake", I::Hoe), ("plough", I::Hoe),
    ("dagger", I::Dagger), ("knife", I::Dagger), ("chisel", I::Dagger), ("skewer", I::Dagger), ("dart", I::Dagger), ("nail", I::Dagger), ("blade", I::Blade), ("sword", I::Blade), ("spear", I::Spear), ("harpoon", I::Spear), ("fork", I::Spear), ("goad", I::Spear),
    ("maul", I::Maul), ("hammer", I::Maul), ("club", I::Maul), ("rammer", I::Maul), ("flail", I::Maul), ("arrow", I::Arrow), ("bow", I::Bow), ("sling", I::Pouch), ("bolas", I::Net), ("shield", I::Shield), ("helm", I::Helm), ("hat", I::Helm), ("cap", I::Helm),
    ("hood", I::Helm), ("mask", I::Helm), ("crown", I::Crown), ("wreath", I::Crown), ("collar", I::Crown), ("vest", I::Vest), ("chest", I::Vest), ("coat", I::Vest), ("cloak", I::Vest), ("apron", I::Vest), ("legging", I::Leggings), ("belt", I::Cord),
    ("boot", I::Boots), ("snowshoe", I::Boots), ("skate", I::Boots), ("bucket", I::Bucket), ("pot", I::Pot), ("jar", I::Pot), ("censer", I::Pot), ("pan", I::Bowl), ("ladle", I::Bowl), ("stew", I::Bowl), ("bowl", I::Bowl), ("bottle", I::Bottle), ("flask", I::Bottle),
    ("book", I::Book), ("scroll", I::Scroll), ("kite", I::Scroll), ("stick", I::Stick), ("rod", I::Stick), ("staff", I::Stick), ("wand", I::Stick), ("crook", I::Stick), ("bar", I::Stick), ("tap", I::Stick), ("cord", I::Cord), ("rope", I::Cord), ("whip", I::Cord),
    ("cloth", I::Cloth), ("ingot", I::Ingot), ("bellmetal", I::Ingot), ("metal", I::Ingot), ("dust", I::Dust), ("pinch", I::Dust), ("puff", I::Dust), ("gem", I::Gem), ("shard", I::Gem), ("crystal", I::Gem), ("resin", I::Gem), ("lens", I::Gem), ("mirror", I::Gem),
    ("feather", I::Feather), ("hide", I::Hide), ("saddle", I::Hide), ("bone", I::Bone), ("fang", I::Fang), ("claw", I::Fang), ("caltrop", I::Fang), ("egg", I::Egg), ("meat", I::Meat), ("fish", I::Fish), ("bread", I::Bread), ("loaf", I::Bread),
    ("grain", I::Grain), ("root", I::Root), ("berry", I::Berry), ("gourd", I::Gourd), ("seed", I::Seed), ("essence", I::Orb), ("orb", I::Orb), ("wisp", I::Orb), ("striker", I::Stone), ("chert", I::Stone), ("stone", I::Stone), ("pebble", I::Stone), ("char", I::Stone),
    ("wool", I::Tuft), ("fiber", I::Tuft), ("tuft", I::Tuft), ("comb", I::Lump), ("torch", I::Torch), ("candle", I::Torch), ("lantern", I::Lantern), ("compass", I::Lantern), ("locket", I::Lantern), ("bell", I::Bell), ("chime", I::Bell), ("gong", I::Bell),
    ("key", I::Key), ("horn", I::Horn), ("drum", I::Drum), ("flute", I::Flute), ("pipe", I::Flute), ("whistle", I::Flute), ("lyre", I::Bow), ("harp", I::Bow), ("net", I::Net), ("snare", I::Net), ("trap", I::Net), ("bomb", I::Bomb), ("decoy", I::Bomb),
    ("pouch", I::Pouch), ("pack", I::Pouch), ("bellows", I::Pouch), ("mitts", I::Pouch), ("hook", I::Hook), ("shell", I::Shell), ("boat", I::Shell), ("floats", I::Shell), ("drop", I::Drop), ("lump", I::Lump),
    // The broad icon keys content uses most.
    ("food", I::Bread), ("eat", I::Bread), ("treasure", I::Gem), ("trinket", I::Lantern), ("relic", I::Crown), ("reagent", I::Bottle), ("tool", I::Maul), ("weapon", I::Blade), ("clothing", I::Vest), ("raw", I::Lump), ("travel", I::Boots), ("fuel", I::Stone),
    ("throwable", I::Bomb), ("instrument", I::Flute), ("dye", I::Bottle), ("wood", I::Stick), ("ice", I::Gem), ("light", I::Lantern),
];

/// The silhouette for an item: icon key, then the item's own key, then what it is for.
pub fn ink_of(d: &ItemDef) -> ItemInk {
    if d.icon.is_some() { let k = d.icon.as_str(); if let Some(n) = NAMES.iter().find(|n| n.0 == k) { return n.1; } }
    let key = d.key.as_str(); if key.ends_with("_seed") { return I::Seed; }
    if let Some(n) = NAMES.iter().take(NAMES.len() - 18).find(|n| find_ci(key, n.0).is_some()) { return n.1; }
    match (d.role, d.tool, d.slot) {
        (_, ToolClass::Mine, _) => I::Pick, (_, ToolClass::Chop, _) => I::Axe, (_, ToolClass::Dig, _) => I::Spade, (_, ToolClass::Cut, _) => I::Sickle,
        (_, _, ArmorSlot::Head) => I::Helm, (_, _, ArmorSlot::Chest) => I::Vest, (_, _, ArmorSlot::Legs) => I::Leggings, (_, _, ArmorSlot::Feet) => I::Boots,
        (ItemRole::Weapon, ..) => I::Blade, (ItemRole::Tool, ..) => I::Maul, (ItemRole::Food, ..) => I::Bread, (ItemRole::Seed, ..) => I::Seed, (ItemRole::Bucket, ..) => I::Bucket, (ItemRole::Book, ..) => I::Book,
        (ItemRole::Focus, ..) => I::Stone, (ItemRole::Essence, ..) => I::Orb, (ItemRole::Ammo, ..) => I::Arrow, (ItemRole::Bow, ..) => I::Bow, (ItemRole::Shield, ..) => I::Shield, (ItemRole::Armor, ..) => I::Vest,
        _ if d.icon.is_some() => NAMES.iter().find(|n| find_ci(d.icon.as_str(), n.0).is_some()).map(|n| n.1).unwrap_or(I::Lump),
        _ => I::Lump,
    }
}
/// A word that names a silhouette ("a red key", clue sketch keys).
pub fn ink_of_word(s: &str) -> Option<ItemInk> { NAMES.iter().take(NAMES.len() - 18).filter(|n| n.0.len() >= 3).find(|n| find_ci(s, n.0).is_some()).map(|n| n.1) }

fn handle(s: &mut Sk) { s.path(&[[-0.5, 0.7], [-0.1, 0.1], [0.3, -0.5]]); s.path(&[[-0.4, 0.76], [0.0, 0.16], [0.4, -0.44]]); }
fn shaft(s: &mut Sk) { s.poly(&[[-0.62, 0.7], [0.5, -0.56]], false); s.poly(&[[-0.56, 0.76], [0.56, -0.5]], false); }

pub(crate) fn draw(s: &mut Sk, i: ItemInk) {
    match i {
        I::Pick => { handle(s); s.path(&[[-0.2, -0.66], [0.3, -0.62], [0.7, -0.2], [0.78, 0.1]]); s.path(&[[-0.2, -0.66], [0.26, -0.44], [0.6, -0.14], [0.78, 0.1]]); }
        I::Axe => { handle(s); s.lp(&[[0.16, -0.66], [0.56, -0.74], [0.8, -0.36], [0.56, -0.08], [0.44, -0.36]]); s.shade(&[[0.46, -0.7], [0.76, -0.36], [0.56, -0.12], [0.46, -0.36]], 0.07); }
        I::Spade => { handle(s); s.lp(&[[0.2, -0.36], [0.44, -0.74], [0.78, -0.7], [0.74, -0.34], [0.4, -0.2]]); s.shade(&[[0.5, -0.66], [0.74, -0.66], [0.7, -0.36], [0.46, -0.26]], 0.07); }
        I::Sickle => { s.path(&[[-0.5, 0.7], [-0.2, 0.3]]); s.path(&[[-0.2, 0.3], [-0.3, -0.4], [0.2, -0.74], [0.66, -0.4], [0.6, 0.0]]); s.path(&[[-0.2, 0.3], [-0.1, -0.3], [0.2, -0.54], [0.5, -0.34], [0.6, 0.0]]); s.poly(&[[-0.58, 0.62], [-0.42, 0.78]], false); }
        I::Hoe => { handle(s); s.poly(&[[0.3, -0.5], [0.72, -0.2], [0.6, -0.04], [0.2, -0.36]], true); }
        I::Blade => { s.poly(&[[-0.4, 0.44], [0.5, -0.56], [0.7, -0.74], [0.6, -0.48], [-0.3, 0.54]], true); s.poly(&[[-0.6, 0.24], [-0.14, 0.7]], false); s.path(&[[-0.4, 0.5], [-0.56, 0.66], [-0.7, 0.8]]); s.poly(&[[-0.3, 0.46], [0.6, -0.56]], false); }
        I::Dagger => { s.poly(&[[-0.2, 0.2], [0.34, -0.4], [0.52, -0.6], [0.42, -0.34], [-0.1, 0.3]], true); s.poly(&[[-0.36, 0.06], [0.04, 0.46]], false); s.path(&[[-0.18, 0.28], [-0.36, 0.46], [-0.5, 0.6]]); }
        I::Spear => { shaft(s); s.lp(&[[0.44, -0.44], [0.5, -0.78], [0.8, -0.8], [0.74, -0.5]]); s.path(&[[0.3, -0.3], [0.44, -0.24], [0.4, -0.4]]); }
        I::Maul => { handle(s); s.poly(&[[0.02, -0.56], [0.36, -0.84], [0.74, -0.4], [0.4, -0.12]], true); s.shade(&[[0.4, -0.78], [0.7, -0.4], [0.42, -0.18], [0.22, -0.4]], 0.08); }
        I::Bow => { s.path(&[[-0.3, 0.76], [0.5, 0.3], [0.5, -0.3], [-0.3, -0.76]]); s.path(&[[-0.3, 0.76], [0.38, 0.28], [0.38, -0.28], [-0.3, -0.76]]); s.poly(&[[-0.3, 0.76], [-0.3, -0.76]], false); }
        I::Arrow => { s.poly(&[[-0.66, 0.66], [0.54, -0.54]], false); s.poly(&[[0.36, -0.6], [0.7, -0.7], [0.6, -0.36]], true); s.poly(&[[-0.7, 0.44], [-0.5, 0.5], [-0.44, 0.7]], false); s.poly(&[[-0.58, 0.34], [-0.4, 0.4], [-0.34, 0.58]], false); }
        I::Shield => { s.lp(&[[0.0, -0.7], [0.56, -0.5], [0.5, 0.2], [0.0, 0.74], [-0.5, 0.2], [-0.56, -0.5]]); s.poly(&[[0.0, -0.66], [0.0, 0.7]], false); s.shade(&[[0.03, -0.64], [0.52, -0.48], [0.46, 0.2], [0.03, 0.66]], 0.09); }
        I::Helm => { s.path(&[[-0.6, 0.3], [-0.56, -0.3], [0.0, -0.7], [0.56, -0.3], [0.6, 0.3]]); s.path(&[[-0.66, 0.3], [0.0, 0.4], [0.66, 0.3]]); s.poly(&[[0.0, -0.1], [0.0, 0.5]], false); s.shade(&[[0.06, -0.6], [0.5, -0.26], [0.54, 0.26], [0.06, 0.34]], 0.09); }
        I::Vest => { s.poly(&[[-0.3, -0.7], [-0.7, -0.4], [-0.56, -0.1], [-0.4, -0.2], [-0.4, 0.7], [0.4, 0.7], [0.4, -0.2], [0.56, -0.1], [0.7, -0.4], [0.3, -0.7]], false); s.path(&[[-0.3, -0.7], [0.0, -0.44], [0.3, -0.7]]); s.shade(&[[0.04, -0.4], [0.38, -0.2], [0.38, 0.66], [0.04, 0.66]], 0.09); }
        I::Leggings => { s.poly(&[[-0.46, -0.7], [0.46, -0.7], [0.5, 0.72], [0.12, 0.72], [0.0, -0.1], [-0.12, 0.72], [-0.5, 0.72]], true); s.poly(&[[-0.46, -0.5], [0.46, -0.5]], false); s.shade(&[[0.08, -0.46], [0.44, -0.46], [0.48, 0.68], [0.16, 0.68]], 0.09); }
        I::Boots => { s.poly(&[[-0.3, -0.7], [0.16, -0.7], [0.18, 0.1], [0.66, 0.34], [0.66, 0.62], [-0.34, 0.62]], true); s.poly(&[[-0.34, 0.46], [0.66, 0.46]], false); s.shade(&[[-0.04, -0.6], [0.14, -0.6], [0.16, 0.16], [0.56, 0.36], [-0.04, 0.42]], 0.08); }
        I::Bucket => { s.poly(&[[-0.5, -0.3], [-0.36, 0.66], [0.36, 0.66], [0.5, -0.3]], false); s.lp(&[[-0.5, -0.3], [0.0, -0.44], [0.5, -0.3], [0.0, -0.16]]); s.path(&[[-0.5, -0.3], [0.0, -0.84], [0.5, -0.3]]); s.shade(&[[0.04, -0.14], [0.48, -0.26], [0.34, 0.62], [0.04, 0.62]], 0.09); }
        I::Pot => { s.path(&[[-0.3, -0.5], [-0.66, -0.1], [-0.56, 0.5], [0.0, 0.7], [0.56, 0.5], [0.66, -0.1], [0.3, -0.5]]); s.lp(&[[-0.3, -0.5], [0.0, -0.6], [0.3, -0.5], [0.0, -0.42]]); s.shade(&[[0.1, -0.36], [0.6, -0.1], [0.5, 0.46], [0.1, 0.62]], 0.09); }
        I::Bowl => { s.path(&[[-0.7, -0.1], [-0.5, 0.4], [0.0, 0.56], [0.5, 0.4], [0.7, -0.1]]); s.lp(&[[-0.7, -0.1], [0.0, -0.26], [0.7, -0.1], [0.0, 0.04]]); s.path(&[[-0.16, -0.4], [-0.06, -0.56], [-0.18, -0.72]]); s.path(&[[0.16, -0.4], [0.26, -0.56], [0.14, -0.72]]); }
        I::Bottle => { s.poly(&[[-0.14, -0.74], [0.14, -0.74], [0.14, -0.4]], false); s.path(&[[0.14, -0.4], [0.5, 0.0], [0.44, 0.6], [0.0, 0.72], [-0.44, 0.6], [-0.5, 0.0], [-0.14, -0.4]]); s.poly(&[[-0.14, -0.74], [-0.14, -0.4]], false); s.path(&[[-0.46, 0.14], [0.0, 0.04], [0.46, 0.14]]); s.shade(&[[0.06, 0.1], [0.44, 0.18], [0.4, 0.56], [0.06, 0.66]], 0.08); }
        I::Book => crate::sketch::book(s),
        I::Scroll => { s.poly(&[[-0.5, -0.5], [0.5, -0.6], [0.56, 0.5], [-0.44, 0.6]], true); s.ring(-0.5, -0.4, 0.12); s.ring(0.54, 0.4, 0.12); for y in [-0.26f32, -0.04, 0.18] { s.path(&[[-0.3, y], [0.0, y - 0.04], [0.34, y - 0.02]]); } }
        I::Stick => { s.poly(&[[-0.66, 0.66], [0.6, -0.6]], false); s.poly(&[[-0.58, 0.74], [0.68, -0.52]], false); s.path(&[[0.1, -0.1], [0.3, -0.06], [0.42, 0.06]]); }
        I::Cord => { s.ring(0.0, 0.0, 0.6); s.ring(0.0, 0.0, 0.42); s.ring(0.0, 0.0, 0.24); s.path(&[[0.42, 0.42], [0.6, 0.62], [0.78, 0.6]]); }
        I::Cloth => { s.poly(&[[-0.66, -0.3], [0.5, -0.5], [0.7, 0.3], [-0.5, 0.5]], true); s.path(&[[-0.6, -0.04], [0.0, -0.18], [0.6, -0.1]]); s.path(&[[-0.54, 0.22], [0.06, 0.08], [0.66, 0.12]]); s.shade(&[[0.1, -0.4], [0.5, -0.46], [0.66, 0.26], [0.2, 0.36]], 0.09); }
        I::Ingot => { s.poly(&[[-0.6, 0.1], [-0.4, -0.3], [0.5, -0.3], [0.7, 0.1], [0.5, 0.44], [-0.4, 0.44]], true); s.poly(&[[-0.4, -0.3], [-0.2, 0.1], [0.7, 0.1]], false); s.poly(&[[-0.2, 0.1], [-0.4, 0.44]], false); s.shade(&[[-0.18, 0.12], [0.66, 0.12], [0.48, 0.42], [-0.36, 0.42]], 0.07); }
        I::Dust => { s.path(&[[-0.7, 0.44], [-0.3, 0.04], [0.0, -0.2], [0.34, 0.06], [0.7, 0.44]]); s.ground(-0.76, 0.76, 0.46); for (x, y) in [(-0.2f32, 0.2f32), (0.1, 0.06), (0.24, 0.28), (-0.04, 0.32), (0.44, -0.3), (-0.5, -0.24), (0.1, -0.5)] { s.dot(x, y, 0.05); } }
        I::Gem => { s.poly(&[[0.0, -0.7], [0.5, -0.3], [0.36, 0.5], [0.0, 0.74], [-0.36, 0.5], [-0.5, -0.3]], true); s.poly(&[[-0.5, -0.3], [0.0, -0.1], [0.5, -0.3]], false); s.poly(&[[0.0, -0.1], [0.0, 0.74]], false); s.shade(&[[0.04, -0.06], [0.46, -0.26], [0.34, 0.48], [0.04, 0.68]], 0.08); }
        I::Feather => { s.path(&[[-0.6, 0.72], [-0.1, 0.1], [0.5, -0.7]]); s.path(&[[-0.3, 0.36], [-0.44, -0.2], [0.0, -0.66], [0.5, -0.7]]); s.path(&[[-0.3, 0.36], [0.3, 0.2], [0.6, -0.3], [0.5, -0.7]]); for t in [0.2f32, 0.4, 0.6] { let p = [-0.1 + 0.6 * t, 0.1 - 0.8 * t]; s.poly(&[p, [p[0] - 0.22, p[1] - 0.06]], false); s.poly(&[p, [p[0] + 0.2, p[1] + 0.12]], false); } }
        I::Hide => { s.lp(&[[-0.2, -0.7], [0.2, -0.7], [0.3, -0.4], [0.7, -0.5], [0.6, -0.1], [0.4, 0.1], [0.7, 0.6], [0.3, 0.5], [0.0, 0.7], [-0.3, 0.5], [-0.7, 0.6], [-0.4, 0.1], [-0.6, -0.1], [-0.7, -0.5], [-0.3, -0.4]]); s.path(&[[0.0, -0.5], [0.04, 0.0], [0.0, 0.5]]); }
        I::Bone => { s.poly(&[[-0.4, 0.3], [0.3, -0.4]], false); s.poly(&[[-0.3, 0.4], [0.4, -0.3]], false); s.ring(-0.5, 0.3, 0.14); s.ring(-0.3, 0.52, 0.14); s.ring(0.5, -0.3, 0.14); s.ring(0.3, -0.52, 0.14); }
        I::Fang => { s.path(&[[-0.4, -0.6], [-0.2, 0.2], [0.3, 0.74]]); s.path(&[[0.3, -0.6], [0.4, 0.1], [0.3, 0.74]]); s.path(&[[-0.4, -0.6], [-0.06, -0.7], [0.3, -0.6]]); s.shade(&[[0.0, -0.56], [0.28, -0.56], [0.36, 0.1], [0.28, 0.6]], 0.08); }
        I::Egg => { s.lp(&[[0.0, -0.72], [0.4, -0.3], [0.5, 0.3], [0.0, 0.7], [-0.5, 0.3], [-0.4, -0.3]]); s.shade(&[[0.1, -0.5], [0.4, -0.2], [0.44, 0.3], [0.1, 0.6]], 0.09); s.ground(-0.6, 0.6, 0.74); }
        I::Meat => { s.lp(&[[-0.6, -0.1], [-0.2, -0.56], [0.4, -0.5], [0.6, 0.0], [0.2, 0.5], [-0.4, 0.4]]); s.ring(-0.04, -0.06, 0.16); s.poly(&[[0.5, 0.3], [0.74, 0.6]], false); s.ring(0.78, 0.66, 0.08); s.shade(&[[0.14, -0.4], [0.54, 0.0], [0.2, 0.44], [0.14, 0.1]], 0.09); }
        I::Fish => { s.path(&[[-0.74, 0.0], [-0.3, -0.4], [0.3, -0.3], [0.5, 0.0]]); s.path(&[[-0.74, 0.0], [-0.3, 0.4], [0.3, 0.3], [0.5, 0.0]]); s.poly(&[[0.5, 0.0], [0.8, -0.34], [0.72, 0.0], [0.8, 0.34]], true); s.dot(-0.44, -0.08, 0.07); s.path(&[[-0.2, -0.3], [-0.1, 0.0], [-0.2, 0.3]]); }
        I::Bread => crate::sketch::bread(s),
        I::Grain => { s.path(&[[0.0, 0.76], [0.02, 0.0], [0.0, -0.4]]); for k in 0..4 { let y = -0.56 + k as f32 * 0.22; s.lp(&[[0.0, y], [-0.26, y - 0.16], [-0.04, y - 0.26]]); s.lp(&[[0.0, y], [0.26, y - 0.16], [0.04, y - 0.26]]); } }
        I::Root => { s.path(&[[-0.2, -0.36], [-0.44, 0.0], [-0.1, 0.5], [0.06, 0.78]]); s.path(&[[0.3, -0.36], [0.46, 0.0], [0.2, 0.5], [0.06, 0.78]]); s.path(&[[-0.2, -0.36], [0.06, -0.46], [0.3, -0.36]]); s.path(&[[0.0, -0.44], [-0.2, -0.74]]); s.path(&[[0.08, -0.44], [0.3, -0.78]]); s.path(&[[-0.2, 0.3], [-0.4, 0.44]]); }
        I::Berry => { s.ring(-0.26, 0.26, 0.3); s.ring(0.3, 0.3, 0.28); s.ring(0.04, -0.14, 0.26); s.path(&[[0.04, -0.4], [0.1, -0.62], [0.36, -0.74]]); s.lp(&[[0.1, -0.62], [-0.2, -0.78], [-0.16, -0.54]]); }
        I::Gourd => { s.path(&[[-0.14, -0.4], [-0.3, -0.16], [-0.14, 0.0], [-0.56, 0.3], [-0.4, 0.64], [0.0, 0.74], [0.4, 0.64], [0.56, 0.3], [0.14, 0.0], [0.3, -0.16], [0.14, -0.4]]); s.path(&[[-0.14, -0.4], [0.0, -0.46], [0.14, -0.4]]); s.path(&[[0.0, -0.46], [0.06, -0.7], [0.24, -0.76]]); s.shade(&[[0.1, 0.06], [0.52, 0.32], [0.38, 0.6], [0.1, 0.68]], 0.09); }
        I::Seed => { s.lp(&[[-0.2, 0.4], [-0.3, 0.1], [0.0, -0.1], [0.3, 0.1], [0.2, 0.4], [0.0, 0.5]]); s.path(&[[0.0, -0.1], [0.04, -0.4], [-0.1, -0.66]]); s.lp(&[[-0.1, -0.66], [-0.4, -0.7], [-0.3, -0.44]]); }
        I::Orb => { s.ring(0.0, 0.0, 0.56); s.path(&[[-0.3, -0.2], [-0.16, -0.36], [0.04, -0.4]]); for a in [0.4f32, 1.9, 3.3, 4.8] { s.poly(&[[a.cos() * 0.66, a.sin() * 0.66], [a.cos() * 0.8, a.sin() * 0.8]], false); } }
        I::Stone => crate::sketch::stone(s),
        I::Tuft => { for (x, a) in [(-0.4f32, -0.3f32), (-0.14, -0.1), (0.12, 0.1), (0.38, 0.3)] { s.path(&[[x, 0.6], [x + a * 0.6, 0.0], [x + a * 1.4, -0.6]]); } s.path(&[[-0.5, 0.4], [0.0, 0.3], [0.5, 0.4]]); s.path(&[[-0.5, 0.52], [0.0, 0.42], [0.5, 0.52]]); }
        I::Lump => { s.lp(&[[-0.6, 0.3], [-0.5, -0.2], [-0.1, -0.5], [0.4, -0.4], [0.66, 0.0], [0.5, 0.44], [-0.1, 0.5]]); s.path(&[[-0.3, -0.1], [0.0, -0.2], [0.2, 0.0]]); s.shade(&[[0.1, -0.3], [0.6, 0.0], [0.46, 0.4], [0.1, 0.44]], 0.09); }
        I::Torch => { s.poly(&[[-0.16, 0.76], [-0.12, -0.1], [0.14, -0.1], [0.1, 0.76]], true); s.path(&[[-0.2, -0.14], [-0.3, -0.44], [0.0, -0.8], [0.3, -0.44], [0.2, -0.14]]); s.path(&[[-0.06, -0.2], [0.0, -0.5], [0.08, -0.2]]); s.poly(&[[-0.2, -0.12], [0.2, -0.12]], false); }
        I::Lantern => { s.poly(&[[-0.36, -0.3], [0.36, -0.3], [0.4, 0.6], [-0.4, 0.6]], true); s.poly(&[[-0.26, -0.3], [0.0, -0.56], [0.26, -0.3]], false); s.ring(0.0, -0.68, 0.12); s.path(&[[-0.06, 0.4], [0.0, 0.0], [0.08, 0.4]]); s.poly(&[[-0.44, 0.6], [0.44, 0.6], [0.36, 0.74], [-0.36, 0.74]], true); }
        I::Bell => crate::sketch::bell(s),
        I::Key => { s.ring(-0.4, -0.4, 0.26); s.poly(&[[-0.2, -0.2], [0.6, 0.6]], false); s.poly(&[[0.34, 0.34], [0.5, 0.18]], false); s.poly(&[[0.5, 0.5], [0.66, 0.34]], false); s.ring(-0.4, -0.4, 0.1); }
        I::Horn => { s.path(&[[-0.7, 0.3], [-0.2, 0.36], [0.3, 0.06], [0.6, -0.6]]); s.path(&[[-0.7, 0.3], [-0.3, 0.0], [0.2, -0.3], [0.6, -0.6]]); s.lp(&[[-0.7, 0.3], [-0.6, 0.0], [-0.74, -0.06], [-0.84, 0.2]]); }
        I::Drum => { s.lp(&[[-0.56, -0.36], [0.0, -0.5], [0.56, -0.36], [0.0, -0.22]]); s.poly(&[[-0.56, -0.36], [-0.5, 0.44]], false); s.poly(&[[0.56, -0.36], [0.5, 0.44]], false); s.path(&[[-0.5, 0.44], [0.0, 0.6], [0.5, 0.44]]); s.poly(&[[-0.54, -0.3], [-0.26, 0.5], [0.0, -0.2], [0.26, 0.5], [0.54, -0.3]], false); }
        I::Flute => { s.poly(&[[-0.7, 0.5], [0.6, -0.6], [0.7, -0.48], [-0.6, 0.62]], true); for t in [0.3f32, 0.45, 0.6, 0.75] { s.dot(-0.65 + 1.3 * t, 0.56 - 1.1 * t, 0.06); } }
        I::Net => { s.lp(&[[-0.6, -0.5], [0.6, -0.5], [0.5, 0.5], [0.0, 0.72], [-0.5, 0.5]]); for k in 0..3 { let x = -0.3 + k as f32 * 0.3; s.poly(&[[x, -0.5], [x * 0.8, 0.62]], false); } for y in [-0.2f32, 0.14] { s.path(&[[-0.58, y], [0.0, y + 0.1], [0.58, y]]); } }
        I::Bomb => { s.ring(-0.06, 0.14, 0.5); s.poly(&[[0.16, -0.36], [0.34, -0.5]], false); s.path(&[[0.34, -0.5], [0.5, -0.74], [0.7, -0.6]]); for a in [-0.4f32, 0.5, 1.4] { s.poly(&[[0.7 + a.cos() * 0.06, -0.6 + a.sin() * 0.06], [0.7 + a.cos() * 0.2, -0.6 + a.sin() * 0.2]], false); } s.shade(&[[0.0, -0.2], [0.36, 0.0], [0.3, 0.44], [0.0, 0.58]], 0.09); }
        I::Crown => { s.poly(&[[-0.6, 0.4], [-0.66, -0.36], [-0.3, 0.0], [0.0, -0.56], [0.3, 0.0], [0.66, -0.36], [0.6, 0.4]], true); s.poly(&[[-0.62, 0.2], [0.62, 0.2]], false); s.dot(0.0, -0.62, 0.08); s.dot(-0.66, -0.42, 0.07); s.dot(0.66, -0.42, 0.07); }
        I::Pouch => { s.path(&[[-0.2, -0.36], [-0.6, 0.1], [-0.4, 0.62], [0.0, 0.72], [0.4, 0.62], [0.6, 0.1], [0.2, -0.36]]); s.path(&[[-0.3, -0.36], [0.0, -0.28], [0.3, -0.36]]); s.path(&[[-0.2, -0.36], [-0.36, -0.66], [0.0, -0.5], [0.36, -0.66], [0.2, -0.36]]); s.path(&[[0.1, -0.3], [0.3, -0.1], [0.24, 0.1]]); s.shade(&[[0.1, -0.2], [0.54, 0.12], [0.36, 0.58], [0.1, 0.66]], 0.09); }
        I::Hook => { s.path(&[[0.1, -0.76], [0.1, 0.2], [-0.1, 0.6], [-0.44, 0.44], [-0.4, 0.1]]); s.poly(&[[-0.4, 0.1], [-0.24, 0.26]], false); s.ring(0.1, -0.66, 0.1); }
        I::Shell => { s.path(&[[-0.7, 0.3], [-0.5, -0.3], [0.0, -0.56], [0.5, -0.3], [0.7, 0.3]]); s.path(&[[-0.7, 0.3], [0.0, 0.5], [0.7, 0.3]]); for x in [-0.36f32, 0.0, 0.36] { s.path(&[[x * 0.3, 0.44], [x * 0.8, -0.1], [x, -0.44]]); } }
        I::Drop => { s.path(&[[0.0, -0.74], [-0.44, 0.1], [-0.3, 0.56], [0.0, 0.7], [0.3, 0.56], [0.44, 0.1], [0.0, -0.74]]); s.path(&[[-0.2, 0.2], [-0.14, 0.42], [0.0, 0.5]]); }
    }
}
