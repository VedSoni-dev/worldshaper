//! Small models of things: blocks, items, spells, buildings. One model serves the icon, the hand, the ground and the air.
//! Every model fits a unit cube centred on the origin, upright along +Y, front towards +Z.
use super::*;
use std::f32::consts::PI;

/// Item silhouettes. Chosen by `ItemDef::icon`, else by key, else by role.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Sil { Pick, Axe, Spade, Sickle, Hoe, Blade, Spear, Maul, Bow, Arrow, Sling, Shield, Helm, Vest, Leggings, Boots, Bucket, Book, Stick, Cord, Ingot, Dust, Gem, Feather, Hide, Bone, Fang, Egg, Meat, Fish, Bread, Grain, Root, Berry, Gourd, Comb, Bowl, Seed, Striker, Orb, Stone, Tuft, Lump,
    Rod, Tap, Rammer, Lens, Bar, Fork, Chisel, Pan, Scythe, Plough, Dagger, Billhook, Flail, Harpoon, Torch, Crook, Pipe, Flute, Whistle, Dart, Staff, Wand, Whip, Cap, Mask, Crown, Wreath, Hood, Coat, Cloak, Apron, Floats, Belt,
    Snowshoe, Skate, Mirror, Locket, Jar, Pot, Nail, Pouch, Bottle, Flask, Censer, Goad, Collar, Saddle, Boat, Horn, Drum, Lyre, Harp, Bell, Chime, Gong, Bolas, Net, Puff, Snare, Trap, Caltrop, Bomb, Decoy, Drop, Shell, Kite, Hook,
    Cloth, Wisp, Scroll, Bellows, Skewer, Pack, Key, Lantern, Compass }
/// Exact `ItemDef::icon` keys. Content may use any of these; anything else falls back to the item key, then the role.
pub const ICONS: &[(&str, Sil)] = &[
    ("pick", Sil::Pick), ("axe", Sil::Axe), ("spade", Sil::Spade), ("sickle", Sil::Sickle), ("hoe", Sil::Hoe), ("blade", Sil::Blade), ("spear", Sil::Spear), ("maul", Sil::Maul), ("hammer", Sil::Maul), ("bow", Sil::Bow), ("arrow", Sil::Arrow),
    ("sling", Sil::Sling), ("shield", Sil::Shield), ("helm", Sil::Helm), ("vest", Sil::Vest), ("leggings", Sil::Leggings), ("boots", Sil::Boots), ("bucket", Sil::Bucket), ("book", Sil::Book), ("stick", Sil::Stick), ("cord", Sil::Cord),
    ("ingot", Sil::Ingot), ("dust", Sil::Dust), ("gem", Sil::Gem), ("shard", Sil::Gem), ("crystal", Sil::Gem), ("feather", Sil::Feather), ("hide", Sil::Hide), ("bone", Sil::Bone), ("fang", Sil::Fang), ("egg", Sil::Egg), ("meat", Sil::Meat),
    ("fish", Sil::Fish), ("bread", Sil::Bread), ("loaf", Sil::Bread), ("grain", Sil::Grain), ("root", Sil::Root), ("berry", Sil::Berry), ("gourd", Sil::Gourd), ("comb", Sil::Comb), ("bowl", Sil::Bowl), ("seed", Sil::Seed), ("striker", Sil::Striker),
    ("orb", Sil::Orb), ("stone", Sil::Stone), ("pebble", Sil::Stone), ("tuft", Sil::Tuft), ("lump", Sil::Lump),
    ("rod", Sil::Rod), ("tap", Sil::Tap), ("rammer", Sil::Rammer), ("lens", Sil::Lens), ("bar", Sil::Bar), ("fork", Sil::Fork), ("chisel", Sil::Chisel), ("pan", Sil::Pan), ("scythe", Sil::Scythe), ("plough", Sil::Plough), ("dagger", Sil::Dagger),
    ("billhook", Sil::Billhook), ("flail", Sil::Flail), ("harpoon", Sil::Harpoon), ("torch", Sil::Torch), ("crook", Sil::Crook), ("pipe", Sil::Pipe), ("flute", Sil::Flute), ("whistle", Sil::Whistle), ("dart", Sil::Dart), ("staff", Sil::Staff),
    ("wand", Sil::Wand), ("whip", Sil::Whip), ("cap", Sil::Cap), ("mask", Sil::Mask), ("crown", Sil::Crown), ("wreath", Sil::Wreath), ("hood", Sil::Hood), ("coat", Sil::Coat), ("cloak", Sil::Cloak), ("apron", Sil::Apron), ("floats", Sil::Floats),
    ("belt", Sil::Belt), ("snowshoe", Sil::Snowshoe), ("skate", Sil::Skate), ("mirror", Sil::Mirror), ("locket", Sil::Locket), ("jar", Sil::Jar), ("pot", Sil::Pot), ("nail", Sil::Nail), ("pouch", Sil::Pouch), ("bottle", Sil::Bottle), ("flask", Sil::Flask),
    ("censer", Sil::Censer), ("goad", Sil::Goad), ("collar", Sil::Collar), ("saddle", Sil::Saddle), ("boat", Sil::Boat), ("horn", Sil::Horn), ("drum", Sil::Drum), ("lyre", Sil::Lyre), ("harp", Sil::Harp), ("bell", Sil::Bell), ("chime", Sil::Chime),
    ("gong", Sil::Gong), ("bolas", Sil::Bolas), ("net", Sil::Net), ("puff", Sil::Puff), ("snare", Sil::Snare), ("trap", Sil::Trap), ("caltrop", Sil::Caltrop), ("bomb", Sil::Bomb), ("decoy", Sil::Decoy), ("drop", Sil::Drop), ("shell", Sil::Shell),
    ("kite", Sil::Kite), ("hook", Sil::Hook), ("cloth", Sil::Cloth), ("wisp", Sil::Wisp), ("scroll", Sil::Scroll), ("bellows", Sil::Bellows), ("skewer", Sil::Skewer), ("pack", Sil::Pack), ("key", Sil::Key), ("lantern", Sil::Lantern), ("compass", Sil::Compass),
];
/// Words looked for inside an item key when it has no `icon`.
const NAMES: &[(&str, Sil)] = &[
    ("pick", Sil::Pick), ("axe", Sil::Axe), ("spade", Sil::Spade), ("shovel", Sil::Spade), ("sickle", Sil::Sickle), ("hoe", Sil::Hoe), ("blade", Sil::Blade), ("sword", Sil::Blade), ("knife", Sil::Dagger), ("dagger", Sil::Dagger),
    ("spear", Sil::Spear), ("maul", Sil::Maul), ("hammer", Sil::Maul), ("club", Sil::Maul), ("bow", Sil::Bow), ("arrow", Sil::Arrow), ("sling", Sil::Sling), ("shield", Sil::Shield), ("helm", Sil::Helm), ("hat", Sil::Cap),
    ("vest", Sil::Vest), ("chest", Sil::Vest), ("legging", Sil::Leggings), ("boot", Sil::Boots), ("bucket", Sil::Bucket), ("book", Sil::Book), ("stick", Sil::Stick), ("cord", Sil::Cord), ("rope", Sil::Cord),
    ("ingot", Sil::Ingot), ("bellmetal", Sil::Ingot), ("russet", Sil::Ingot), ("wen", Sil::Ingot), ("harrow", Sil::Ingot), ("dust", Sil::Dust), ("pinch", Sil::Dust), ("char", Sil::Stone), ("keening", Sil::Gem), ("gem", Sil::Gem), ("shard", Sil::Gem),
    ("feather", Sil::Feather), ("hide", Sil::Hide), ("bone", Sil::Bone), ("fang", Sil::Fang), ("egg", Sil::Egg), ("meat", Sil::Meat), ("fish", Sil::Fish), ("bread", Sil::Bread), ("hullgrain", Sil::Grain), ("grain", Sil::Grain),
    ("knobroot", Sil::Root), ("root", Sil::Root), ("berry", Sil::Berry), ("gourd", Sil::Gourd), ("comb", Sil::Comb), ("stew", Sil::Bowl), ("bowl", Sil::Bowl), ("seed", Sil::Seed), ("striker", Sil::Striker), ("essence", Sil::Orb), ("orb", Sil::Orb),
    ("focus", Sil::Stone), ("chert", Sil::Stone), ("stone", Sil::Stone), ("resin", Sil::Gem), ("wool", Sil::Tuft), ("fiber", Sil::Tuft), ("tuft", Sil::Tuft),
];
pub fn silhouette(d: &ItemDef) -> Sil {
    if d.icon.is_some() { let k = d.icon.as_str(); if let Some(s) = ICONS.iter().find(|(n, _)| *n == k) { return s.1; } }
    // "seed" and "bucket" suffixes win over the crop or liquid they are named after
    let key = d.key.as_str();
    if key.ends_with("_seed") { return Sil::Seed; }
    if let Some(s) = ICONS.iter().find(|(n, _)| *n == key).or_else(|| NAMES.iter().find(|(n, _)| key.contains(n))) { return s.1; }
    match (d.role, d.tool, d.slot) {
        (_, ToolClass::Mine, _) => Sil::Pick, (_, ToolClass::Chop, _) => Sil::Axe, (_, ToolClass::Dig, _) => Sil::Spade, (_, ToolClass::Cut, _) => Sil::Sickle,
        (_, _, ArmorSlot::Head) => Sil::Helm, (_, _, ArmorSlot::Chest) => Sil::Vest, (_, _, ArmorSlot::Legs) => Sil::Leggings, (_, _, ArmorSlot::Feet) => Sil::Boots,
        (ItemRole::Weapon, ..) => Sil::Blade, (ItemRole::Tool, ..) => Sil::Maul, (ItemRole::Food, ..) => Sil::Bread, (ItemRole::Seed, ..) => Sil::Seed, (ItemRole::Bucket, ..) => Sil::Bucket, (ItemRole::Book, ..) => Sil::Book,
        (ItemRole::Focus, ..) => Sil::Stone, (ItemRole::Essence, ..) => Sil::Orb, (ItemRole::Ammo, ..) => Sil::Arrow, (ItemRole::Bow, ..) => Sil::Bow, (ItemRole::Shield, ..) => Sil::Shield, (ItemRole::Armor, ..) => Sil::Vest,
        _ => Sil::Lump,
    }
}
impl Sil {
    /// Long things held by a handle.
    pub fn is_tool(self) -> bool { matches!(self, Sil::Pick | Sil::Axe | Sil::Spade | Sil::Sickle | Sil::Hoe | Sil::Blade | Sil::Spear | Sil::Maul | Sil::Bow | Sil::Stick | Sil::Arrow | Sil::Bone | Sil::Rod | Sil::Rammer | Sil::Bar | Sil::Fork | Sil::Chisel | Sil::Scythe
        | Sil::Plough | Sil::Dagger | Sil::Billhook | Sil::Flail | Sil::Harpoon | Sil::Torch | Sil::Crook | Sil::Staff | Sil::Wand | Sil::Goad | Sil::Dart | Sil::Skewer | Sil::Key | Sil::Nail | Sil::Whip | Sil::Lens | Sil::Mirror) }
}

const WOOD: u32 = 0x8A6A48; const WOOD_D: u32 = 0x6B4F35; const CORD: u32 = 0xCDBE9A;

