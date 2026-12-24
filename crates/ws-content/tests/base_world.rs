//! Checks on the base blocks, biomes, trees and ores: every canonical key exists and the property numbers
//! give the behaviour docs/build/content-blocks.md promises (no runaway freezing, soaking or house fires).
use ws_content::content;
use ws_types::*;

const BLOCKS: &str = "meadow_turf loam peat clay sand gravel stone deepstone rootstone chalk snow ice water emberflow quicksilt mud silt \
 paleleaf_log paleleaf_leaves paleleaf_sapling pine_log pine_leaves pine_sapling willow_log willow_leaves willow_sapling elder_log elder_leaves elder_sapling \
 plank brick stonework thatch clearpane saltglass char_seam russet_ore wen_ore salt_crystal lumen harrow_ore keening_shard chert \
 tall_grass reed fern moss mushroom glowcap bramble daisy bluebell poppy lily kelp hullgrain_crop knobroot_crop duskberry_bush gourd_crop \
 torch lantern bench hearth kiln forge loom resonator crate bedroll door ladder fence stairs slab \
 bell shrine altar cairn waystone boundary_stone standing_stone scarecrow hive glasstone ash rubble tilled_soil path wool cobweb";
const BIOMES: &str = "home_valley paleleaf_wood pinehold fen dry_steppe saltflat highcrag snowfell shore open_sea lumen_grotto keening_hollows";
const TREES: &str = "paleleaf pine willow elder";

fn p(key: &str, prop: Prop) -> u32 { let r = &content().registry; r.block_by_key(Sym::new(key)).unwrap_or_else(|| panic!("no block {key}")).props.get(prop) as u32 }
fn has_tag(d: &BlockDef, t: &str) -> bool { d.tags.contains(&Sym::new(t)) }
fn blocks() -> impl Iterator<Item = &'static BlockDef> { content().registry.blocks.iter().skip(1).filter(|d| d.key.is_some()) }
/// progression.md section 2. `bite` = the tool material's Hard.
fn dig_ticks(hard: u32, eff: u32, bite: u32) -> (u32, bool) { let t = 3 + hard * 16 / (20 + eff); if hard > bite { (t * 4, false) } else { (t, true) } }

#[test] fn canonical_keys_exist() {
    let r = &content().registry;
    for k in BLOCKS.split_whitespace() { assert!(r.block_ix.contains_key(&Sym::new(k)), "block {k}"); }
    for k in BIOMES.split_whitespace() { assert!(r.biome_ix.contains_key(&Sym::new(k)), "biome {k}"); }
    for k in TREES.split_whitespace() { assert!(r.tree_ix.contains_key(&Sym::new(k)), "tree {k}"); }
    assert!(r.biomes.len() >= 12, "the 12 base biomes are the floor; others add to them"); assert!(!r.ores.is_empty());
}

#[test] fn every_block_is_complete() {
    let default_look = Look::default();
    for d in blocks() {
        let k = d.key;
        assert!(!d.name.is_empty() && d.name.len() <= limits::NAME_LEN, "{k} name");
        assert!(d.lore.len() >= 20 && d.lore.len() <= limits::LORE_LEN, "{k} lore length {}", d.lore.len());
        assert!(!d.tags.is_empty() && d.tags.len() <= 8, "{k} tags");
        assert!(d.sound.is_some(), "{k} sound"); assert!(d.look != default_look, "{k} look");
        assert!(d.props.get(Prop::Hard) > 0, "{k} has no Hard");
        assert!(d.rules.len() <= limits::RULES_PER_DEF, "{k} rules");
        assert_eq!(d.role == BlockRole::Station, d.station != StationKind::Hand, "{k} station");
        for (prop, v) in d.props.iter() { assert!(v <= 100, "{k} {prop:?}"); }
        for c in [Prop::Speed, Prop::Hunger, Prop::Aggressive, Prop::Size, Prop::Senses] { assert_eq!(d.props.get(c), 0, "{k} has a creature property"); }
        // A full cube that light cannot pass must also collide, and liquids never drop.
        if d.props.get(Prop::Fluid) > 0 { assert!(d.no_drop && d.shape == Shape::Liquid && d.props.get(Prop::Hard) == 100, "{k} liquid"); }
        if d.shape != Shape::Cube { assert!(d.props.get(Prop::Opaque) < 90 || d.shape == Shape::Liquid, "{k}: a shaped block may not cull faces"); }
    }
}

