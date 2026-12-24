//! All definitions of one world: shipped content plus what was created in it. Cheap to clone via Arc; rebuilt when defs or laws change.
use crate::{props::Props, rules::{Form, Kinds}, sym::Sym, things::*};
use rustc_hash::FxHashMap;

#[derive(Clone, Default)]
pub struct Registry {
    /// Indexed by BlockId; holes between shipped and runtime ids are empty defs.
    pub blocks: Vec<BlockDef>, pub items: Vec<ItemDef>, pub species: Vec<SpeciesDef>, pub spells: Vec<SpellDef>, pub structures: Vec<StructureDef>,
    pub recipes: Vec<RecipeDef>, pub biomes: Vec<BiomeDef>, pub trees: Vec<TreeDef>, pub ores: Vec<OreDef>, pub structure_spawns: Vec<StructureSpawn>, pub loot: Vec<LootDef>,
    /// Effective properties after laws, parallel to the def vectors. Physics reads only these.
    pub eff_blocks: Vec<Props>, pub eff_items: Vec<Props>, pub eff_species: Vec<Props>,
    /// forms[block][Form] resolved to ids; own id = no change.
    pub forms: Vec<[BlockId; 8]>,
    pub block_ix: FxHashMap<Sym, BlockId>, pub item_ix: FxHashMap<Sym, u16>, pub species_ix: FxHashMap<Sym, u16>, pub spell_ix: FxHashMap<Sym, u16>, pub structure_ix: FxHashMap<Sym, u16>, pub biome_ix: FxHashMap<Sym, u16>, pub tree_ix: FxHashMap<Sym, u16>, pub recipe_ix: FxHashMap<Sym, u16>,
    pub version: u32,
}
impl Registry {
    /// Unknown keys give air.
    #[inline] pub fn block_id(&self, k: Sym) -> BlockId { self.block_ix.get(&k).copied().unwrap_or(BlockId::AIR) }
    #[inline] pub fn block(&self, b: BlockId) -> &BlockDef { self.blocks.get(b.0 as usize).unwrap_or(&self.blocks[0]) }
    #[inline] pub fn bprops(&self, b: BlockId) -> &Props { self.eff_blocks.get(b.0 as usize).unwrap_or(&Props::EMPTY) }
    #[inline] pub fn form(&self, b: BlockId, f: Form) -> BlockId { self.forms.get(b.0 as usize).map(|x| x[f as usize]).unwrap_or(b) }
    pub fn block_by_key(&self, k: Sym) -> Option<&BlockDef> { self.block_ix.get(&k).map(|b| self.block(*b)) }
    pub fn item(&self, k: Sym) -> Option<&ItemDef> { self.item_ix.get(&k).map(|i| &self.items[*i as usize]) }
    pub fn species(&self, k: Sym) -> Option<&SpeciesDef> { self.species_ix.get(&k).map(|i| &self.species[*i as usize]) }
    pub fn spell(&self, k: Sym) -> Option<&SpellDef> { self.spell_ix.get(&k).map(|i| &self.spells[*i as usize]) }
    pub fn structure(&self, k: Sym) -> Option<&StructureDef> { self.structure_ix.get(&k).map(|i| &self.structures[*i as usize]) }
    pub fn biome(&self, k: Sym) -> Option<&BiomeDef> { self.biome_ix.get(&k).map(|i| &self.biomes[*i as usize]) }
    pub fn tree(&self, k: Sym) -> Option<&TreeDef> { self.tree_ix.get(&k).map(|i| &self.trees[*i as usize]) }
    pub fn recipe(&self, k: Sym) -> Option<&RecipeDef> { self.recipe_ix.get(&k).map(|i| &self.recipes[*i as usize]) }
    /// Effective properties of any thing.
    pub fn props(&self, t: Thing) -> Props {
        match t.kind {
            ThingKind::Block => *self.bprops(self.block_id(t.key)),
            ThingKind::Item => self.item_ix.get(&t.key).and_then(|i| self.eff_items.get(*i as usize)).copied().unwrap_or_default(),
            ThingKind::Creature => self.species_ix.get(&t.key).and_then(|i| self.eff_species.get(*i as usize)).copied().unwrap_or_default(),
            ThingKind::Spell => self.spell(t.key).map(|s| s.props).unwrap_or_default(), ThingKind::Building => Props::EMPTY,
        }
    }
    /// Any plain rock out of the ground: rubble, slate and chalk are as good as stone for a first tool. Ores are not.
    pub fn is_rock(&self, t: Thing) -> bool {
        if t.kind != ThingKind::Block { return false; }
        let has = |k: &str| self.tags(t).iter().any(|x| x.as_str() == k);
        t.key.as_str() == "stone" || has("stone") && (has("natural") || t.key.as_str() == "cobble") && !has("ore") && !has("magic") && self.props(t).get(crate::Prop::Solid) > 0
    }
    /// Does `t` serve where `of` is asked for as the material of a tool? Rock stands in for rock.
    pub fn same_stuff(&self, of: Thing, t: Thing) -> bool { of == t || of.kind == ThingKind::Block && of.key.as_str() == "stone" && self.is_rock(t) }
    /// Wood and stone make plain tools straight from the block, before any metal: the first two rungs of the ladder.
    /// Wood digs stone (40); stone digs the first ore (48); the ores after that want metal.
    pub fn tool_props(&self, key: Sym) -> Props {
        if let Some(d) = self.item(key) { return self.props(Thing::item(d.key)); }
        let mut p = self.props(Thing::block(key));
        let rung = match key.as_str() { "plank" => [40, 14, 6], _ if self.is_rock(Thing::block(key)) => [50, 30, 13], _ => return p };
        for (k, v) in [crate::Prop::Hard, crate::Prop::Sharp, crate::Prop::Mass].into_iter().zip(rung) { p.set(k, v); }
        p
    }
    /// Can `t` be the material of this recipe's output? Any workable item; for tools and weapons also plain planks and stone.
    pub fn makes(&self, r: &RecipeDef, t: Thing) -> bool {
        match t.kind {
            ThingKind::Item => self.item(t.key).is_some_and(|d| d.workable),
            ThingKind::Block => (t.key.as_str() == "plank" || self.is_rock(t)) && self.item(r.output.0.key).is_some_and(|d| r.output.0.kind == ThingKind::Item && matches!(d.role, ItemRole::Tool | ItemRole::Weapon)),
            _ => false,
        }
    }
    pub fn name(&self, t: Thing) -> &str {
        match t.kind { ThingKind::Block => self.block_by_key(t.key).map(|d| d.name.as_str()), ThingKind::Item => self.item(t.key).map(|d| d.name.as_str()), ThingKind::Creature => self.species(t.key).map(|d| d.name.as_str()), ThingKind::Spell => self.spell(t.key).map(|d| d.name.as_str()), ThingKind::Building => self.structure(t.key).map(|d| d.name.as_str()) }.unwrap_or("Something")
    }
    pub fn look(&self, t: Thing) -> Look { match t.kind { ThingKind::Block => self.block_by_key(t.key).map(|d| d.look), ThingKind::Item => self.item(t.key).map(|d| d.look), ThingKind::Creature => self.species(t.key).map(|d| d.look), ThingKind::Spell => self.spell(t.key).map(|d| Look { base: d.color, accent: 0xFFFFFF, ..Look::default() }), ThingKind::Building => None }.unwrap_or_default() }
    pub fn tags(&self, t: Thing) -> &[Sym] { match t.kind { ThingKind::Block => self.block_by_key(t.key).map(|d| &d.tags[..]), ThingKind::Item => self.item(t.key).map(|d| &d.tags[..]), ThingKind::Creature => self.species(t.key).map(|d| &d.tags[..]), ThingKind::Spell => self.spell(t.key).map(|d| &d.tags[..]), ThingKind::Building => self.structure(t.key).map(|d| &d.tags[..]) }.unwrap_or(&[]) }
    pub fn exists(&self, t: Thing) -> bool { match t.kind { ThingKind::Block => self.block_ix.contains_key(&t.key), ThingKind::Item => self.item_ix.contains_key(&t.key), ThingKind::Creature => self.species_ix.contains_key(&t.key), ThingKind::Spell => self.spell_ix.contains_key(&t.key), ThingKind::Building => self.structure_ix.contains_key(&t.key) } }

