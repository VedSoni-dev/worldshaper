//! Shipped content. Every file in content/<folder>/*.ron is a RON list; files of a folder are concatenated in name order.
//! Keys must be unique per folder. Adding content never needs code.
use serde::de::DeserializeOwned;
use std::sync::OnceLock;
use ws_types::*;
include!(concat!(env!("OUT_DIR"), "/files.rs"));

/// Parse one RON list with the options all content uses.
pub fn parse_list<T: DeserializeOwned>(text: &str) -> Result<Vec<T>, String> {
    ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME).from_str(text).map_err(|e| e.to_string())
}
/// All records of a folder. Broken files are reported in `errors`, never panic.
pub fn load_folder<T: DeserializeOwned>(folder: &str, errors: &mut Vec<String>) -> Vec<T> {
    let mut v = Vec::new();
    for (d, f, text) in FILES { if *d == folder { match parse_list(text) { Ok(mut x) => v.append(&mut x), Err(e) => errors.push(format!("{d}/{f}.ron: {e}")) } } }
    v
}
/// Everything shipped. System crates load their own extra folders with `load_folder`.
pub struct Content { pub registry: Registry, pub laws: Vec<LawTemplate>, pub villagers: Vec<AuthoredVillager>, pub errors: Vec<String> }

pub fn content() -> &'static Content { static C: OnceLock<Content> = OnceLock::new(); C.get_or_init(load) }

fn load() -> Content {
    let mut e = Vec::new(); let mut r = Registry::default();
    r.insert_block_at(BlockId::AIR, BlockDef { key: Sym::new("air"), name: "Air".into(), ..Default::default() });
    let mut seen = rustc_hash::FxHashSet::default();
    macro_rules! defs { ($folder:literal, $t:ty, $v:ident) => { for d in load_folder::<$t>($folder, &mut e) { if d.key.is_none() || !seen.insert(($folder, d.key)) { e.push(format!("{}: missing or duplicate key {:?}", $folder, d.key)); continue; } r.insert(Creation::$v(d), false); } }; }
    defs!("blocks", BlockDef, Block); defs!("items", ItemDef, Item); defs!("creatures", SpeciesDef, Species); defs!("spells", SpellDef, Spell); defs!("structures", StructureDef, Building);
    macro_rules! table { ($folder:literal, $v:ident, $ix:ident) => { for d in load_folder($folder, &mut e) { push(&mut r.$v, d); } for (i, d) in r.$v.iter().enumerate() { if d.key.is_none() || r.$ix.insert(d.key, i as u16).is_some() { e.push(format!("{}: missing or duplicate key {:?}", $folder, d.key)); } } }; }
    fn push<T>(v: &mut Vec<T>, d: T) { v.push(d) }
    table!("recipes", recipes, recipe_ix); table!("biomes", biomes, biome_ix); table!("trees", trees, tree_ix);
    r.ores = load_folder("ores", &mut e); r.structure_spawns = load_folder("structure_spawns", &mut e); r.loot = load_folder("loot", &mut e);
    r.rebuild(&[]);
    let laws: Vec<LawTemplate> = load_folder("laws", &mut e); let villagers = load_folder("villagers", &mut e);
    check(&r, &laws, &mut e);
    Content { registry: r, laws, villagers, errors: e }
}