/// Any thing as a model.
pub fn thing(b: &mut Builder, reg: &Registry, t: Thing, sil: Sil, seed: u32) {
    match t.kind {
        ThingKind::Block => match reg.block_by_key(t.key) { Some(d) => block(b, d, reg.bprops(reg.block_id(t.key))), None => b.put(bx([0.0; 3], [0.8; 3], 0x9A9488).r(0.3)) },
        ThingKind::Item => { let d = reg.item(t.key); let look = d.map(|d| d.look).unwrap_or_default(); let glow = d.map(|d| d.props.get(Prop::Glow)).unwrap_or(0);
            // items that place a block and have no silhouette of their own look like that block
            if let Some(bd) = d.filter(|d| d.places.is_some() && sil == Sil::Lump).and_then(|d| reg.block_by_key(d.places)) { b.at_s(Vec3::ZERO, Quat::IDENTITY, 0.8, |b| block(b, bd, &bd.props)); } else { item(b, sil, &look, glow, seed) } },
        ThingKind::Creature => if let Some(d) = reg.species(t.key) {
            let pal = body::Pal::of(d, &d.props); let dm = body::dims(&d.body); let s = 0.92 / dm.max_element().max(0.3);
            b.glow = pal.glow;
            b.at_s(v3(0.0, -dm.y * 0.5 * s, 0.0), Quat::IDENTITY, s, |b| body::creature(b, &d.body, &pal, &Pose::still(seed, 0.6)));
        },
        ThingKind::Spell => { let c = reg.spell(t.key).map(|s| s.color).filter(|c| c & 0xFFFFFF != 0).unwrap_or(0x6FC7B5); let k = (t.key.stable_hash() % 200) as f32 / 100.0 - 1.0;
            b.put(bx([0.0; 3], [0.62; 3], darken(c, 0.45)).r(1.0).fl(F_GLOSS));
            b.put(dc([0.0, 0.0, 0.33], 0.4, 0.4, SH_RUNE, lighten(c, 0.3)).pr(k, 0.0, 0.0, 0.0).em(200));
            for i in 0..3 { let a = i as f32 * 2.1 + k * 3.0; b.put(bx([a.cos() * 0.42, a.sin() * 0.42, 0.1], [0.08; 3], lighten(c, 0.5)).r(1.0).em(220)); } },
        ThingKind::Building => {
            b.put(bx([0.0, -0.2, 0.0], [0.72, 0.5, 0.6], 0xC9B38C).r(0.1).pat(Pattern::Planks, 0x9A8260, 50));
            for s in [-1.0f32, 1.0] { b.put(bx([s * 0.2, 0.19, 0.0], [0.56, 0.1, 0.72], 0xA5573E).r(0.2).rot(rz(-s * 0.72)).pat(Pattern::Tiles, 0x7C3F2E, 50)); }
            b.put(bx([0.0, -0.31, 0.3], [0.16, 0.28, 0.03], 0x5B4634).r(0.2)); b.put(bx([0.22, -0.12, 0.3], [0.13, 0.13, 0.03], 0xF4D58A).r(0.2).em(60));
            b.put(bx([-0.2, 0.36, -0.1], [0.11, 0.2, 0.11], 0x8D8579).r(0.1));
        },
    }
}

/// A block in its own shape with its painted colours.
pub fn block(b: &mut Builder, d: &BlockDef, props: &Props) {
    let l = &d.look; let em = (props.get(Prop::Glow) as u32 * 2).min(255) as u8; let base = l.base; let acc = l.accent;
    let gloss = if props.get(Prop::Fluid) > 50 || props.get(Prop::Opaque) < 50 || matches!(l.pattern, Pattern::Facets | Pattern::Frost) { F_GLOSS } else { 0 };
    let m = |p: P| p.pat(l.pattern, acc, l.contrast).em(em).fl(gloss);
    let leaf = |b: &mut Builder, at: [f32; 3], q: Quat, len: f32, w: f32, col: u32| b.at(at.into(), q, |b| b.put(bx([0.0, len * 0.5, 0.0], [w, len, 0.02], col).r(0.8).tp(0.25, AX_Y)));
    match d.shape {
        Shape::Cube | Shape::Liquid => {
            let h = if d.shape == Shape::Liquid { 0.86 } else { 1.0 };
            b.put(m(bx([0.0, (h - 1.0) * 0.5, 0.0], [1.0, h, 1.0], base).r(0.07)));
            if l.top & 0xFFFFFF != 0 && l.top != base { b.put(bx([0.0, 0.5 - 0.11, 0.0], [1.012, 0.22, 1.012], l.top).r(0.2).pat(l.pattern, mix(l.top, acc, 0.5), l.contrast).em(em)); }
        }
        Shape::Slab | Shape::Carpet => { let h = if d.shape == Shape::Slab { 0.5 } else { 0.12 }; b.put(m(bx([0.0, -0.5 + h * 0.5, 0.0], [1.0, h, 1.0], base).r(0.1))); }
        Shape::Stairs => { b.put(m(bx([0.0, -0.25, 0.0], [1.0, 0.5, 1.0], base).r(0.08))); b.put(m(bx([0.0, 0.25, -0.25], [1.0, 0.5, 0.5], base).r(0.08))); }
        Shape::Post => b.put(m(bx([0.0; 3], [0.3, 1.0, 0.3], base).r(0.2))),
        Shape::Fence => { b.put(m(bx([0.0; 3], [0.22, 1.0, 0.22], base).r(0.2))); for y in [0.22, -0.16] { b.put(m(bx([0.0, y, 0.0], [1.0, 0.13, 0.1], base).r(0.3))); } }
        Shape::Pane => { b.put(bx([0.0; 3], [1.0, 1.0, 0.1], base).r(0.1).fl(F_GLOSS).em(em)); b.put(bx([0.0; 3], [0.86, 0.86, 0.11], lighten(base, 0.35)).r(0.1).fl(F_GLOSS).em(em)); }
        Shape::Ladder => { for s in [-0.36, 0.36] { b.put(m(bx([s, 0.0, 0.0], [0.1, 1.0, 0.1], base).r(0.3))); } for i in 0..4 { b.put(m(bx([0.0, -0.36 + 0.24 * i as f32, 0.0], [0.7, 0.08, 0.08], acc).r(0.3))); } }
        Shape::Door => { b.put(m(bx([0.0; 3], [0.62, 1.0, 0.12], base).r(0.08))); b.put(bx([0.0, 0.2, 0.065], [0.4, 0.34, 0.02], darken(base, 0.18)).r(0.2)); b.put(bx([0.2, -0.05, 0.08], [0.07; 3], 0xD9B25C).r(1.0).fl(F_GLOSS)); }
        Shape::Torch => { b.put(bx([0.0, -0.16, 0.0], [0.13, 0.68, 0.13], WOOD).r(0.3)); let fc = if base & 0xFFFFFF != 0 { base } else { 0xF2A03A };
            b.put(bx([0.0, 0.26, 0.0], [0.24, 0.3, 0.24], fc).r(0.8).tp(0.35, AX_Y).em(220)); b.put(bx([0.0, 0.24, 0.0], [0.13, 0.2, 0.13], lighten(fc, 0.6)).r(0.8).em(255)); }
        Shape::Crystal => { for (x, z, h, a) in [(0.0f32, 0.0f32, 0.95f32, 0.0f32), (-0.24, 0.1, 0.6, 0.35), (0.25, -0.05, 0.7, -0.3), (0.05, 0.26, 0.45, 0.2)] {
            b.at(v3(x, -0.5, z), rz(a) * rx(a * 0.7), |b| b.put(bx([0.0, h * 0.5, 0.0], [0.24, h, 0.24], if a == 0.0 { base } else { mix(base, acc, 0.4) }).r(0.15).tp(0.25, AX_Y).fl(F_GLOSS).em(em.max(40)).pat(Pattern::Facets, lighten(base, 0.5), 50))); } }
        Shape::Lump => { b.put(m(bx([0.0, -0.14, 0.0], [0.84, 0.66, 0.8], base).r(0.8))); b.put(m(bx([0.2, 0.08, -0.1], [0.44, 0.44, 0.44], mix(base, acc, 0.3)).r(0.85))); }
        Shape::Mushroom => { b.put(bx([0.0, -0.22, 0.0], [0.2, 0.56, 0.2], lighten(acc, 0.5)).r(0.5).tp(0.8, AX_Y)); b.put(bx([0.0, 0.2, 0.0], [0.66, 0.34, 0.66], base).r(0.9).tp(0.55, AX_Y).em(em).pat(Pattern::Dots, lighten(acc, 0.6), 80)); }
        Shape::Tuft => for i in 0..6 { let a = i as f32 * 1.05; leaf(b, [a.cos() * 0.14, -0.5, a.sin() * 0.14], ry(a) * rx(0.3 + 0.08 * (i % 3) as f32), 0.5 + 0.1 * (i % 2) as f32, 0.1, if i % 2 == 0 { base } else { acc }); },
        Shape::Crop => for i in 0..3 { let x = -0.28 + 0.28 * i as f32; b.put(bx([x, -0.1, 0.0], [0.05, 0.8, 0.05], base).r(0.4)); b.put(bx([x, 0.3, 0.0], [0.13, 0.3, 0.13], acc).r(0.8).pat(Pattern::Scales, darken(acc, 0.25), 50));
            for s in [-1.0f32, 1.0] { leaf(b, [x, -0.2, 0.0], ry(i as f32) * rz(s * 0.8), 0.3, 0.09, base); } },
        Shape::Hanging => for i in 0..4 { let x = -0.3 + 0.2 * i as f32; let h = 0.5 + 0.14 * ((i * 7) % 3) as f32; b.put(bx([x, 0.5 - h * 0.5, 0.06 * (i % 2) as f32], [0.07, h, 0.07], base).r(0.5)); for k in 0..3 { leaf(b, [x, 0.4 - k as f32 * h * 0.3, 0.0], rz(if k % 2 == 0 { 1.2 } else { -1.2 }) * rx(PI), 0.16, 0.1, if k == 1 { acc } else { base }); } },
        Shape::Cross => {
            b.put(bx([0.0, -0.2, 0.0], [0.05, 0.6, 0.05], darken(base, 0.2)).r(0.4));
            for i in 0..4 { let a = i as f32 * 1.57 + 0.4; leaf(b, [0.0, -0.44 + 0.07 * i as f32, 0.0], ry(a) * rx(0.75), 0.36, 0.14, if i % 2 == 0 { base } else { mix(base, 0x1C1A26, 0.15) }); }
            // a bloom when the accent is a different hue from the leaves
            let diff = |s: u32| (((base >> s) & 255) as i32 - ((acc >> s) & 255) as i32).abs();
            if diff(16) + diff(8) + diff(0) > 90 { for i in 0..5 { let a = i as f32 * 1.2566; b.put(bx([a.cos() * 0.1, 0.16, a.sin() * 0.1], [0.14, 0.05, 0.14], acc).r(1.0).em(em)); } b.put(bx([0.0, 0.18, 0.0], [0.1, 0.07, 0.1], 0xE8C24A).r(1.0).em(em)); }
            else { leaf(b, [0.0, -0.2, 0.0], rx(0.1), 0.5, 0.13, acc); }
        }
    }
}

/// A bent rod: `n` segments from `at`, each turned by `bend` about Z, thickness tapering `w0` -> `w1`.
fn arc(b: &mut Builder, mut at: Xf, n: u32, bend: f32, seg: f32, w0: f32, w1: f32, col: u32) {
    for i in 0..n { at = at.then(Xf::new(rz(bend), Vec3::ZERO)); let (t, q) = (at.t, at.q); let w = w0 + (w1 - w0) * i as f32 / n.max(2) as f32; b.at(t, q, |b| b.put(bx([0.0, seg * 0.5, 0.0], [w, seg * 1.2, w * 0.9], col).r(0.6))); at = at.then(Xf::new(Quat::IDENTITY, v3(0.0, seg, 0.0))); }
}