#[test] fn rules_are_within_limits() {
    // Validation clamps silently; a rule that comes back changed was written out of range.
    let r = &content().registry;
    for d in blocks() { for x in &d.rules {
        let mut y = x.clone(); validate::rule(&mut y, ThingKind::Block, r).unwrap_or_else(|e| panic!("{}: {}", d.key, e.0));
        assert_eq!(&y, x, "{}: rule was clamped", d.key);
        let cost: u32 = x.effects.iter().map(|e| e.cost()).sum();
        assert!(cost <= x.budget.cap as u32, "{}: rule costs {cost} but its budget holds {}", d.key, x.budget.cap);
    } }
}

#[test] fn palette_is_low_saturation() {
    // renderer.md 1: natural materials stay under 0.55; only light, crystal and magic may pop.
    let sat = |c: u32| { let (r, g, b) = ((c >> 16) & 255, (c >> 8) & 255, c & 255); let (mx, mn) = (r.max(g).max(b), r.min(g).min(b)); if mx == 0 { 0.0 } else { (mx - mn) as f32 / mx as f32 } };
    for d in blocks() {
        if ["light", "crystal", "magic"].iter().any(|t| has_tag(d, t)) { continue; }
        for c in [d.look.base, d.look.accent, d.look.top] { assert!(sat(c) <= 0.55, "{} colour {c:06X} saturation {:.2}", d.key, sat(c)); }
    }
}

#[test] fn dig_ladder_matches_progression() {
    assert_eq!(dig_ticks(p("loam", Prop::Hard), 0, 30), (11, true));
    assert_eq!(dig_ticks(p("paleleaf_log", Prop::Hard), 0, 30), (23, true));
    assert_eq!(dig_ticks(p("stone", Prop::Hard), 0, 30), (140, false));
    assert_eq!(dig_ticks(p("stone", Prop::Hard), 30, 50), (15, true));
    assert_eq!(dig_ticks(p("stone", Prop::Hard), 80, 88), (9, true));
    assert_eq!(dig_ticks(p("harrow_ore", Prop::Hard), 60, 70), (16, true));
    for (k, h) in [("chert", 30), ("clay", 12), ("char_seam", 40), ("russet_ore", 48), ("wen_ore", 55), ("salt_crystal", 35), ("lumen", 45), ("harrow_ore", 68), ("keening_shard", 85), ("rootstone", 100), ("deepstone", 52)] { assert_eq!(p(k, Prop::Hard), h, "{k}"); }
    // Each tier's bite (hand 30, chert 50, russet 58, bellmetal 70, harrow 88) opens the next material.
    for k in ["loam", "sand", "gravel", "paleleaf_log", "pine_log", "willow_log", "elder_log", "paleleaf_leaves", "chert", "plank", "hearth", "bench"] { assert!(p(k, Prop::Hard) <= 30, "{k} must break by hand"); }
    for k in ["stone", "char_seam", "russet_ore", "kiln"] { assert!(p(k, Prop::Hard) > 30 && p(k, Prop::Hard) <= 50, "{k} is chert tier"); }
    assert!(p("wen_ore", Prop::Hard) > 50 && p("wen_ore", Prop::Hard) <= 58);
    assert!(p("harrow_ore", Prop::Hard) > 58 && p("harrow_ore", Prop::Hard) <= 70);
    assert!(p("keening_shard", Prop::Hard) > 70 && p("keening_shard", Prop::Hard) <= 88);
}

#[test] fn fluids_and_light() {
    let reach = |k: &str| (1 + p(k, Prop::Fluid) / 14).min(8); let step = |k: &str| 12 - p(k, Prop::Fluid) / 10;
    assert_eq!((reach("water"), step("water")), (7, 4));
    assert_eq!((reach("emberflow"), step("emberflow")), (2, 10));
    assert_eq!((reach("quicksilt"), step("quicksilt")), (3, 8));
    let light = |k: &str| 15 * p(k, Prop::Glow) / 100;
    assert_eq!(light("torch"), 14); assert_eq!(light("lantern"), 15); assert_eq!(light("lumen"), 9); assert_eq!(light("emberflow"), 12); assert_eq!(light("glowcap"), 5);
    // Leaves and water dim the sky a little, never enough to wither turf under one tree.
    assert_eq!(15 * p("paleleaf_leaves", Prop::Opaque) / 100, 1); assert_eq!(15 * p("water", Prop::Opaque) / 100, 2);
    assert!(15 - 6 >= 15 * p("meadow_turf", Prop::Sunfed) / 100);
}

