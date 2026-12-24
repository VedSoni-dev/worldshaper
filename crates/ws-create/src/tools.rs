//! Tool and armour numbers, and what a recipe takes from the pack. Formulas: docs/design/progression.md sections 2, 4, 10.
use ws_types::*;

/// Stats of a tool or armour stack from its material and tuning.
/// `bite`: hardest block it can dig with drops. `speed`: added to dig speed. `damage`: raw damage of one hit.
/// `endurance`: uses before it is worn (0 = never wears). `guard`: damage reduction value of this piece.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ToolStats { pub bite: u8, pub speed: u8, pub damage: u16, pub endurance: u16, pub guard: u8 }

pub const HAND: ToolStats = ToolStats { bite: 30, speed: 0, damage: 5, endurance: 0, guard: 0 };

pub fn tool_stats(s: &ItemStack, reg: &Registry) -> ToolStats {
    if s.is_empty() || s.thing.kind != ThingKind::Item { return HAND; }
    let Some(def) = reg.item(s.thing.key) else { return HAND };
    // The material decides; a tool without one (found, fused or described) is its own material.
    let mut p = if s.material.is_some() && reg.item(s.material).is_some() { reg.props(Thing::item(s.material)) } else if s.material.is_some() && reg.block_ix.contains_key(&s.material) { reg.props(Thing::block(s.material)) } else { reg.props(s.thing) };
    let own = reg.props(s.thing);
    for (k, v) in &s.tuned { p.set(*k, p.get(*k).max((*v).min(100))); }
    let (hard, sharp, mass, armor) = (p.get(Prop::Hard) as u32, p.get(Prop::Sharp) as u32, p.get(Prop::Mass) as u32, p.get(Prop::Armor) as u32);
    // One Sharp value serves both tables of the design: dig speed is Sharp, a weapon's edge is 70% of it.
    let edge = sharp * 7 / 10;
    let strength = own.get(Prop::Strength).max(p.get(Prop::Strength)) as u32;
    let tool = matches!(def.role, ItemRole::Tool | ItemRole::Weapon);
    let endurance = if matches!(def.role, ItemRole::Tool | ItemRole::Weapon | ItemRole::Armor | ItemRole::Shield | ItemRole::Bow) { (mass * 10).clamp(40, 2000) as u16 } else { 0 };
    let worn = endurance > 0 && s.wear >= endurance;
    let mut st = match def.role {
        ItemRole::Tool | ItemRole::Weapon => ToolStats { bite: if def.tool != ToolClass::None || def.role == ItemRole::Tool { hard.max(30) as u8 } else { 30 }, speed: if def.tool != ToolClass::None { sharp as u8 } else { 0 }, damage: ((6 + edge * 2 / 5) * def.damage_pct as u32 / 100 + strength / 5).max(1) as u16, endurance, guard: 0 },
        ItemRole::Bow => ToolStats { damage: (10 + strength / 5) as u16, endurance, ..HAND },
        ItemRole::Ammo => ToolStats { damage: (edge * 3 / 10 + strength / 5) as u16, ..HAND },
        ItemRole::Armor => { let share = match def.slot { ArmorSlot::Head => 20, ArmorSlot::Chest => 35, ArmorSlot::Legs => 30, ArmorSlot::Feet => 15, ArmorSlot::None => 25 }; ToolStats { guard: ((armor * share + 50) / 100).min(100) as u8, endurance, ..HAND } }
        ItemRole::Shield => ToolStats { guard: armor.max(hard / 3).min(100) as u8, endurance, ..HAND },
        _ => ToolStats { damage: (5 + sharp / 10 + strength / 5) as u16, ..HAND },
    };
    if worn { if tool { st.speed /= 2; st.bite = st.bite.saturating_sub(20); st.damage = (st.damage / 2).max(1); } st.guard /= 2; }
    st
}