/// An item silhouette. `look.base` is the working material, `look.accent` the trim.
pub fn item(b: &mut Builder, sil: Sil, look: &Look, glow: u8, seed: u32) {
    let (m, a) = (look.base, look.accent); let em = (glow as u32 * 2).min(255) as u8;
    let md = darken(m, 0.25); let ml = lighten(m, 0.3);
    let handle = |b: &mut Builder, len: f32| { b.put(bx([0.0, 0.0, 0.0], [0.075, len, 0.075], WOOD).r(0.5)); b.put(bx([0.0, -len * 0.5 + 0.05, 0.0], [0.09, 0.1, 0.09], WOOD_D).r(0.5).det()); };
    let metal = |p: P| p.fl(F_GLOSS).em(em);
    match sil {
        Sil::Pick => { handle(b, 0.92); b.put(metal(bx([0.0, 0.4, 0.0], [0.3, 0.11, 0.1], m).r(0.4)));
            for s in [-1.0f32, 1.0] { b.at(v3(s * 0.13, 0.4, 0.0), rz(-s * 0.42), |b| b.put(metal(bx([s * 0.16, 0.0, 0.0], [0.34, 0.09, 0.08], m).r(0.4).tp(0.2, AX_X).rot(if s < 0.0 { ry(PI) } else { Quat::IDENTITY })))); } }
        Sil::Axe => { handle(b, 0.92); b.put(metal(bx([0.03, 0.34, 0.0], [0.14, 0.16, 0.085], md).r(0.3))); b.put(metal(bx([0.2, 0.34, 0.0], [0.24, 0.2, 0.06], m).r(0.3).tp(1.75, AX_X))); b.put(metal(bx([0.325, 0.34, 0.0], [0.03, 0.36, 0.03], ml).r(0.5).det())); }
        Sil::Spade => { handle(b, 0.74); b.put(bx([0.0, -0.4, 0.0], [0.2, 0.06, 0.07], WOOD_D).r(0.5)); b.put(metal(bx([0.0, 0.5, 0.0], [0.26, 0.34, 0.045], m).r(0.5).tp(0.6, AX_Y))); b.put(metal(bx([0.0, 0.36, 0.0], [0.1, 0.1, 0.06], md).r(0.4).det())); }
        Sil::Sickle => { b.put(bx([0.0, -0.3, 0.0], [0.08, 0.36, 0.08], WOOD).r(0.5));
            let mut at = Xf::new(Quat::IDENTITY, v3(0.0, -0.12, 0.0));
            for i in 0..5 { at = at.then(Xf::new(rz(if i == 0 { 0.5 } else { -0.52 }), Vec3::ZERO)); let (t, q) = (at.t, at.q); let w = 0.1 - 0.015 * i as f32; b.at(t, q, |b| b.put(metal(bx([0.0, 0.1, 0.0], [w, 0.24, 0.035], m).r(0.5)))); at = at.then(Xf::new(Quat::IDENTITY, v3(0.0, 0.19, 0.0))); } }
        Sil::Hoe => { handle(b, 0.92); b.put(metal(bx([0.07, 0.43, 0.0], [0.2, 0.06, 0.06], md).r(0.4))); b.put(metal(bx([0.17, 0.35, 0.0], [0.05, 0.22, 0.2], m).r(0.3))); }
        Sil::Blade => { b.put(metal(bx([0.0, 0.14, 0.0], [0.12, 0.66, 0.035], m).r(0.5).tp(0.35, AX_Y))); b.put(metal(bx([0.0, 0.12, 0.0], [0.03, 0.56, 0.045], ml).r(0.5).det()));
            b.put(bx([0.0, -0.2, 0.0], [0.32, 0.06, 0.08], if a != m { a } else { md }).r(0.5).fl(F_GLOSS)); b.put(bx([0.0, -0.33, 0.0], [0.065, 0.22, 0.065], WOOD_D).r(0.5)); b.put(bx([0.0, -0.45, 0.0], [0.1; 3], if a != m { a } else { md }).r(0.9).fl(F_GLOSS)); }
        Sil::Spear => { b.put(bx([0.0, -0.06, 0.0], [0.06, 0.86, 0.06], WOOD).r(0.5)); b.put(metal(bx([0.0, 0.42, 0.0], [0.13, 0.22, 0.04], m).r(0.4).tp(0.1, AX_Y))); b.put(bx([0.0, 0.3, 0.0], [0.09, 0.05, 0.09], CORD).r(0.5).det()); }
        Sil::Maul => { handle(b, 0.9); b.put(metal(bx([0.0, 0.32, 0.0], [0.46, 0.28, 0.26], m).r(0.3).pat(look.pattern, a, look.contrast))); for s in [-1.0, 1.0] { b.put(metal(bx([s * 0.235, 0.32, 0.0], [0.03, 0.3, 0.28], md).r(0.3).det())); } }
        Sil::Bow => { let mut at = Xf::new(rz(0.62), v3(0.14, -0.46, 0.0));
            for i in 0..5 { let (t, q) = (at.t, at.q); let w = if i == 2 { 0.085 } else { 0.06 }; b.at(t, q, |b| b.put(bx([0.0, 0.1, 0.0], [w, 0.22, w * 0.8], if i == 2 { WOOD_D } else { m }).r(0.5))); at = at.then(Xf::new(rz(-0.31), v3(0.0, 0.19, 0.0))); }
            b.put(bx([0.14, 0.0, 0.0], [0.014, 0.9, 0.014], CORD).r(0.3)); }
        Sil::Arrow => { b.put(bx([0.0, 0.0, 0.0], [0.035, 0.84, 0.035], WOOD).r(0.5)); b.put(metal(bx([0.0, 0.45, 0.0], [0.1, 0.14, 0.03], m).r(0.3).tp(0.1, AX_Y))); for s in [-1.0f32, 1.0] { b.put(bx([s * 0.045, -0.36, 0.0], [0.07, 0.16, 0.012], if a != m { a } else { 0xEDE6D8 }).r(0.5).tp(0.4, AX_Y)); } }
        Sil::Sling => { b.put(bx([0.0, -0.26, 0.0], [0.26, 0.14, 0.12], m).r(0.8)); for s in [-1.0f32, 1.0] { b.put(bx([s * 0.16, 0.06, 0.0], [0.025, 0.62, 0.025], CORD).r(0.4).rot(rz(s * 0.22))); } b.put(bx([0.0, -0.2, 0.02], [0.13; 3], 0x8D8579).r(0.9)); }
        Sil::Shield => { b.put(bx([0.0, 0.0, 0.0], [0.72, 0.84, 0.1], md).r(0.5).tp(0.8, AX_Y).rot(rz(PI))); b.put(bx([0.0, 0.0, 0.02], [0.6, 0.72, 0.1], m).r(0.5).tp(0.8, AX_Y).rot(rz(PI)).pat(look.pattern, a, look.contrast)); b.put(bx([0.0, 0.04, 0.08], [0.18; 3], if a != m { a } else { ml }).r(1.0).fl(F_GLOSS)); }
        Sil::Helm => { b.put(metal(bx([0.0, 0.06, 0.0], [0.66, 0.56, 0.66], m).r(0.85).tp(0.8, AX_Y))); b.put(metal(bx([0.0, -0.19, 0.0], [0.72, 0.1, 0.72], md).r(0.5))); b.put(metal(bx([0.0, -0.1, 0.33], [0.08, 0.3, 0.05], md).r(0.4))); b.put(bx([0.0, 0.38, 0.0], [0.1, 0.1, 0.1], if a != m { a } else { ml }).r(0.9)); }
        Sil::Vest => { b.put(bx([0.0, -0.06, 0.0], [0.62, 0.7, 0.3], m).r(0.4).pat(look.pattern, a, look.contrast)); for s in [-1.0f32, 1.0] { b.put(bx([s * 0.36, 0.2, 0.0], [0.2, 0.22, 0.26], md).r(0.6)); } b.put(dc([0.0, 0.3, 0.154], 0.14, 0.1, SH_DISC, darken(m, 0.6))); b.put(bx([0.0, -0.34, 0.0], [0.64, 0.08, 0.32], if a != m { a } else { md }).r(0.4)); }
        Sil::Leggings => { b.put(bx([0.0, 0.3, 0.0], [0.56, 0.22, 0.28], md).r(0.4)); for s in [-1.0f32, 1.0] { b.put(bx([s * 0.15, -0.12, 0.0], [0.25, 0.7, 0.27], m).r(0.4).tp(0.85, AX_Y).rot(rz(PI)).pat(look.pattern, a, look.contrast)); } }
        Sil::Boots => for s in [-1.0f32, 1.0] { b.put(bx([s * 0.2, 0.02, -0.06], [0.24, 0.5, 0.26], m).r(0.4)); b.put(bx([s * 0.2, -0.26, 0.06], [0.26, 0.2, 0.46], m).r(0.5)); b.put(bx([s * 0.2, -0.36, 0.06], [0.28, 0.06, 0.48], md).r(0.3)); b.put(bx([s * 0.2, 0.24, -0.06], [0.26, 0.08, 0.28], if a != m { a } else { ml }).r(0.4)); },
        Sil::Bucket => { b.put(metal(bx([0.0, -0.08, 0.0], [0.62, 0.62, 0.62], m).r(0.35).tp(0.72, AX_Y).rot(rz(PI)))); b.put(metal(bx([0.0, 0.22, 0.0], [0.66, 0.06, 0.66], md).r(0.5)));
            let fill = if look.top & 0xFFFFFF != 0 { look.top } else if a != m && a != Look::default().accent { a } else { darken(m, 0.55) };
            b.put(bx([0.0, 0.23, 0.0], [0.54, 0.05, 0.54], fill).r(0.5).fl(F_GLOSS).em(em));
            for s in [-1.0f32, 1.0] { b.put(metal(bx([s * 0.3, 0.36, 0.0], [0.03, 0.3, 0.03], md).r(0.4).rot(rz(s * 0.5)))); } b.put(metal(bx([0.0, 0.48, 0.0], [0.34, 0.03, 0.03], md).r(0.4))); }
        Sil::Book => { b.put(bx([0.0, 0.0, 0.0], [0.56, 0.72, 0.16], m).r(0.2)); b.put(bx([0.035, 0.0, 0.0], [0.5, 0.64, 0.12], 0xEDE6D6).r(0.1)); b.put(bx([-0.26, 0.0, 0.0], [0.06, 0.74, 0.18], md).r(0.3));
            b.put(bx([0.0, 0.0, 0.065], [0.56, 0.72, 0.03], m).r(0.2)); b.put(dc([0.02, 0.04, 0.084], 0.14, 0.14, SH_RUNE, if a != m { a } else { 0xF0B45C }).pr(hash01(seed) * 2.0 - 1.0, 0.0, 0.0, 0.0).em(em)); }
        Sil::Stick => { b.put(bx([0.0, 0.0, 0.0], [0.08, 0.9, 0.08], m).r(0.5).tp(0.8, AX_Y)); b.at(v3(0.0, 0.12, 0.0), rz(-0.8), |b| b.put(bx([0.0, 0.1, 0.0], [0.05, 0.22, 0.05], md).r(0.5))); }
        Sil::Cord => { for i in 0..3 { b.put(bx([0.0, -0.18 + 0.15 * i as f32, 0.0], [0.6 - 0.04 * i as f32, 0.17, 0.6 - 0.04 * i as f32], if i % 2 == 0 { m } else { md }).r(0.95)); } b.put(bx([0.3, -0.3, 0.1], [0.3, 0.07, 0.07], m).r(0.6).rot(ry(0.5))); }
        Sil::Ingot => { b.put(metal(bx([0.0, -0.1, 0.06], [0.7, 0.24, 0.34], m).r(0.3).tp(0.78, AX_Y))); b.put(metal(bx([0.04, 0.12, -0.04], [0.62, 0.22, 0.3], ml).r(0.3).tp(0.78, AX_Y).rot(ry(0.3)))); }
        Sil::Dust => { for (x, z, s) in [(0.0f32, 0.0f32, 0.5f32), (-0.22, 0.08, 0.3), (0.2, 0.1, 0.26), (0.05, -0.2, 0.3)] { b.put(bx([x, -0.3 + s * 0.3, z], [s, s * 0.6, s], if s > 0.4 { m } else { ml }).r(0.9).tp(0.5, AX_Y).em(em).pat(Pattern::Grain, a, 50)); } b.put(dc([0.2, 0.2, 0.2], 0.09, 0.09, SH_STAR, lighten(m, 0.7)).em(em.max(80))); }
        Sil::Gem => { for (x, h, an) in [(0.0f32, 0.86f32, 0.0f32), (-0.22, 0.5, 0.4), (0.2, 0.56, -0.35)] { b.at(v3(x, -0.42, 0.0), rz(an), |b| { b.put(bx([0.0, h * 0.42, 0.0], [0.26, h * 0.84, 0.24], if an == 0.0 { m } else { mix(m, a, 0.4) }).r(0.15).tp(0.3, AX_Y).fl(F_GLOSS).em(em.max(30)).pat(Pattern::Facets, lighten(m, 0.5), 45)); }); } }
        Sil::Feather => { b.at(Vec3::ZERO, rz(-0.5), |b| { b.put(bx([0.0, -0.1, 0.0], [0.03, 0.9, 0.03], 0xEDE6D8).r(0.4)); b.put(dc([0.0, 0.12, 0.0], 0.17, 0.4, SH_LEAF, m)); b.put(dc([0.0, 0.12, 0.004], 0.08, 0.34, SH_LEAF, if a != m { a } else { ml })); }); }
        Sil::Hide => { b.put(bx([0.0, 0.0, 0.0], [0.66, 0.74, 0.07], m).r(0.5).pat(look.pattern, a, look.contrast).fl(F_FUR)); for (x, y) in [(-0.33f32, 0.3f32), (0.33, 0.3), (-0.33, -0.3), (0.33, -0.3)] { b.put(bx([x, y, 0.0], [0.24, 0.18, 0.06], m).r(0.7).fl(F_FUR)); } b.put(bx([0.0, 0.42, 0.0], [0.2, 0.2, 0.06], md).r(0.7)); }
        Sil::Bone => { b.at(Vec3::ZERO, rz(-0.6), |b| { b.put(bx([0.0, 0.0, 0.0], [0.11, 0.66, 0.11], m).r(0.6)); for y in [-0.36f32, 0.36] { for s in [-1.0f32, 1.0] { b.put(bx([s * 0.075, y, 0.0], [0.17; 3], m).r(1.0)); } } }); }
        Sil::Fang => { let mut at = Xf::new(rz(0.5), v3(0.12, -0.36, 0.0)); for i in 0..4 { let (t, q) = (at.t, at.q); let w = 0.26 - 0.065 * i as f32; b.at(t, q, |b| b.put(bx([0.0, 0.11, 0.0], [w, 0.27, w * 0.8], if i == 0 { md } else { m }).r(0.6))); at = at.then(Xf::new(rz(-0.3), v3(0.0, 0.2, 0.0))); } }
        Sil::Egg => { b.put(bx([0.0, 0.0, 0.0], [0.56, 0.74, 0.56], m).r(1.0).tp(0.7, AX_Y).pat(Pattern::Dots, a, look.contrast).fl(F_GLOSS).em(em)); }
        Sil::Meat => { b.at(Vec3::ZERO, rz(0.6), |b| { b.put(bx([0.0, 0.08, 0.0], [0.5, 0.56, 0.3], m).r(0.85).pat(Pattern::Veins, lighten(m, 0.45), 55)); b.put(bx([0.0, -0.3, 0.0], [0.1, 0.4, 0.1], 0xEFE6D2).r(0.6)); for s in [-1.0f32, 1.0] { b.put(bx([s * 0.06, -0.5, 0.0], [0.13; 3], 0xEFE6D2).r(1.0)); } }); }
        Sil::Fish => { b.at(Vec3::ZERO, rz(0.3), |b| { b.put(bx([0.06, 0.0, 0.0], [0.6, 0.32, 0.14], m).r(0.9).tp(0.6, AX_X).rot(ry(PI)).pat(Pattern::Scales, a, look.contrast)); b.put(bx([-0.34, 0.0, 0.0], [0.2, 0.34, 0.04], if a != m { a } else { md }).r(0.5).tp(0.3, AX_X)); b.put(bx([0.06, 0.19, 0.0], [0.2, 0.1, 0.03], if a != m { a } else { md }).r(0.5)); b.put(dc([0.24, 0.04, 0.074], 0.04, 0.04, SH_EYE, 0x1D1A24)); }); }
        Sil::Bread => { b.put(bx([0.0, -0.06, 0.0], [0.76, 0.4, 0.44], m).r(0.9)); b.put(bx([0.0, 0.02, 0.0], [0.7, 0.3, 0.4], lighten(m, 0.12)).r(0.9)); for i in -1..=1 { b.put(bx([i as f32 * 0.19, 0.16, 0.0], [0.05, 0.04, 0.3], darken(m, 0.3)).r(0.5).rot(ry(0.5)).det()); } }
        Sil::Grain => { for (x, an) in [(-0.14f32, 0.25f32), (0.0, 0.0), (0.15, -0.3)] { b.at(v3(x, -0.46, 0.0), rz(an), |b| { b.put(bx([0.0, 0.3, 0.0], [0.03, 0.6, 0.03], darken(m, 0.2)).r(0.4)); b.put(bx([0.0, 0.7, 0.0], [0.12, 0.34, 0.1], m).r(0.8).tp(0.5, AX_Y).pat(Pattern::Scales, a, 55)); }); } }
        Sil::Root => { b.put(bx([0.0, -0.08, 0.0], [0.4, 0.6, 0.38], m).r(0.85).tp(0.35, AX_Y).rot(rz(PI)).pat(Pattern::Strata, a, look.contrast / 2)); for (i, an) in [-0.5f32, 0.0, 0.5].into_iter().enumerate() { b.at(v3(0.0, 0.2, 0.0), rz(an), |b| b.put(dc([0.0, 0.2, 0.01 * i as f32], 0.09, 0.22, SH_LEAF, if i == 1 { 0x6F9A54 } else { 0x5B8748 }))); } }
        Sil::Berry => { for (x, y, z) in [(-0.15f32, -0.16f32, 0.05f32), (0.16, -0.12, 0.0), (0.0, 0.08, 0.06)] { b.put(bx([x, y, z], [0.3; 3], m).r(1.0).fl(F_GLOSS).em(em)); b.put(bx([x - 0.05, y + 0.07, z + 0.12], [0.06; 3], lighten(m, 0.6)).r(1.0).det()); } b.at(v3(0.02, 0.2, 0.0), rz(-0.7), |b| b.put(dc([0.0, 0.14, 0.02], 0.1, 0.16, SH_LEAF, 0x5F8F4E))); b.put(bx([0.0, 0.26, 0.0], [0.03, 0.14, 0.03], WOOD_D).r(0.4)); }
        Sil::Gourd => { b.put(bx([0.0, -0.1, 0.0], [0.72, 0.6, 0.72], m).r(0.95).pat(Pattern::Strata, a, 0)); for i in 0..5 { let an = i as f32 * 0.63 - 1.26; b.put(bx([an.sin() * 0.3, -0.1, an.cos() * 0.3 - 0.04], [0.2, 0.58, 0.2], if i % 2 == 0 { lighten(m, 0.1) } else { darken(m, 0.08) }).r(0.95).det()); } b.put(bx([0.0, 0.26, 0.0], [0.08, 0.18, 0.08], 0x6B7A45).r(0.5).rot(rz(0.3))); }
        Sil::Comb => { b.put(bx([0.0, 0.0, 0.0], [0.7, 0.6, 0.2], m).r(0.35).pat(Pattern::Scales, darken(m, 0.35), 70).fl(F_GLOSS).em(em)); b.put(bx([0.2, -0.3, 0.06], [0.16, 0.2, 0.1], lighten(m, 0.25)).r(0.9).fl(F_GLOSS)); }
        Sil::Bowl => { b.put(bx([0.0, -0.12, 0.0], [0.74, 0.36, 0.74], WOOD).r(0.6).tp(0.6, AX_Y).rot(rz(PI))); b.put(bx([0.0, 0.05, 0.0], [0.62, 0.06, 0.62], m).r(0.8).pat(Pattern::Dots, a, 60)); for (x, z) in [(-0.12f32, 0.06f32), (0.14, -0.05)] { b.put(bx([x, 0.09, z], [0.13, 0.08, 0.13], if a != m { a } else { lighten(m, 0.3) }).r(0.9).det()); } }
        Sil::Seed => for (x, y, an) in [(-0.16f32, -0.1f32, 0.5f32), (0.14, -0.16, -0.4), (0.02, 0.14, 0.1)] { b.put(bx([x, y, 0.0], [0.2, 0.3, 0.16], if an > 0.3 { md } else { m }).r(1.0).tp(0.5, AX_Y).rot(rz(an)).pat(Pattern::Strata, a, look.contrast / 2)); },
        Sil::Striker => { b.put(bx([-0.14, -0.1, 0.0], [0.4, 0.34, 0.26], 0x5B5A60).r(0.5).pat(Pattern::Facets, 0x7A7982, 50)); b.put(metal(bx([0.18, 0.08, 0.0], [0.14, 0.6, 0.06], m).r(0.5).rot(rz(-0.5)))); b.put(dc([0.02, 0.2, 0.15], 0.1, 0.1, SH_STAR, 0xFFD27A).em(220)); }
        Sil::Orb => { b.put(bx([0.0; 3], [0.5; 3], m).r(1.0).em(em.max(150)).fl(F_GLOSS)); b.put(bx([0.0; 3], [0.72, 0.04, 0.72], if a != m { a } else { ml }).r(1.0).em(90).rot(rx(0.5) * rz(0.3))); b.put(bx([-0.1, 0.12, 0.2], [0.1; 3], 0xFFFFFF).r(1.0).em(120).det()); }
        Sil::Stone => { b.put(bx([0.0, -0.04, 0.0], [0.66, 0.5, 0.5], m).r(0.5).rot(rz(0.2) * ry(0.4)).pat(if look.pattern == Pattern::Grain { Pattern::Facets } else { look.pattern }, a, look.contrast).em(em)); b.put(bx([0.14, 0.14, 0.08], [0.34, 0.3, 0.3], ml).r(0.5).rot(rz(-0.4)).em(em)); }
        Sil::Tuft => for (i, (x, y, s)) in [(0.0f32, -0.1f32, 0.56f32), (-0.2, 0.1, 0.38), (0.2, 0.06, 0.42), (0.02, 0.24, 0.34), (-0.16, -0.22, 0.3), (0.22, -0.2, 0.3)].into_iter().enumerate() { b.put(bx([x, y, 0.05 * (i % 2) as f32], [s; 3], if i % 2 == 0 { m } else { lighten(m, 0.18) }).r(1.0).fl(F_FUR)); },
        Sil::Lump => { b.put(bx([0.0, -0.06, 0.0], [0.62, 0.52, 0.56], m).r(0.8).pat(look.pattern, a, look.contrast).em(em)); b.put(bx([0.16, 0.14, 0.06], [0.34, 0.3, 0.3], mix(m, a, 0.35)).r(0.85).em(em)); }
        // ---- gear (docs/build/gear.md) and the other icon keys content uses ----
        Sil::Rod => { b.put(bx([-0.06, 0.0, 0.0], [0.045, 0.98, 0.045], WOOD).r(0.5).tp(0.5, AX_Y).rot(rz(-0.5))); b.put(bx([0.17, 0.12, 0.0], [0.012, 0.6, 0.012], CORD).r(0.3)); b.put(bx([0.17, -0.2, 0.0], [0.09; 3], m).r(1.0).fl(F_GLOSS)); b.put(bx([-0.22, -0.3, 0.03], [0.12, 0.12, 0.06], md).r(0.9)); }
        Sil::Tap => { b.put(metal(bx([0.02, 0.06, 0.0], [0.56, 0.15, 0.15], m).r(0.5).tp(0.6, AX_X))); b.put(bx([-0.2, 0.22, 0.0], [0.09, 0.3, 0.09], WOOD).r(0.5)); b.put(bx([-0.2, 0.38, 0.0], [0.24, 0.07, 0.09], WOOD_D).r(0.5)); b.put(bx([0.3, -0.2, 0.0], [0.11, 0.17, 0.11], 0xE0A030).r(1.0).tp(0.2, AX_Y).fl(F_GLOSS)); }
        Sil::Rammer => { handle(b, 0.8); b.put(bx([0.0, 0.4, 0.0], [0.34, 0.07, 0.07], WOOD_D).r(0.5)); b.put(bx([0.0, -0.36, 0.0], [0.42, 0.22, 0.42], m).r(0.3).pat(look.pattern, a, look.contrast)); }
        Sil::Lens | Sil::Mirror => { let glass = if sil == Sil::Lens { 0xCFE8F2 } else { 0xDCE6EA };
            b.put(bx([0.0, 0.14, 0.0], [0.54, 0.54, 0.07], if sil == Sil::Lens { md } else { m }).r(1.0).fl(F_GLOSS)); b.put(bx([0.0, 0.14, 0.012], [0.42, 0.42, 0.07], glass).r(1.0).fl(F_GLOSS).em(em));
            b.put(bx([-0.07, 0.22, 0.05], [0.1, 0.16, 0.02], 0xFFFFFF).r(1.0).rot(rz(0.5)).det()); b.put(bx([0.0, -0.3, 0.0], [0.08, 0.38, 0.07], WOOD).r(0.5)); }
        Sil::Bar => { b.put(metal(bx([0.0, -0.06, 0.0], [0.07, 0.84, 0.07], m).r(0.4))); b.at(v3(0.0, 0.34, 0.0), rz(-0.9), |b| b.put(metal(bx([0.0, 0.09, 0.0], [0.075, 0.24, 0.06], m).r(0.4).tp(0.4, AX_Y)))); b.put(metal(bx([0.0, -0.46, 0.0], [0.09, 0.08, 0.04], md).r(0.3))); }
        Sil::Fork => { b.put(bx([0.0, -0.14, 0.0], [0.065, 0.72, 0.065], WOOD).r(0.5)); b.put(metal(bx([0.0, 0.22, 0.0], [0.36, 0.055, 0.055], m).r(0.4))); for x in [-0.155f32, 0.0, 0.155] { b.put(metal(bx([x, 0.36, 0.0], [0.045, 0.28, 0.045], m).r(0.4).tp(0.25, AX_Y))); } }
        Sil::Chisel => { b.put(bx([0.0, -0.22, 0.0], [0.13, 0.42, 0.13], WOOD).r(0.6)); b.put(bx([0.0, -0.02, 0.0], [0.15, 0.05, 0.15], md).r(0.4)); b.put(metal(bx([0.0, 0.22, 0.0], [0.09, 0.44, 0.05], m).r(0.3).tp(1.5, AX_Y))); }
        Sil::Pan => { b.put(metal(bx([0.0, -0.06, 0.0], [0.6, 0.18, 0.6], m).r(0.6).tp(1.35, AX_Y))); b.put(bx([0.0, 0.01, 0.0], [0.62, 0.06, 0.62], 0x8FB5C4).r(0.8).fl(F_GLOSS)); for (x, z) in [(0.1f32, 0.06f32), (-0.12, -0.04), (0.02, -0.14)] { b.put(bx([x, 0.05, z], [0.07; 3], 0xE0B84C).r(0.8).fl(F_GLOSS)); } }
        Sil::Scythe => { b.put(bx([-0.12, -0.04, 0.0], [0.06, 0.94, 0.06], WOOD).r(0.5).rot(rz(0.12))); b.put(bx([-0.02, -0.05, 0.04], [0.16, 0.05, 0.05], WOOD_D).r(0.5)); b.at(v3(-0.17, 0.4, 0.0), rz(-0.25), |b| { b.put(metal(bx([0.28, 0.0, 0.0], [0.56, 0.1, 0.03], m).r(0.5).tp(0.15, AX_X))); b.put(metal(bx([0.26, 0.03, 0.0], [0.5, 0.025, 0.035], ml).r(0.5).det())); }); }
        Sil::Plough => { for s in [-1.0f32, 1.0] { b.put(bx([-0.14, 0.12, s * 0.09], [0.06, 0.8, 0.06], WOOD).r(0.5).rot(rz(0.55))); } b.put(bx([-0.36, 0.38, 0.0], [0.07, 0.07, 0.3], WOOD_D).r(0.5)); b.put(metal(bx([0.2, -0.28, 0.0], [0.4, 0.22, 0.14], m).r(0.4).tp(0.15, AX_X).rot(rz(-0.25)))); }
        Sil::Dagger => { b.put(metal(bx([0.0, 0.17, 0.0], [0.11, 0.46, 0.035], m).r(0.5).tp(0.25, AX_Y))); b.put(bx([0.0, -0.08, 0.0], [0.26, 0.055, 0.075], if a != m { a } else { md }).r(0.5).fl(F_GLOSS)); b.put(bx([0.0, -0.22, 0.0], [0.07, 0.24, 0.07], WOOD_D).r(0.5)); b.put(bx([0.0, -0.36, 0.0], [0.1; 3], if a != m { a } else { md }).r(0.9)); }
        Sil::Billhook => { b.put(bx([0.0, -0.2, 0.0], [0.07, 0.56, 0.07], WOOD).r(0.5)); b.put(metal(bx([0.03, 0.22, 0.0], [0.17, 0.4, 0.035], m).r(0.4))); b.at(v3(0.05, 0.42, 0.0), rz(-1.0), |b| b.put(metal(bx([0.0, 0.09, 0.0], [0.14, 0.24, 0.035], m).r(0.4).tp(0.25, AX_Y)))); }
        Sil::Flail => { b.put(bx([-0.14, -0.1, 0.0], [0.065, 0.74, 0.065], WOOD).r(0.5).rot(rz(0.2))); b.put(bx([-0.06, 0.3, 0.0], [0.26, 0.03, 0.03], CORD).r(0.4).rot(rz(-0.25))); b.put(bx([0.18, 0.04, 0.0], [0.1, 0.5, 0.1], if m != look.accent { m } else { WOOD_D }).r(0.5).rot(rz(-0.35))); }
        Sil::Harpoon => { b.put(bx([0.0, -0.08, 0.0], [0.055, 0.8, 0.055], WOOD).r(0.5)); b.put(metal(bx([0.0, 0.4, 0.0], [0.1, 0.2, 0.035], m).r(0.4).tp(0.1, AX_Y))); for s in [-1.0f32, 1.0] { b.put(metal(bx([s * 0.07, 0.3, 0.0], [0.04, 0.12, 0.03], m).r(0.3).tp(0.2, AX_Y).rot(rz(s * 2.6)))); } for i in 0..2 { b.put(bx([0.0, -0.3 - 0.07 * i as f32, 0.0], [0.2, 0.07, 0.2], CORD).r(0.95)); } }
        Sil::Torch => { b.put(bx([0.0, -0.16, 0.0], [0.11, 0.66, 0.11], WOOD).r(0.4)); b.put(bx([0.0, 0.14, 0.0], [0.15, 0.1, 0.15], WOOD_D).r(0.4)); let fc = if glow > 0 { m } else { 0xF2A03A }; b.put(bx([0.0, 0.3, 0.0], [0.26, 0.34, 0.26], fc).r(0.8).tp(0.3, AX_Y).em(220)); b.put(bx([0.0, 0.27, 0.0], [0.14, 0.2, 0.14], lighten(fc, 0.6)).r(0.8).em(255)); }
        Sil::Crook => { b.put(bx([0.0, -0.12, 0.0], [0.06, 0.76, 0.06], m).r(0.5)); arc(b, Xf::new(Quat::IDENTITY, v3(0.0, 0.24, 0.0)), 5, -0.62, 0.11, 0.06, 0.05, m); }
        Sil::Pipe => { b.at(Vec3::ZERO, rz(-0.75), |b| { b.put(bx([0.0, 0.0, 0.0], [0.11, 0.8, 0.11], m).r(0.6).tp(1.5, AX_Y)); for i in 0..4 { b.put(bx([0.0, -0.18 + 0.12 * i as f32, 0.055], [0.04, 0.04, 0.02], darken(m, 0.6)).r(1.0).det()); } b.put(bx([0.0, -0.36, 0.0], [0.13, 0.07, 0.13], if a != m { a } else { md }).r(0.6)); }); }
        Sil::Flute => { b.at(Vec3::ZERO, rz(-1.15), |b| { b.put(bx([0.0, 0.0, 0.0], [0.075, 0.92, 0.075], m).r(0.7)); for i in 0..5 { b.put(bx([0.0, -0.1 + 0.1 * i as f32, 0.04], [0.03, 0.03, 0.02], darken(m, 0.6)).r(1.0).det()); } for y in [-0.4f32, 0.42] { b.put(bx([0.0, y, 0.0], [0.09, 0.04, 0.09], if a != m { a } else { md }).r(0.6)); } }); }
        Sil::Whistle => { b.put(bx([0.02, 0.0, 0.0], [0.5, 0.2, 0.18], m).r(0.7).tp(0.6, AX_X).rot(ry(PI))); b.put(bx([0.12, 0.09, 0.0], [0.1, 0.05, 0.12], darken(m, 0.6)).r(0.4)); b.put(bx([-0.28, -0.14, 0.0], [0.03, 0.3, 0.03], CORD).r(0.4).rot(rz(0.5))); b.put(bx([-0.26, 0.0, 0.0], [0.1, 0.1, 0.05], md).r(1.0)); }
        Sil::Dart => { b.at(Vec3::ZERO, rz(-0.7), |b| { b.put(bx([0.0, -0.02, 0.0], [0.04, 0.6, 0.04], WOOD).r(0.5)); b.put(metal(bx([0.0, 0.36, 0.0], [0.055, 0.2, 0.055], m).r(0.4).tp(0.05, AX_Y))); b.put(bx([0.0, -0.34, 0.0], [0.17, 0.2, 0.17], if a != m { a } else { 0xEDE6D8 }).r(0.9).tp(0.3, AX_Y).fl(F_FUR)); }); }
        Sil::Staff => { b.put(bx([0.0, -0.08, 0.0], [0.07, 0.84, 0.07], WOOD).r(0.5)); for s in [-1.0f32, 1.0] { b.put(bx([s * 0.07, 0.36, 0.0], [0.05, 0.2, 0.06], WOOD_D).r(0.5).rot(rz(-s * 0.5))); } b.put(bx([0.0, 0.4, 0.0], [0.17; 3], m).r(1.0).fl(F_GLOSS).em(em.max(40))); b.put(bx([0.0, 0.1, 0.0], [0.09, 0.1, 0.09], if a != m { a } else { CORD }).r(0.5)); }
        Sil::Wand => { b.at(Vec3::ZERO, rz(-0.6), |b| { b.put(bx([0.0, -0.06, 0.0], [0.05, 0.7, 0.05], WOOD_D).r(0.5).tp(0.6, AX_Y)); b.put(bx([0.0, -0.36, 0.0], [0.08, 0.14, 0.08], if a != m { a } else { md }).r(0.6)); b.put(bx([0.0, 0.32, 0.0], [0.11; 3], m).r(1.0).em(em.max(150))); }); b.put(dc([0.3, 0.34, 0.1], 0.1, 0.1, SH_STAR, lighten(m, 0.6)).em(200)); }
        Sil::Whip => { b.put(bx([-0.26, -0.26, 0.0], [0.09, 0.34, 0.09], WOOD_D).r(0.5).rot(rz(0.7))); arc(b, Xf::new(rz(-0.9), v3(-0.14, -0.14, 0.0)), 9, 0.62, 0.14, 0.055, 0.02, m); }
        Sil::Cap => { b.put(bx([0.0, 0.02, -0.02], [0.62, 0.42, 0.62], m).r(0.9).tp(0.8, AX_Y).pat(look.pattern, a, look.contrast)); b.put(bx([0.0, -0.15, 0.22], [0.56, 0.07, 0.42], md).r(0.7)); if glow > 0 { b.put(bx([0.0, 0.08, 0.31], [0.16, 0.16, 0.08], 0xF4D58A).r(0.6).em(220)); } else { b.put(bx([0.0, 0.25, -0.02], [0.1, 0.08, 0.1], md).r(0.9)); } }
        Sil::Mask => { b.put(bx([0.0, 0.02, 0.0], [0.6, 0.7, 0.16], m).r(0.6).tp(0.8, AX_Y).rot(rz(PI)).pat(look.pattern, a, look.contrast)); for s in [-1.0f32, 1.0] { b.put(dc([s * 0.14, 0.12, 0.084], 0.085, 0.07, SH_DISC, darken(m, 0.75))); b.put(bx([s * 0.36, 0.1, -0.03], [0.14, 0.05, 0.03], CORD).r(0.4)); } b.put(bx([0.0, -0.14, 0.1], [0.2, 0.26, 0.2], md).r(0.7)); }
        Sil::Crown => { b.put(metal(bx([0.0, -0.12, 0.0], [0.66, 0.2, 0.66], m).r(0.5))); b.put(bx([0.0, -0.06, 0.0], [0.56, 0.16, 0.56], darken(m, 0.6)).r(0.5)); for i in 0..6 { let an = i as f32 * 1.047; b.put(metal(bx([an.sin() * 0.29, 0.1, an.cos() * 0.29], [0.11, 0.3, 0.07], m).r(0.3).tp(0.15, AX_Y).rot(ry(an)))); } b.put(bx([0.0, -0.12, 0.33], [0.1, 0.1, 0.05], if a != m { a } else { 0xB5433A }).r(0.8).fl(F_GLOSS)); }
        Sil::Wreath => for i in 0..12 { let an = i as f32 * 0.5236; let fl = i % 3 == 0; b.put(bx([an.sin() * 0.32, an.cos() * 0.32, 0.03 * (i % 2) as f32], if fl { [0.17, 0.17, 0.12] } else { [0.2, 0.13, 0.1] }, if fl { m } else if i % 2 == 0 { 0x6F9A54 } else { 0x5B8748 }).r(1.0).rot(rz(-an))); if fl { b.put(bx([an.sin() * 0.32, an.cos() * 0.32, 0.08], [0.07; 3], if a != m { a } else { 0xE8C24A }).r(1.0).det()); } },
        Sil::Hood => { b.put(bx([0.0, 0.02, -0.04], [0.66, 0.72, 0.62], m).r(0.75).pat(look.pattern, a, look.contrast)); b.put(dc([0.0, 0.0, 0.274], 0.21, 0.26, SH_DISC, darken(m, 0.7))); b.put(bx([0.0, 0.4, -0.2], [0.26, 0.24, 0.3], m).r(0.7).tp(0.3, AX_Z).rot(ry(PI) * rx(0.5))); b.put(bx([0.0, -0.36, 0.0], [0.72, 0.1, 0.5], md).r(0.6)); }
        Sil::Coat => { b.put(bx([0.0, -0.06, 0.0], [0.5, 0.84, 0.26], m).r(0.4).tp(0.86, AX_Y).pat(look.pattern, a, look.contrast)); for s in [-1.0f32, 1.0] { b.put(bx([s * 0.36, 0.08, 0.0], [0.18, 0.56, 0.2], m).r(0.5).rot(rz(s * 0.32))); } b.put(bx([0.0, 0.36, 0.0], [0.4, 0.1, 0.3], if a != m { a } else { md }).r(0.6)); b.put(bx([0.0, -0.06, 0.135], [0.03, 0.74, 0.01], md).r(0.3)); for i in 0..3 { b.put(bx([0.06, 0.16 - 0.2 * i as f32, 0.14], [0.045; 3], if a != m { a } else { ml }).r(1.0).fl(F_GLOSS).det()); } }
        Sil::Cloak => { b.put(bx([0.0, -0.06, 0.0], [0.74, 0.82, 0.16], m).r(0.4).tp(0.5, AX_Y).pat(look.pattern, a, look.contrast)); for x in [-0.16f32, 0.14] { b.put(bx([x, -0.12, 0.085], [0.03, 0.6, 0.01], md).r(0.3).rot(rz(x * 0.6)).det()); } b.put(bx([0.0, 0.36, 0.02], [0.4, 0.12, 0.24], md).r(0.7)); b.put(bx([0.0, 0.33, 0.14], [0.09; 3], if a != m { a } else { 0xE0B84C }).r(1.0).fl(F_GLOSS)); }
        Sil::Apron => { b.put(bx([0.0, 0.22, 0.0], [0.3, 0.32, 0.04], m).r(0.3)); b.put(bx([0.0, -0.16, 0.0], [0.58, 0.52, 0.04], m).r(0.3).pat(look.pattern, a, look.contrast)); b.put(bx([0.0, -0.14, 0.025], [0.28, 0.2, 0.02], md).r(0.3)); for s in [-1.0f32, 1.0] { b.put(bx([s * 0.36, 0.06, 0.0], [0.2, 0.035, 0.03], CORD).r(0.4).rot(rz(s * 0.3))); b.put(bx([s * 0.1, 0.42, 0.0], [0.035, 0.14, 0.03], CORD).r(0.4)); } }
        Sil::Floats => { for s in [-1.0f32, 1.0] { b.put(bx([s * 0.22, -0.08, 0.0], [0.36, 0.42, 0.36], m).r(1.0).pat(Pattern::Strata, a, look.contrast / 2)); b.put(bx([s * 0.22, 0.16, 0.0], [0.1, 0.12, 0.1], md).r(0.6)); } b.put(bx([0.0, 0.2, 0.0], [0.5, 0.035, 0.035], CORD).r(0.4)); b.put(bx([0.0, 0.28, 0.0], [0.035, 0.2, 0.035], CORD).r(0.4)); }
        Sil::Belt => { b.put(bx([0.0, 0.0, 0.0], [0.82, 0.17, 0.52], m).r(0.9)); b.put(bx([0.0, 0.03, 0.0], [0.68, 0.16, 0.38], darken(m, 0.65)).r(0.9)); b.put(bx([0.0, 0.0, 0.26], [0.17, 0.2, 0.05], if a != m { a } else { 0xD9B25C }).r(0.4).fl(F_GLOSS)); if glow > 0 { b.put(bx([0.3, -0.12, 0.22], [0.13, 0.17, 0.11], 0xF4D58A).r(0.6).em(200)); } else { b.put(bx([0.28, -0.1, 0.22], [0.16, 0.16, 0.08], md).r(0.6)); } }
        Sil::Snowshoe => b.at(Vec3::ZERO, rz(-0.45), |b| { b.put(bx([0.0, 0.03, 0.0], [0.42, 0.8, 0.05], WOOD).r(1.0)); b.put(bx([0.0, 0.03, 0.012], [0.32, 0.68, 0.05], CORD).r(1.0).pat(Pattern::Weave, darken(CORD, 0.45), 90)); b.put(bx([0.0, -0.42, 0.0], [0.07, 0.2, 0.05], WOOD).r(0.5)); b.put(bx([0.0, 0.06, 0.04], [0.36, 0.08, 0.03], m).r(0.4)); }),
        Sil::Skate => { b.put(bx([-0.06, 0.1, 0.0], [0.26, 0.46, 0.24], m).r(0.4)); b.put(bx([0.06, -0.12, 0.0], [0.5, 0.2, 0.26], m).r(0.5)); b.put(bx([-0.06, 0.3, 0.0], [0.28, 0.08, 0.26], if a != m { a } else { ml }).r(0.4)); for x in [-0.1f32, 0.2] { b.put(metal(bx([x, -0.27, 0.0], [0.04, 0.1, 0.04], 0xB8BEC4).r(0.3))); } b.put(metal(bx([0.08, -0.35, 0.0], [0.66, 0.05, 0.035], 0xD0D6DA).r(0.5))); }
        Sil::Locket => { for s in [-1.0f32, 1.0] { b.put(bx([s * 0.13, 0.22, 0.0], [0.025, 0.46, 0.025], 0xD9B25C).r(0.4).rot(rz(s * 0.42)).fl(F_GLOSS)); } b.put(metal(bx([0.0, -0.16, 0.0], [0.34, 0.38, 0.12], m).r(0.9))); b.put(dc([0.0, -0.16, 0.064], 0.09, 0.09, SH_HEART, if a != m { a } else { ml })); b.put(metal(bx([0.0, 0.04, 0.0], [0.08, 0.08, 0.04], md).r(1.0))); }
        Sil::Jar => { b.put(bx([0.0, -0.08, 0.0], [0.5, 0.6, 0.5], 0xBFD6DA).r(0.5).fl(F_GLOSS)); b.put(bx([0.0, -0.14, 0.0], [0.42, 0.44, 0.42], m).r(0.5).em(em).pat(look.pattern, a, look.contrast)); b.put(bx([0.0, 0.25, 0.0], [0.42, 0.1, 0.42], WOOD).r(0.5)); b.put(bx([0.0, 0.2, 0.0], [0.46, 0.035, 0.46], CORD).r(0.6)); b.put(bx([-0.14, 0.0, 0.24], [0.06, 0.3, 0.02], 0xFFFFFF).r(1.0).det()); }
        Sil::Pot => { b.put(bx([0.0, -0.1, 0.0], [0.64, 0.56, 0.64], m).r(0.85).pat(look.pattern, a, look.contrast)); b.put(bx([0.0, 0.2, 0.0], [0.42, 0.14, 0.42], md).r(0.5)); b.put(bx([0.0, 0.29, 0.0], [0.5, 0.06, 0.5], m).r(0.7)); for s in [-1.0f32, 1.0] { b.put(bx([s * 0.34, 0.02, 0.0], [0.08, 0.16, 0.1], md).r(0.8)); } b.put(bx([0.0, 0.3, 0.0], [0.36, 0.04, 0.36], if look.top & 0xFFFFFF != 0 { look.top } else { darken(m, 0.7) }).r(0.8).em(em)); }
        Sil::Nail => b.at(Vec3::ZERO, rz(-0.6), |b| { b.put(metal(bx([0.0, -0.06, 0.0], [0.09, 0.8, 0.09], m).r(0.3).tp(0.15, AX_Y).rot(rz(PI)))); b.put(metal(bx([0.0, 0.38, 0.0], [0.28, 0.08, 0.28], md).r(0.7))); if glow > 0 { b.put(bx([0.0, 0.0, 0.0], [0.11, 0.3, 0.11], m).r(0.5).em(em)); } }),
        Sil::Pouch => { b.put(bx([0.0, -0.12, 0.0], [0.54, 0.5, 0.42], m).r(0.9).pat(look.pattern, a, look.contrast)); b.put(bx([0.0, 0.17, 0.0], [0.22, 0.12, 0.2], md).r(0.6)); b.put(bx([0.0, 0.27, 0.0], [0.34, 0.12, 0.28], m).r(0.8).tp(1.3, AX_Y)); b.put(bx([0.0, 0.17, 0.0], [0.26, 0.04, 0.24], if a != m { a } else { CORD }).r(0.6)); b.put(bx([0.14, 0.08, 0.1], [0.03, 0.2, 0.03], if a != m { a } else { CORD }).r(0.4).rot(rz(-0.4))); }
        Sil::Bottle => { b.put(bx([0.0, -0.14, 0.0], [0.36, 0.5, 0.36], m).r(0.6).fl(F_GLOSS).em(em)); b.put(bx([0.0, 0.14, 0.0], [0.3, 0.12, 0.3], m).r(0.9).tp(0.5, AX_Y).fl(F_GLOSS).em(em)); b.put(bx([0.0, 0.28, 0.0], [0.13, 0.2, 0.13], m).r(0.5).fl(F_GLOSS)); b.put(bx([0.0, 0.41, 0.0], [0.11, 0.1, 0.11], WOOD).r(0.5)); b.put(bx([0.0, -0.16, 0.185], [0.24, 0.2, 0.01], if a != m { a } else { 0xEDE6D6 }).r(0.3)); b.put(bx([-0.1, -0.02, 0.19], [0.04, 0.26, 0.01], 0xFFFFFF).r(1.0).det()); }
        Sil::Flask => { b.put(bx([0.0, -0.14, 0.0], [0.52, 0.5, 0.4], m).r(1.0).fl(F_GLOSS).em(em)); b.put(bx([0.0, 0.2, 0.0], [0.14, 0.26, 0.14], m).r(0.5).fl(F_GLOSS)); b.put(bx([0.0, 0.36, 0.0], [0.12, 0.09, 0.12], WOOD).r(0.5)); b.put(bx([0.0, -0.24, 0.0], [0.44, 0.26, 0.34], if a != m { a } else { ml }).r(1.0).em(em).det()); b.put(bx([-0.14, -0.04, 0.19], [0.06, 0.16, 0.02], 0xFFFFFF).r(1.0).det()); }
        Sil::Censer => { for s in [-1.0f32, 1.0] { b.put(bx([s * 0.11, 0.2, 0.0], [0.022, 0.46, 0.022], 0xD9B25C).r(0.4).rot(rz(s * 0.38)).fl(F_GLOSS)); } b.put(metal(bx([0.0, 0.44, 0.0], [0.1, 0.1, 0.04], md).r(1.0))); b.put(metal(bx([0.0, -0.22, 0.0], [0.42, 0.3, 0.42], m).r(0.85))); b.put(metal(bx([0.0, -0.02, 0.0], [0.34, 0.16, 0.34], md).r(0.8).tp(0.3, AX_Y))); b.put(bx([0.0, -0.1, 0.0], [0.44, 0.04, 0.44], 0xF2A03A).r(0.8).em(200)); b.put(bx([0.16, 0.2, 0.0], [0.14, 0.14, 0.1], 0xD8D4CC).r(1.0).det()); }
        Sil::Goad => { b.put(bx([0.0, -0.1, 0.0], [0.06, 0.78, 0.06], WOOD).r(0.5)); b.put(metal(bx([0.0, 0.38, 0.0], [0.06, 0.22, 0.06], m).r(0.4).tp(0.1, AX_Y))); b.at(v3(0.03, 0.26, 0.0), rz(-1.9), |b| b.put(metal(bx([0.0, 0.07, 0.0], [0.05, 0.18, 0.05], m).r(0.4).tp(0.2, AX_Y)))); b.put(bx([0.0, 0.22, 0.0], [0.08, 0.07, 0.08], md).r(0.5)); }
        Sil::Collar => { b.put(bx([0.0, 0.04, 0.0], [0.66, 0.2, 0.6], m).r(0.9).pat(look.pattern, a, look.contrast)); b.put(bx([0.0, 0.08, 0.0], [0.52, 0.2, 0.46], darken(m, 0.7)).r(0.9)); b.put(metal(bx([0.0, 0.04, 0.3], [0.15, 0.22, 0.05], 0xD9B25C).r(0.4))); b.put(bx([0.0, -0.18, 0.3], [0.15, 0.17, 0.04], if a != m { a } else { 0xD9B25C }).r(0.9).fl(F_GLOSS).em(em)); }
        Sil::Saddle => { b.put(bx([0.0, 0.0, 0.0], [0.5, 0.18, 0.7], m).r(0.8).pat(look.pattern, a, look.contrast)); b.put(bx([0.0, 0.14, 0.3], [0.2, 0.22, 0.14], md).r(0.7)); b.put(bx([0.0, 0.12, -0.3], [0.44, 0.2, 0.14], md).r(0.7)); for s in [-1.0f32, 1.0] { b.put(bx([s * 0.27, -0.14, 0.0], [0.05, 0.3, 0.3], m).r(0.5)); b.put(bx([s * 0.29, -0.3, 0.06], [0.03, 0.2, 0.05], CORD).r(0.4)); b.put(metal(bx([s * 0.29, -0.42, 0.06], [0.06, 0.08, 0.16], 0xB8BEC4).r(0.5))); } }
        Sil::Boat => { b.put(bx([0.0, -0.1, 0.0], [0.6, 0.34, 0.82], m).r(0.85).tp(1.3, AX_Y).pat(look.pattern, a, look.contrast)); b.put(bx([0.0, 0.02, 0.0], [0.6, 0.14, 0.82], darken(m, 0.45)).r(0.85)); b.put(bx([0.0, 0.07, 0.0], [0.74, 0.05, 0.94], md).r(0.9).tp(1.0, AX_Y).det()); b.put(bx([0.0, 0.05, -0.05], [0.6, 0.05, 0.14], WOOD).r(0.4)); b.put(bx([0.34, 0.2, 0.1], [0.05, 0.7, 0.05], WOOD).r(0.5).rot(rx(0.9) * rz(-0.2))); }
        Sil::Horn => { arc(b, Xf::new(rz(0.9), v3(0.3, -0.3, 0.0)), 5, -0.36, 0.2, 0.28, 0.07, m); b.put(bx([0.3, -0.32, 0.0], [0.34, 0.07, 0.3], if a != m { a } else { md }).r(0.8).rot(rz(0.9))); }
        Sil::Drum => { b.put(bx([0.0, 0.0, 0.0], [0.62, 0.46, 0.62], m).r(0.5).pat(look.pattern, a, look.contrast)); for y in [-0.22f32, 0.22] { b.put(bx([0.0, y, 0.0], [0.66, 0.07, 0.66], 0xEDE6D6).r(0.7)); } for i in 0..6 { let an = i as f32 * 1.047 + 0.3; b.put(bx([an.sin() * 0.32, 0.0, an.cos() * 0.32], [0.025, 0.4, 0.025], CORD).r(0.4).rot(rz(if i % 2 == 0 { 0.3 } else { -0.3 }))); } b.put(bx([0.2, 0.34, 0.1], [0.05, 0.4, 0.05], WOOD).r(0.6).rot(rz(1.1))); }
        Sil::Lyre => { b.put(bx([0.0, -0.3, 0.0], [0.42, 0.24, 0.12], m).r(0.8).pat(look.pattern, a, look.contrast)); for s in [-1.0f32, 1.0] { arc(b, Xf::new(rz(s * 0.5), v3(s * 0.16, -0.22, 0.0)), 4, -s * 0.28, 0.17, 0.07, 0.05, m); } b.put(bx([0.0, 0.33, 0.0], [0.56, 0.055, 0.055], WOOD_D).r(0.5)); for i in 0..4 { b.put(bx([-0.09 + 0.06 * i as f32, 0.04, 0.02], [0.012, 0.56, 0.012], if a != m { a } else { CORD }).r(0.3)); } }
        Sil::Harp => { b.put(bx([-0.26, -0.02, 0.0], [0.08, 0.88, 0.09], m).r(0.5)); b.put(bx([0.02, 0.36, 0.0], [0.62, 0.08, 0.09], m).r(0.6).rot(rz(-0.28))); b.put(bx([0.02, -0.14, 0.0], [0.1, 0.78, 0.12], darken(m, 0.15)).r(0.5).rot(rz(0.66)).pat(look.pattern, a, look.contrast)); for i in 0..6 { let k = i as f32 / 5.0; let (x, top, bot) = (-0.19 + 0.085 * i as f32, 0.4 - 0.15 * k, -0.37 + 0.52 * k); b.put(bx([x, (top + bot) * 0.5, 0.0], [0.012, (top - bot).max(0.05), 0.012], if a != m { a } else { 0xE0B84C }).r(0.3)); } }
        Sil::Bell => { b.put(metal(bx([0.0, -0.04, 0.0], [0.56, 0.5, 0.56], m).r(0.6).tp(0.5, AX_Y))); b.put(metal(bx([0.0, -0.3, 0.0], [0.62, 0.07, 0.62], md).r(0.7))); b.put(metal(bx([0.0, 0.24, 0.0], [0.14, 0.1, 0.14], md).r(0.6))); b.put(bx([0.0, 0.36, 0.0], [0.07, 0.2, 0.07], WOOD).r(0.5)); b.put(metal(bx([0.0, -0.37, 0.0], [0.1; 3], darken(m, 0.4)).r(1.0))); }
        Sil::Chime => { b.put(bx([0.0, 0.38, 0.0], [0.7, 0.06, 0.08], WOOD).r(0.5)); b.put(bx([0.0, 0.45, 0.0], [0.03, 0.1, 0.03], CORD).r(0.4)); for i in 0..5 { let x = -0.26 + 0.13 * i as f32; let len = 0.34 + 0.09 * ((i * 3) % 5) as f32; b.put(bx([x, 0.32, 0.0], [0.012, 0.1, 0.012], CORD).r(0.3)); b.put(metal(bx([x, 0.27 - len * 0.5, 0.0], [0.065, len, 0.065], if i % 2 == 0 { m } else { ml }).r(0.5).em(em))); } }
        Sil::Gong => { for s in [-1.0f32, 1.0] { b.put(bx([s * 0.4, -0.04, 0.0], [0.06, 0.9, 0.06], WOOD).r(0.4)); b.put(bx([s * 0.4, -0.46, 0.0], [0.08, 0.06, 0.3], WOOD_D).r(0.4)); b.put(bx([s * 0.14, 0.33, 0.0], [0.014, 0.14, 0.014], CORD).r(0.3)); } b.put(bx([0.0, 0.4, 0.0], [0.9, 0.06, 0.06], WOOD).r(0.4)); b.put(metal(bx([0.0, -0.04, 0.0], [0.6, 0.6, 0.05], m).r(1.0))); b.put(metal(bx([0.0, -0.04, 0.02], [0.42, 0.42, 0.05], md).r(1.0))); b.put(metal(bx([0.0, -0.04, 0.05], [0.16, 0.16, 0.06], ml).r(1.0))); }
        Sil::Bolas => for i in 0..3 { let an = i as f32 * 2.094 + 0.5; b.at(Vec3::ZERO, rz(an), |b| { b.put(bx([0.0, 0.17, 0.0], [0.025, 0.34, 0.025], CORD).r(0.4)); b.put(bx([0.0, 0.36, 0.0], [0.2; 3], m).r(1.0).pat(look.pattern, a, look.contrast)); }); },
        Sil::Net => { for i in 0..5 { let k = -0.36 + 0.18 * i as f32; b.put(bx([k, 0.0, 0.0], [0.022, 0.84, 0.022], m).r(0.4).rot(rz(0.08 * (i as f32 - 2.0)))); b.put(bx([0.0, k, 0.0], [0.84, 0.022, 0.022], m).r(0.4).rot(rz(0.05 * (i as f32 - 2.0)))); } for (x, y) in [(-0.4f32, -0.4f32), (0.4, -0.4), (-0.4, 0.4), (0.4, 0.4)] { b.put(bx([x, y, 0.0], [0.1; 3], if a != m { a } else { 0x8D8579 }).r(0.9)); } }
        Sil::Puff => { b.put(bx([0.0, -0.3, 0.0], [0.12, 0.2, 0.12], lighten(m, 0.4)).r(0.6)); b.put(bx([0.0, 0.0, 0.0], [0.56, 0.5, 0.56], m).r(1.0).pat(Pattern::Pores, a, 60).em(em)); for i in 0..6 { let an = i as f32 * 1.05; b.put(bx([an.cos() * 0.38, 0.22 + 0.06 * (i % 3) as f32, an.sin() * 0.2], [0.05; 3], lighten(m, 0.3)).r(1.0).em(em.max(40)).det()); } }
        Sil::Snare => { for i in 0..10 { let an = i as f32 * 0.6283; b.put(bx([an.cos() * 0.3 - 0.06, -0.3 + an.sin() * 0.06, an.sin() * 0.3], [0.2, 0.03, 0.03], m).r(0.5).rot(ry(-an + 1.57))); } b.put(bx([0.3, -0.04, 0.0], [0.06, 0.6, 0.06], WOOD).r(0.4).tp(1.0, AX_Y).rot(rz(-0.15))); b.put(bx([0.27, -0.02, 0.0], [0.025, 0.56, 0.025], m).r(0.4).rot(rz(1.0))); }
        Sil::Trap => { b.put(metal(bx([0.0, -0.3, 0.0], [0.5, 0.06, 0.24], md).r(0.4))); b.put(metal(bx([0.0, -0.25, 0.0], [0.16, 0.05, 0.16], ml).r(0.9))); for s in [-1.0f32, 1.0] { b.at(v3(s * 0.05, -0.28, 0.0), rz(-s * 0.75), |b| { b.put(metal(bx([0.0, 0.26, 0.0], [0.05, 0.5, 0.4], m).r(0.5))); for i in 0..4 { b.put(metal(bx([-s * 0.05, 0.12 + 0.11 * i as f32, 0.0], [0.11, 0.07, 0.06], ml).r(0.2).tp(0.1, AX_X).rot(if s > 0.0 { ry(PI) } else { Quat::IDENTITY }))); } }); } }
        Sil::Caltrop => for q in [Quat::IDENTITY, rz(1.91), rz(-1.91) * rx(0.0), rx(1.91) * rz(0.0)] { b.at(v3(0.0, -0.1, 0.0), q, |b| b.put(metal(bx([0.0, 0.2, 0.0], [0.09, 0.42, 0.09], m).r(0.3).tp(0.08, AX_Y)))); },
        Sil::Bomb => { b.put(bx([0.0, -0.1, 0.0], [0.6, 0.56, 0.6], m).r(1.0).pat(Pattern::Strata, a, look.contrast / 2)); b.put(bx([0.0, 0.2, 0.0], [0.16, 0.1, 0.16], md).r(0.5)); b.put(bx([0.06, 0.32, 0.0], [0.035, 0.2, 0.035], CORD).r(0.4).rot(rz(-0.5))); b.put(dc([0.14, 0.42, 0.05], 0.09, 0.09, SH_STAR, 0xFFD27A).em(230)); }
        Sil::Decoy => { b.put(bx([0.0, -0.3, 0.0], [0.05, 0.4, 0.05], WOOD).r(0.4)); b.put(bx([0.0, 0.02, 0.0], [0.5, 0.3, 0.26], m).r(0.9).pat(look.pattern, a, look.contrast)); b.put(bx([0.22, 0.2, 0.0], [0.22, 0.22, 0.2], m).r(0.9)); b.put(bx([0.37, 0.18, 0.0], [0.14, 0.06, 0.07], 0xE0A63C).r(0.4).tp(0.2, AX_X)); b.put(bx([-0.3, 0.08, 0.0], [0.22, 0.05, 0.18], if a != m { a } else { md }).r(0.5).rot(rz(-0.4))); b.put(dc([0.25, 0.23, 0.104], 0.03, 0.03, SH_DISC, 0x1D1A24)); }
        Sil::Drop => { b.put(bx([0.0, -0.1, 0.0], [0.5, 0.56, 0.5], m).r(1.0).fl(F_GLOSS).em(em)); b.put(bx([0.0, 0.2, 0.0], [0.3, 0.4, 0.3], m).r(0.9).tp(0.1, AX_Y).fl(F_GLOSS).em(em)); b.put(bx([-0.12, -0.02, 0.22], [0.08, 0.16, 0.04], 0xFFFFFF).r(1.0).rot(rz(0.4)).det()); }
        Sil::Shell => { for i in 0..4 { let k = i as f32; b.put(bx([0.08 - 0.07 * k, -0.18 + 0.15 * k, 0.0], [0.58 - 0.13 * k, 0.26 - 0.03 * k, 0.5 - 0.11 * k], if i % 2 == 0 { m } else { mix(m, a, 0.5) }).r(0.95).rot(rz(0.3))); } b.put(bx([0.22, -0.26, 0.12], [0.26, 0.18, 0.2], lighten(m, 0.5)).r(0.9).fl(F_GLOSS)); }
        Sil::Kite => { b.at(v3(0.04, 0.1, 0.0), rz(0.5), |b| { b.put(bx([0.0, 0.0, 0.0], [0.46, 0.62, 0.03], m).r(0.3).rot(rz(0.785)).pat(look.pattern, a, look.contrast)); b.put(bx([0.0, 0.0, 0.02], [0.03, 0.86, 0.02], WOOD).r(0.3)); b.put(bx([0.0, 0.0, 0.02], [0.64, 0.03, 0.02], WOOD).r(0.3)); }); arc(b, Xf::new(rz(2.4), v3(-0.16, -0.26, 0.0)), 4, 0.5, 0.1, 0.02, 0.02, CORD); for (x, y) in [(-0.22f32, -0.33f32), (-0.2, -0.45)] { b.put(bx([x, y, 0.0], [0.11, 0.05, 0.03], if a != m { a } else { ml }).r(0.5)); } }
        Sil::Hook => { b.put(metal(bx([0.08, 0.1, 0.0], [0.05, 0.6, 0.05], m).r(0.5))); b.put(metal(bx([0.08, 0.42, 0.0], [0.12, 0.12, 0.05], md).r(1.0))); arc(b, Xf::new(rz(PI), v3(0.08, -0.2, 0.0)), 5, -0.7, 0.1, 0.05, 0.045, m); b.put(metal(bx([-0.2, -0.12, 0.0], [0.05, 0.12, 0.04], m).r(0.3).tp(0.1, AX_Y).rot(rz(-0.9)))); }
        Sil::Cloth => { for i in 0..3 { b.put(bx([0.02 * i as f32, -0.2 + 0.15 * i as f32, 0.0], [0.72 - 0.03 * i as f32, 0.14, 0.52], if i == 1 { mix(m, a, 0.35) } else { m }).r(0.6).pat(if look.pattern == Pattern::Grain { Pattern::Weave } else { look.pattern }, a, look.contrast)); } b.put(bx([0.1, 0.1, 0.264], [0.3, 0.12, 0.02], md).r(0.4).det()); }
        Sil::Wisp => { b.put(bx([0.06, 0.08, 0.0], [0.34; 3], lighten(m, 0.4)).r(1.0).em(em.max(200))); b.put(bx([0.06, 0.08, 0.0], [0.5, 0.5, 0.06], m).r(1.0).em(90)); for (x, y, s) in [(-0.16f32, -0.14f32, 0.2f32), (-0.3, -0.3, 0.12), (-0.38, -0.42, 0.07)] { b.put(bx([x, y, 0.0], [s; 3], m).r(1.0).em(em.max(140))); } }
        Sil::Scroll => { b.put(bx([0.0, 0.26, 0.0], [0.7, 0.16, 0.16], m).r(0.8)); b.put(bx([0.0, -0.04, 0.0], [0.6, 0.5, 0.03], lighten(m, 0.2)).r(0.2)); b.put(bx([0.0, -0.3, 0.02], [0.64, 0.1, 0.1], m).r(0.8)); for i in 0..3 { b.put(bx([-0.04 + 0.03 * i as f32, 0.08 - 0.1 * i as f32, 0.02], [0.4 - 0.06 * i as f32, 0.025, 0.01], 0x3A342E).r(0.5).det()); } for s in [-1.0f32, 1.0] { b.put(bx([s * 0.37, 0.26, 0.0], [0.06, 0.1, 0.1], if a != m { a } else { WOOD_D }).r(0.8)); } }
        Sil::Bellows => { b.put(bx([-0.04, 0.12, 0.0], [0.56, 0.07, 0.4], WOOD).r(0.5).tp(0.5, AX_X).rot(rz(0.2))); b.put(bx([-0.04, -0.12, 0.0], [0.56, 0.07, 0.4], WOOD).r(0.5).tp(0.5, AX_X).rot(rz(-0.2))); b.put(bx([-0.08, 0.0, 0.0], [0.44, 0.2, 0.34], m).r(0.5).tp(0.4, AX_X).pat(Pattern::Strata, md, 70)); b.put(metal(bx([0.34, 0.0, 0.0], [0.22, 0.07, 0.07], 0x8A8782).r(0.5).tp(0.6, AX_X))); for s in [-1.0f32, 1.0] { b.put(bx([-0.4, s * 0.17, 0.0], [0.2, 0.06, 0.1], WOOD_D).r(0.6).rot(rz(s * -0.2))); } }
        Sil::Skewer => b.at(Vec3::ZERO, rz(-0.7), |b| { b.put(bx([0.0, 0.0, 0.0], [0.035, 0.96, 0.035], WOOD).r(0.5).tp(0.4, AX_Y)); for i in 0..3 { b.put(bx([0.0, -0.2 + 0.2 * i as f32, 0.0], [0.2, 0.16, 0.18], if i == 1 { if a != m { a } else { ml } } else { m }).r(0.8).pat(Pattern::Veins, lighten(m, 0.4), 40)); } }),
        Sil::Pack => { b.put(bx([0.0, -0.08, 0.0], [0.58, 0.62, 0.36], m).r(0.6).pat(look.pattern, a, look.contrast)); b.put(bx([0.0, 0.14, 0.03], [0.6, 0.26, 0.38], md).r(0.7)); b.put(bx([0.0, 0.34, 0.0], [0.62, 0.16, 0.2], if a != m { a } else { CORD }).r(0.9)); b.put(bx([0.0, -0.14, 0.19], [0.28, 0.22, 0.05], md).r(0.5)); b.put(bx([0.0, 0.03, 0.2], [0.08, 0.1, 0.04], 0xD9B25C).r(0.4).fl(F_GLOSS)); for s in [-1.0f32, 1.0] { b.put(bx([s * 0.2, -0.04, -0.19], [0.08, 0.6, 0.04], darken(m, 0.4)).r(0.5)); } }
        Sil::Key => b.at(Vec3::ZERO, rz(-0.6), |b| { b.put(metal(bx([0.0, 0.3, 0.0], [0.28, 0.28, 0.06], m).r(1.0))); b.put(bx([0.0, 0.3, 0.0], [0.14, 0.14, 0.07], darken(m, 0.7)).r(1.0)); b.put(metal(bx([0.0, -0.1, 0.0], [0.065, 0.62, 0.06], m).r(0.4))); for y in [-0.3f32, -0.18] { b.put(metal(bx([0.08, y, 0.0], [0.13, 0.07, 0.05], m).r(0.2))); } }),
        Sil::Lantern => { b.put(metal(bx([0.0, -0.3, 0.0], [0.42, 0.08, 0.42], md).r(0.4))); b.put(bx([0.0, -0.04, 0.0], [0.3, 0.44, 0.3], if a != m { a } else { 0xF4D58A }).r(0.5).em(em.max(200))); for (x, z) in [(-0.17f32, -0.17f32), (0.17, -0.17), (-0.17, 0.17), (0.17, 0.17)] { b.put(metal(bx([x, -0.04, z], [0.04, 0.46, 0.04], md).r(0.3))); } b.put(metal(bx([0.0, 0.22, 0.0], [0.44, 0.1, 0.44], m).r(0.5).tp(0.4, AX_Y))); arc(b, Xf::new(rz(1.2), v3(-0.14, 0.26, 0.0)), 4, -0.8, 0.1, 0.025, 0.025, md); }
        Sil::Compass => { b.put(metal(bx([0.0, 0.0, 0.0], [0.64, 0.64, 0.12], m).r(1.0))); b.put(bx([0.0, 0.0, 0.02], [0.52, 0.52, 0.12], 0xEDE6D6).r(1.0)); b.put(bx([0.0, 0.1, 0.085], [0.07, 0.24, 0.02], 0xB5433A).r(0.4).tp(0.2, AX_Y).rot(rz(0.5))); b.put(bx([0.0, -0.1, 0.085], [0.07, 0.24, 0.02], 0x3A4046).r(0.4).tp(0.2, AX_Y).rot(rz(0.5 + PI))); b.put(metal(bx([0.0, 0.0, 0.09], [0.06, 0.06, 0.03], md).r(1.0))); b.put(metal(bx([0.0, 0.36, 0.0], [0.12, 0.12, 0.05], md).r(1.0))); }
    }
}