    /// Add or replace a shipped or runtime definition. Runtime blocks start at FIRST_RUNTIME_BLOCK. Returns false at the cap.
    pub fn insert(&mut self, c: crate::flow::Creation, runtime: bool) -> bool {
        use crate::{flow::Creation::*, limits as l};
        macro_rules! put { ($v:ident, $ix:ident, $d:expr, $cap:expr) => {{ let d = $d; if let Some(i) = self.$ix.get(&d.key) { let i = *i as usize; self.$v[i] = d; } else { if runtime && self.$v.iter().filter(|x| x.origin != Origin::Core).count() >= $cap { return false; } self.$ix.insert(d.key, self.$v.len() as u16); self.$v.push(d); } }}; }
        match c {
            Block(d) => {
                let id = match self.block_ix.get(&d.key) { Some(i) => *i, None => {
                    let id = if runtime { (self.blocks.len() as u16).max(FIRST_RUNTIME_BLOCK) } else { self.blocks.len() as u16 };
                    if runtime && (id - FIRST_RUNTIME_BLOCK) as usize >= l::RUNTIME_BLOCKS { return false; }
                    BlockId(id) } };
                self.insert_block_at(id, d);
            }
            Item(d) => put!(items, item_ix, d, l::RUNTIME_ITEMS), Species(d) => put!(species, species_ix, d, l::RUNTIME_SPECIES), Spell(d) => put!(spells, spell_ix, d, l::RUNTIME_SPELLS), Building(d) => put!(structures, structure_ix, d, l::RUNTIME_BUILDINGS),
        }
        true
    }
    /// Used by loading, which must reproduce saved ids exactly.
    pub fn insert_block_at(&mut self, id: BlockId, d: BlockDef) {
        let i = id.0 as usize; if self.blocks.len() <= i { self.blocks.resize_with(i + 1, Default::default); }
        self.block_ix.insert(d.key, id); self.blocks[i] = d;
    }
    /// Recompute effective properties and forms. `mods` come from laws in LawId order, already scaled by strength.
    pub fn rebuild(&mut self, mods: &[&crate::law::PropMod]) {
        let eff = |kind: Kinds, key: Sym, tags: &[Sym], base: &Props| { let mut p = *base; for m in mods { if m.sel.matches(kind, key, tags, base) { p.apply(m.prop, m.op, m.v); } } p };
        self.eff_blocks = self.blocks.iter().map(|d| eff(Kinds::BLOCK, d.key, &d.tags, &d.props)).collect();
        self.eff_items = self.items.iter().map(|d| eff(Kinds::ITEM, d.key, &d.tags, &d.props)).collect();
        self.eff_species = self.species.iter().map(|d| eff(Kinds::CREATURE, d.key, &d.tags, &d.props)).collect();
        let forms = self.blocks.iter().enumerate().map(|(i, d)| {
            let me = BlockId(i as u16); let mut f = [me; 8];
            for x in [Form::Burnt, Form::Melted, Form::Rotted] { f[x as usize] = BlockId::AIR; }
            for (form, k) in &d.forms { f[*form as usize] = self.block_id(*k); } f }).collect();
        self.forms = forms; self.version = self.version.wrapping_add(1);
    }
}