#[test] fn nothing_runs_away() {
    let r = &content().registry;
    let max = |prop: Prop, natural_only: bool| blocks().filter(|d| !natural_only || d.origin == Origin::Core).map(|d| d.props.get(prop) as u32).max().unwrap();
    let (hottest, coldest) = (max(Prop::Heat, true), max(Prop::Cold, true));
    for d in blocks() {
        let k = d.key; let g = |x: Prop| d.props.get(x) as u32;
        let form = |f: Form| r.block(r.form(r.block_id(k), f));
        // Freezing must not spread: what a block freezes into may not be cold enough to freeze its kind.
        if g(Prop::Freezable) > 0 { assert!(form(Form::Frozen).props.get(Prop::Cold) as u32 + g(Prop::Freezable) < 100, "{k} freezes its neighbours"); assert!(coldest + g(Prop::Freezable) < 100 || k.as_str() != "water", "water freezes on its own"); }
        if g(Prop::Meltable) > 0 { assert!(form(Form::Melted).props.get(Prop::Heat) as u32 + g(Prop::Meltable) < 100, "{k} melts its neighbours"); }
        // Soaking must not spread: a block that soaks at Porous >= 50 may not turn into something wet.
        if g(Prop::Porous) >= 50 { assert_eq!(form(Form::Soaked).props.get(Prop::Wet), 0, "{k} soaks into a wet block"); }
        // Native spread needs a brake, and what it leaves behind must not be itself.
        if g(Prop::Spread) > 0 { assert!(g(Prop::Sunfed) > 0 || g(Prop::Thirsty) > 0, "{k} spreads with no brake"); assert!(form(Form::Withered).key != k, "{k} cannot wither"); assert!(g(Prop::Hard) <= 80); }
        // Heat lights neighbours on random ticks: nothing a villager keeps indoors may carry it.
        if has_tag(d, "built") || d.role != BlockRole::None { assert_eq!(g(Prop::Heat), 0, "{k} would set the house on fire"); }
        // Fire leaves nothing that burns again.
        if g(Prop::Flammable) > 0 { assert!(g(Prop::Fuel) > 0, "{k} burns for no time"); assert_eq!(form(Form::Burnt).props.get(Prop::Flammable), 0, "{k} burns into fuel"); }
        if g(Prop::Decay) > 0 { assert!(form(Form::Rotted).props.get(Prop::Decay) == 0, "{k} rots forever"); }
        if g(Prop::Growth) > 0 { assert_eq!(form(Form::Grown).props.get(Prop::Growth), if k.as_str() == "hive" { g(Prop::Growth) as u8 } else { 0 }, "{k} grows in a loop"); }
    }
    assert_eq!(hottest, 90); assert!(p("snow", Prop::Meltable) + hottest >= 100 && p("ice", Prop::Meltable) + hottest >= 100);
    // Turf may only take ground that is meant to grass over.
    for k in ["loam", "ash"] { assert!(p(k, Prop::Fertile) >= 20 && p(k, Prop::Alive) == 0, "{k}"); }
    for k in ["peat", "mud", "silt", "clay", "sand", "gravel", "path", "stone"] { assert!(p(k, Prop::Fertile) < 20, "turf would cover {k}"); }
    assert!(p("tilled_soil", Prop::Alive) > 0, "turf would cover the farm");
}