/// Cross-reference check: every key used by content must exist.
fn check(r: &Registry, laws: &[LawTemplate], e: &mut Vec<String>) {
    let air = Sym::new("air"); let bind = Sym::new(BIND);
    let block = |k: Sym, w: &str, e: &mut Vec<String>| if k.is_some() && k != air && !r.block_ix.contains_key(&k) { e.push(format!("{w}: unknown block {k}")); };
    let thing = |t: Thing, w: &str, e: &mut Vec<String>| if !r.exists(t) { e.push(format!("{w}: unknown {} {}", t.kind.label(), t.key)); };
    let drops = |v: &[DropDef], w: &str, e: &mut Vec<String>| for d in v { thing(d.item, w, e); };
    let rules = |v: &[Rule], k: ThingKind, w: &str, e: &mut Vec<String>| for x in v { if let Err(m) = validate::rule(&mut x.clone(), k, r) { e.push(format!("{w}: {}", m.0)); } };
    for d in r.blocks.iter().skip(1) { let w = format!("block {}", d.key); for (_, k) in &d.forms { block(*k, &w, e); } drops(&d.drops, &w, e); rules(&d.rules, ThingKind::Block, &w, e); }
    for d in &r.items { let w = format!("item {}", d.key); block(d.places, &w, e); rules(&d.rules, ThingKind::Item, &w, e); }
    for d in &r.species { let w = format!("creature {}", d.key); drops(&d.drops, &w, e); rules(&d.rules, ThingKind::Creature, &w, e); for b in &d.habitat.biomes { if !r.biome_ix.contains_key(b) { e.push(format!("{w}: unknown biome {b}")); } } }
    for d in &r.spells { rules(&d.rules, ThingKind::Spell, &format!("spell {}", d.key), e); }
    for d in &r.trees { let w = format!("tree {}", d.key); for k in [d.trunk, d.leaf, d.fruit, d.sapling] { block(k, &w, e); } }
    for d in &r.biomes { let w = format!("biome {}", d.key); for k in [d.surface, d.under, d.shore, d.stone] { block(k, &w, e); } for (t, _) in &d.trees { if !r.tree_ix.contains_key(t) { e.push(format!("{w}: unknown tree {t}")); } } for (p, _) in &d.plants { block(*p, &w, e); } }
    for d in &r.ores { block(d.block, "ore", e); for h in &d.hosts { block(*h, "ore host", e); } }
    for d in &r.recipes { let w = format!("recipe {}", d.key); thing(d.output.0, &w, e); for (i, _) in &d.inputs { if let Ingredient::Exact(t) = i { thing(*t, &w, e); } } }
    for d in &r.structures { let w = format!("structure {}", d.key); for k in d.palette.iter().skip(1) { block(*k, &w, e); } if let Err(m) = validate::creation(&mut Creation::Building(d.clone()), r) { e.push(format!("{w}: {}", m.0)); } }
    for d in &r.structure_spawns { if !r.structure_ix.contains_key(&d.structure) { e.push(format!("structure spawn: unknown {}", d.structure)); } }
    for d in &r.loot { let w = format!("loot {}", d.key); if d.key.is_none() || d.picks.is_empty() { e.push(format!("{w}: needs a key and picks")); } for p in &d.picks { thing(p.thing, &w, e); if p.weight == 0 || p.max < p.min { e.push(format!("{w}: bad pick {}", p.thing.key)); } if p.material.is_some() && !r.item_ix.contains_key(&p.material) { e.push(format!("{w}: unknown material {}", p.material)); } } }
    let mut keys = rustc_hash::FxHashSet::default();
    for t in laws { let w = format!("law {}", t.law.key); if t.law.key.is_none() || !keys.insert(t.law.key) { e.push(format!("{w}: missing or duplicate key")); }
        if t.feeds.is_empty() { e.push(format!("{w}: nothing feeds it")); } if t.omen.is_empty() || t.law.name.is_empty() || t.law.text.is_empty() { e.push(format!("{w}: needs name, text and omen")); }
        for x in &t.law.rules { for f in &x.rule.effects { if let Effect::SetBlock { to: BlockRef::Id(k), .. } | Effect::Spread { to: BlockRef::Id(k), .. } = f && *k != bind { block(*k, &w, e); } if let Effect::Spawn { what: SpawnRef::Species(k), .. } = f && *k != bind && !r.species_ix.contains_key(k) { e.push(format!("{w}: unknown species {k}")); } } } }
    for t in laws { if t.next.is_some() && !keys.contains(&t.next) { e.push(format!("law {}: unknown next {}", t.law.key, t.next)); } }
}

#[cfg(test)]
mod tests { #[test] fn all_content_is_valid() { let c = super::content(); assert!(c.errors.is_empty(), "{} content errors:\n{}", c.errors.len(), c.errors.join("\n")); } }