/// Where a held thing sits relative to the hand: (offset, rotation, scale). The hand frame has -Y down the arm and +Z forward.
pub fn held_pose(kind: ThingKind, sil: Sil) -> (Vec3, Quat, f32) {
    match kind {
        ThingKind::Block => (v3(0.0, -0.12, 0.14), ry(0.5), 0.26),
        ThingKind::Item if sil == Sil::Shield => (v3(-0.02, 0.0, 0.14), Quat::IDENTITY, 0.6),
        ThingKind::Item if sil == Sil::Bow => (v3(0.0, 0.0, 0.1), ry(-1.57), 0.9),
        ThingKind::Item if sil.is_tool() => (v3(0.0, -0.03, 0.26), rx(1.25) * ry(1.57), 0.85),
        _ => (v3(0.0, -0.1, 0.1), ry(0.4), 0.3),
    }
}
/// Rotation and scale that show a thing at its best in a square icon.
pub fn icon_pose(kind: ThingKind, sil: Sil) -> (Quat, f32) {
    match kind {
        ThingKind::Block => (rx(0.5) * ry(-0.75), 0.62),
        ThingKind::Item if matches!(sil, Sil::Feather | Sil::Bone | Sil::Meat | Sil::Fish | Sil::Sickle | Sil::Fang | Sil::Bow | Sil::Sling | Sil::Grain) => (rx(0.12) * ry(-0.25), 0.9),
        ThingKind::Item if sil.is_tool() => (rz(-0.72) * ry(-0.3), 0.98),
        ThingKind::Item => (rx(0.32) * ry(-0.5), 0.86),
        ThingKind::Creature => (rx(0.18) * ry(-0.6), 0.95),
        ThingKind::Spell => (Quat::IDENTITY, 0.95),
        ThingKind::Building => (rx(0.35) * ry(-0.6), 0.9),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn base_item_keys_get_their_own_silhouette() {
        for (k, s) in [("pick", Sil::Pick), ("water_bucket", Sil::Bucket), ("hullgrain_seed", Sil::Seed), ("hullgrain", Sil::Grain), ("raw_fish", Sil::Fish), ("cooked_meat", Sil::Meat), ("history_book", Sil::Book), ("focus_stone", Sil::Stone), ("knapped_chert", Sil::Stone), ("wool_tuft", Sil::Tuft), ("lumen_dust", Sil::Dust), ("honeycomb", Sil::Comb), ("arrow", Sil::Arrow), ("bow", Sil::Bow), ("leggings", Sil::Leggings), ("salt_pinch", Sil::Dust)] {
            assert_eq!(silhouette(&ItemDef { key: Sym::new(k), ..ItemDef::default() }), s, "{k}");
        }
        assert_eq!(silhouette(&ItemDef { key: Sym::new("moon_thing"), icon: Sym::new("axe"), ..ItemDef::default() }), Sil::Axe);
        assert_eq!(silhouette(&ItemDef { key: Sym::new("moon_thing"), tool: ToolClass::Mine, ..ItemDef::default() }), Sil::Pick);
    }
    #[test] fn every_shape_and_silhouette_builds() {
        let mut seen = Vec::new();
        for &(name, s) in ICONS { if seen.contains(&s) { continue; } seen.push(s);
            for glow in [0u8, 80] { let mut out = Vec::new(); let mut b = Builder::new(&mut out, 256, Xf::ID, 1.0); item(&mut b, s, &Look::default(), glow, 3); assert!(!out.is_empty() && out.len() <= 28, "{name}: {} parts", out.len());
                for p in &out { assert!(p.pos.iter().chain(&p.half).chain(&p.quat).all(|v| v.is_finite()), "{name}"); assert!(p.pos.iter().all(|v| v.abs() <= 0.75), "{name} leaves the unit cube: {:?}", p.pos); } } }
        assert!(seen.len() >= 115, "{} silhouettes", seen.len());
        for &sh in Shape::ALL { let mut out = Vec::new(); let mut b = Builder::new(&mut out, 256, Xf::ID, 1.0); block(&mut b, &BlockDef { shape: sh, ..Default::default() }, &Props::EMPTY); assert!(!out.is_empty() && out.len() <= 24, "{sh:?}"); }
    }
    /// Lists every `icon` key in the shipped content that has no shape of its own. More item files keep landing: when this fails, add the key to `ICONS`.
    #[test] fn every_icon_key_in_content_has_a_shape() {
        let reg = &ws_content::content().registry; let mut missing: Vec<String> = Vec::new();
        for d in &reg.items { if d.icon.is_some() && !ICONS.iter().any(|(n, _)| *n == d.icon.as_str()) { let k = format!("{} (item {})", d.icon, d.key); if !missing.iter().any(|m| m.split(' ').next() == k.split(' ').next()) { missing.push(k); } } }
        assert!(missing.is_empty(), "{} icon keys without a shape: {}", missing.len(), missing.join(", "));
        let lumps: Vec<&str> = reg.items.iter().filter(|d| d.icon.is_none() && d.places.is_none() && silhouette(d) == Sil::Lump).map(|d| d.key.as_str()).collect();
        assert!(lumps.len() * 20 <= reg.items.len().max(20), "{} of {} items have no icon key and fall back to a lump: {}", lumps.len(), reg.items.len(), lumps.join(", "));
    }
}