#[test] fn fire_and_growth_speeds() {
    // properties.md: a fire step is 20 ticks; on ignition level = 1 + 14 * Fuel / 100; each step a neighbour catches with Flammable %.
    let steps = |k: &str| 1 + 14 * p(k, Prop::Fuel) / 100;
    let catches = |from: &str, to: &str| 1.0 - (1.0 - p(to, Prop::Flammable) as f64 / 100.0).powi(steps(from) as i32);
    assert_eq!(steps("paleleaf_log"), 11); assert_eq!(steps("plank"), 7); assert_eq!(steps("paleleaf_leaves"), 2); assert_eq!(steps("peat"), 15); assert_eq!(steps("meadow_turf"), 2);
    assert!(catches("paleleaf_log", "paleleaf_leaves") > 0.95, "a burning trunk lights its crown");
    assert!((0.8..0.95).contains(&catches("plank", "plank")), "a wooden wall burns through, with time to fight it");
    assert!((0.2..0.35).contains(&catches("meadow_turf", "meadow_turf")), "grass fires creep and often die: {}", catches("meadow_turf", "meadow_turf"));
    assert!(catches("thatch", "thatch") > 0.8); assert!(catches("peat", "peat") > 0.7 && p("peat", Prop::Flammable) <= 10, "peat smoulders");
    // A cell gets one random tick per 32768 / 16 = 2048 ticks; a day is 24 000.
    let days = |k: &str, soil: &str| { let chance = p(k, Prop::Growth) as f64 / 100.0 * (1.0 + p(soil, Prop::Fertile) as f64 / 50.0); 15.0 / chance.min(1.0) * 2048.0 / 24_000.0 };
    for (k, soil, want) in [("knobroot_crop", "tilled_soil", 2.0), ("hullgrain_crop", "tilled_soil", 3.0), ("gourd_crop", "tilled_soil", 4.0), ("duskberry_bush", "loam", 4.0), ("paleleaf_sapling", "meadow_turf", 2.0), ("hive", "stone", 2.0)] {
        let d = days(k, soil); assert!((d - want).abs() < 0.25, "{k} ripens in {d:.2} days, want {want}");
    }
    // Bushes and vines keep part of their growth when picked (SetLevel in their Used rule).
    assert!((6.0 / 15.0 * days("duskberry_bush", "loam") - 1.5).abs() < 0.2); assert!((11.0 / 15.0 * days("gourd_crop", "tilled_soil") - 3.0).abs() < 0.2);
}

#[test] fn trees_biomes_and_ores_fit() {
    let r = &content().registry;
    for t in &r.trees {
        let reach = if t.key.as_str() == "elder" { 7 } else { 5 };
        assert!((t.crown as u32) < reach, "{}: crown leaves would count as cut off", t.key); assert!(t.h_min >= 3 && t.h_min <= t.h_max);
        let b = |k: Sym| r.block_by_key(k).unwrap();
        assert!(has_tag(b(t.trunk), "trunk") && has_tag(b(t.leaf), "leaf") && has_tag(b(t.sapling), "sapling"), "{}", t.key);
        assert_eq!(r.form(r.block_id(t.sapling), Form::Grown), r.block_id(t.trunk), "{}", t.key);
    }
    for b in &r.biomes {
        assert!(!b.name.is_empty() && b.surface.is_some() && b.under.is_some() && b.shore.is_some() && b.stone.is_some() && b.music.is_some() && b.ambience.is_some(), "{}", b.key);
        assert!(b.heat <= 100 && b.wet <= 100 && b.height <= 100 && b.rough <= 100 && b.weird <= 100 && b.rarity <= 100, "{}", b.key);
        assert!(r.block_by_key(b.shore).unwrap().props.get(Prop::Fertile) < 20, "{}: turf would grow under water", b.key);
        assert_eq!(b.tree_density == 0, b.trees.is_empty(), "{}", b.key);
        for (pl, w) in &b.plants { let d = r.block_by_key(*pl).unwrap(); assert!(*w > 0 && d.props.get(Prop::Solid) < 50, "{}: {} is not a plant", b.key, pl); }
    }
    for o in &r.ores {
        assert!(o.y_min <= o.y_peak && o.y_peak <= o.y_max && o.vein_min >= 1 && o.vein_min <= o.vein_max && o.per_column_x100 > 0 && !o.hosts.is_empty(), "{}", o.block);
        for b in &o.biomes { assert!(r.biome_ix.contains_key(b), "{}: biome {b}", o.block); }
    }
    for k in ["char_seam", "russet_ore", "wen_ore", "salt_crystal", "lumen", "harrow_ore", "keening_shard", "quicksilt", "clay"] { assert!(r.ores.iter().any(|o| o.block.as_str() == k), "no veins of {k}"); }
    // Chert has to be on the surface near spawn and in every gravel bed.
    assert!(r.biome(Sym::new("home_valley")).unwrap().plants.iter().any(|x| x.0.as_str() == "chert"));
    assert!(r.block_by_key(Sym::new("gravel")).unwrap().drops.iter().any(|d| d.item.key.as_str() == "chert"));
}