/// Dig time in ticks for a block of this hardness and tool class, and whether it drops (progression.md section 2).
pub fn dig_ticks(hardness: u8, class_matches: bool, st: &ToolStats) -> (u32, bool) {
    if hardness >= 100 { return (u32::MAX, false); }
    let speed20 = 20 + if class_matches { st.speed as u32 } else { 0 };
    let ticks = 3 + hardness as u32 * 16 / speed20;
    if hardness > st.bite { (ticks * 4, false) } else { (ticks, true) }
}
/// Damage after the target's guard (progression.md section 10).
pub fn hit_damage(raw: u16, charged: bool, unaware: bool, guard: u8) -> u16 {
    let mut r = raw as u32; if charged { r = r * 16 / 10; }
        if unaware { r *= 2; }
    (r * 60 / (60 + guard as u32)).max(1) as u16
}

fn fits(i: &Ingredient, s: &ItemStack, reg: &Registry) -> bool { !s.is_empty() && match i { Ingredient::Exact(t) => s.thing == *t, Ingredient::Tag(tag) => reg.tags(s.thing).contains(tag) } }

/// Can this be made from `slots`? Returns what to take from each slot as (slot, count), lowest slot first.
/// `material` is the slot of the workable material for recipes with `material_units`; None picks the first that has enough.
pub fn craft_plan(r: &RecipeDef, count: u8, slots: &[ItemStack], material: Option<u8>, reg: &Registry) -> Option<Vec<(u8, u16)>> {
    if count == 0 || slots.len() > 255 { return None; }
    let n = count as u32;
    let mut left: Vec<u32> = slots.iter().map(|s| s.count as u32).collect(); let mut take = vec![0u32; slots.len()];
    if r.material_units > 0 {
        let need = r.material_units as u32 * n;
        let workable = |s: &ItemStack| !s.is_empty() && s.thing.kind == ThingKind::Item && reg.item(s.thing.key).is_some_and(|d| d.workable);
        let slot = match material { Some(m) => Some(m as usize).filter(|m| slots.get(*m).is_some_and(|s| workable(s) && s.count as u32 >= need)), None => slots.iter().position(|s| workable(s) && s.count as u32 >= need) }?;
        left[slot] -= need; take[slot] += need;
    }
    // Exact ingredients first so a tag never eats what a named ingredient needs.
    let mut order: Vec<&(Ingredient, u8)> = r.inputs.iter().collect(); order.sort_by_key(|x| matches!(x.0, Ingredient::Tag(_)));
    for (ing, each) in order {
        let mut need = *each as u32 * n;
        for (i, s) in slots.iter().enumerate() { if need == 0 { break; }
            if left[i] > 0 && fits(ing, s, reg) { let t = left[i].min(need); left[i] -= t; take[i] += t; need -= t; } }
        if need > 0 { return None; }
    }
    Some(take.iter().enumerate().filter(|x| *x.1 > 0).map(|(i, t)| (i as u8, *t as u16)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn reg() -> Registry {
        let mut r = Registry::default(); r.insert_block_at(BlockId::AIR, BlockDef { key: Sym::new("air"), ..Default::default() });
        let item = |k: &str, role, tool, props: &[(Prop, u8)], workable, tags: &[&str], dmg| ItemDef { key: Sym::new(k), name: k.into(), role, tool, props: Props::of(props), workable, tags: tags.iter().map(|t| Sym::new(t)).collect(), damage_pct: dmg, ..Default::default() };
        for d in [item("knapped_chert", ItemRole::Material, ToolClass::None, &[(Prop::Hard, 50), (Prop::Sharp, 30), (Prop::Mass, 12)], true, &[], 100), item("bellmetal", ItemRole::Material, ToolClass::None, &[(Prop::Hard, 70), (Prop::Sharp, 60), (Prop::Mass, 50), (Prop::Armor, 40)], true, &["metal"], 100),
            item("pick", ItemRole::Tool, ToolClass::Mine, &[], false, &["tool"], 60), item("blade", ItemRole::Weapon, ToolClass::None, &[], false, &["weapon"], 100), item("vest", ItemRole::Armor, ToolClass::None, &[], false, &[], 100), item("stick", ItemRole::Material, ToolClass::None, &[], false, &["wood"], 100), item("plank_bit", ItemRole::Material, ToolClass::None, &[], false, &["wood"], 100)] { r.insert(Creation::Item(d), false); }
        if let Some(i) = r.item_ix.get(&Sym::new("vest")) { r.items[*i as usize].slot = ArmorSlot::Chest; }
        r.rebuild(&[]); r
    }
    #[test]
    fn progression_numbers() {
        let r = reg();
        let pick = ItemStack { thing: Thing::item(Sym::new("pick")), count: 1, material: Sym::new("knapped_chert"), ..Default::default() };
        let st = tool_stats(&pick, &r);
        assert_eq!((st.bite, st.speed, st.endurance), (50, 30, 120));
        let cb = ItemStack { thing: Thing::item(Sym::new("blade")), count: 1, material: Sym::new("knapped_chert"), ..Default::default() };
        assert_eq!(tool_stats(&cb, &r).damage, 14, "chert blade");
        assert_eq!(dig_ticks(40, true, &st), (15, true), "stone with a chert pick");
        assert_eq!(dig_ticks(40, false, &HAND), (140, false), "stone by hand");
        assert_eq!(dig_ticks(10, false, &HAND), (11, true), "soil by hand");
        let bell = ItemStack { material: Sym::new("bellmetal"), ..pick.clone() };
        assert_eq!(dig_ticks(68, true, &tool_stats(&bell, &r)), (16, true), "harrow ore with a bellmetal pick");
        let blade = ItemStack { thing: Thing::item(Sym::new("blade")), count: 1, material: Sym::new("bellmetal"), ..Default::default() };
        assert_eq!(tool_stats(&blade, &r).damage, 22);
        assert_eq!(hit_damage(22, true, false, 40), 21);
        assert_eq!(hit_damage(12, false, false, 24), 8);
        let vest = ItemStack { thing: Thing::item(Sym::new("vest")), count: 1, material: Sym::new("bellmetal"), ..Default::default() };
        assert_eq!(tool_stats(&vest, &r).guard, 14);
        let worn = ItemStack { wear: 500, ..bell };
        assert_eq!(tool_stats(&worn, &r).bite, 50);
        assert_eq!(tool_stats(&ItemStack::default(), &r), HAND);
    }
    #[test]
    fn crafting_takes_the_right_things() {
        let r = reg();
        let recipe = RecipeDef { key: Sym::new("pick"), inputs: vec![(Ingredient::Tag(Sym::new("wood")), 2)], station: StationKind::Hand, ticks: 0, fuel: 0, output: (Thing::item(Sym::new("pick")), 1), known: true, material_units: 3 };
        let st = |k: &str, n| ItemStack::new(Thing::item(Sym::new(k)), n);
        let slots = vec![st("stick", 1), st("knapped_chert", 2), st("bellmetal", 7), st("plank_bit", 5)];
        assert_eq!(craft_plan(&recipe, 1, &slots, None, &r), Some(vec![(0, 1), (2, 3), (3, 1)]));
        assert_eq!(craft_plan(&recipe, 2, &slots, Some(2), &r), Some(vec![(0, 1), (2, 6), (3, 3)]));
        assert_eq!(craft_plan(&recipe, 1, &slots, Some(1), &r), None, "not enough chert");
        assert_eq!(craft_plan(&recipe, 3, &slots, None, &r), None);
        let exact = RecipeDef { inputs: vec![(Ingredient::Tag(Sym::new("wood")), 1), (Ingredient::Exact(Thing::item(Sym::new("stick"))), 1)], material_units: 0, ..recipe };
        assert_eq!(craft_plan(&exact, 1, &slots, None, &r), Some(vec![(0, 1), (3, 1)]), "the tag must not eat the stick");
    }
}
