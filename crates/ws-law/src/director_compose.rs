//! Composition recipes: a new species from a parent, a channel and a donor; laws bound to a thing; a law turned inside out.
use super::defs::{delta_row, Channel, Library, SpeciesRecipe};
use super::grammar;
use ws_types::*;

pub const BIND2: &str = "bind2";

/// Replace the keys `bind` and `bind2` everywhere a law can name a thing. Rules and mods that still point at an unbound key are dropped.
pub fn bind_law(law: &mut Law, a: Sym, b: Sym) {
    let (ka, kb) = (Sym::new(BIND), Sym::new(BIND2));
    let fix = |k: &mut Sym, bad: &mut bool| { if *k == ka { if a.is_some() { *k = a } else { *bad = true } } else if *k == kb { if b.is_some() { *k = b } else { *bad = true } } };
    let sel = |s: &mut Sel, bad: &mut bool| fix(&mut s.id, bad);
    let place = |w: &mut Where, bad: &mut bool| if let Where::RandomNear { sel: s, .. } | Where::Ring { sel: s, .. } = w { sel(s, bad) };
    law.rules.retain_mut(|r| {
        let mut bad = false; sel(&mut r.host, &mut bad);
        match &mut r.rule.on { Trigger::Broken { by: s } | Trigger::Touched { by: s } | Trigger::Hit { by: s } | Trigger::Strikes { what: s } | Trigger::Ate { what: s } | Trigger::Died { by: s } | Trigger::Killed { what: s } | Trigger::Sees { what: s } => sel(s, &mut bad), _ => {} }
        for c in &mut r.rule.conds { match &mut c.c { Cond::Is { sel: s, .. } | Cond::Near { what: s, .. } | Cond::Adjacent { what: s, .. } | Cond::Holding { what: s, .. } => sel(s, &mut bad), _ => {} } }
        for e in &mut r.rule.effects { match e {
            Effect::SetBlock { at, to } => { place(at, &mut bad); if let BlockRef::Id(k) = to { fix(k, &mut bad) } }
            Effect::SetFlag { at, .. } | Effect::SetLevel { at, .. } | Effect::Break { at, .. } | Effect::Feel { at, .. } => place(at, &mut bad),
            Effect::Spread { to, into, .. } => { sel(into, &mut bad); if let BlockRef::Id(k) = to { fix(k, &mut bad) } }
            Effect::Spawn { what: SpawnRef::Species(k), .. } => fix(k, &mut bad), Effect::Transform { into, .. } => fix(into, &mut bad), Effect::Drop { item, .. } => fix(item, &mut bad),
            Effect::Teach { whom, .. } => sel(whom, &mut bad), _ => {}
        } }
        !bad
    });
    law.mods.retain_mut(|m| { let mut bad = false; sel(&mut m.sel, &mut bad); !bad });
}

/// Dials and property changes of a law, reversed. None when nothing in it can be reversed.
pub fn invert_law(src: &Law) -> Option<Law> {
    let mut l = Law { key: Sym::new(&format!("storm_{}", src.key).chars().take(MAX_KEY).collect::<String>()), icon: src.icon, tags: vec![sym!("director"), sym!("temp"), sym!("storm")], ..Default::default() };
    for d in &src.dials { if matches!(d.dial, Dial::SkyTint | Dial::GrassTint | Dial::WaterTint | Dial::MoonCount) || d.v == 0 || d.v == 100 { continue; } l.dials.push(DialMod { dial: d.dial, v: (10_000 / d.v).clamp(25, 400) }); }
    for m in &src.mods { let op = match m.op { Math::Add => Math::Sub, Math::Sub => Math::Add, _ => continue }; l.mods.push(PropMod { sel: m.sel.clone(), prop: m.prop, op, v: m.v.saturating_mul(2).min(100) }); }
    if l.dials.is_empty() && l.mods.is_empty() { None } else { Some(l) }
}
const MAX_KEY: usize = 46;
/// A key of at most 48 characters made of a base and a suffix.
pub fn key2(base: Sym, suffix: &str) -> Sym { let s = format!("{base}_{suffix}"); Sym::new(&s.chars().take(MAX_KEY).collect::<String>()) }

fn blend(a: u32, b: u32, pct: u32) -> u32 {
    let ch = |s: u32| { let (x, y) = ((a >> s) & 255, (b >> s) & 255); (x * (100 - pct) + y * pct) / 100 };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

pub struct NewSpecies { pub def: SpeciesDef, /** Properties that changed most, strongest first. */ pub top: ArrayVec<Prop, 6> }

/// `child = clamp(parent + D[channel] * s + (donor - parent) * b)`, six largest changes, total change capped at `40 + wild`.
pub fn species(lib: &Library, reg: &Registry, r: &SpeciesRecipe, parent: &SpeciesDef, donor: Option<Props>, ch: Channel, wild: u32, seed: u64, event: u32) -> NewSpecies {
    let p = parent.props; let mut d = [0i32; 64];
    for (prop, v) in delta_row(ch).iter().chain(&r.deltas) { d[*prop as usize] += *v as i32; }
    if matches!(ch, Channel::Create | Channel::Magic) && let Some(dn) = &donor { for (prop, _) in dn.top(3) { d[prop as usize] += 20; } }
    let s = 50 + wild as i32 / 2; let b = if donor.is_some() { 25 } else { 0 };
    let mut change = [0i32; 64];
    for i in 0..PROP_COUNT {
        let prop = Prop::ALL[i];
        // Only what makes sense on a creature; blocks keep their own physics.
        if matches!(prop, Prop::Solid | Prop::Fluid | Prop::Loose | Prop::Opaque | Prop::Slick | Prop::Climbable | Prop::Porous | Prop::Meltable | Prop::Freezable | Prop::Spread | Prop::Fertile | Prop::Alive | Prop::Breeds) { continue; }
        let dn = donor.map(|x| (x.0[i] as i32 - p.0[i] as i32) * b / 100).unwrap_or(0);
        let c = (p.0[i] as i32 + d[i] * s / 100 + dn).clamp(0, 100); change[i] = c - p.0[i] as i32;
    }
    let mut order: ArrayVec<usize, 64> = (0..PROP_COUNT).filter(|i| change[*i] != 0).collect();
    order.sort_by(|a, b| change[*b].abs().cmp(&change[*a].abs()).then(a.cmp(b)));
    for i in order.iter().skip(6) { change[*i] = 0; } order.truncate(6);
    let sum: i32 = order.iter().map(|i| change[*i].abs()).sum(); let cap = 40 + wild as i32;
    if sum > cap { for i in &order { change[*i] = change[*i] * cap / sum; } }
    let mut props = p; for i in &order { props.0[*i] = (p.0[*i] as i32 + change[*i]).clamp(0, 100) as u8; }
    if r.size_pct > 0 { props.set(Prop::Size, (props.get(Prop::Size) as u32 * r.size_pct as u32 / 100).clamp(1, 100) as u8); }
    // Its breeding comes from its recipe's law body, written into the definition when it is registered.
    props.set(Prop::Breeds, 0);
    let top: ArrayVec<Prop, 6> = order.iter().filter(|i| change[**i] > 0).chain(order.iter().filter(|i| change[**i] < 0)).map(|i| Prop::ALL[*i]).collect();
    let mut rules = parent.rules.clone(); rules.truncate(limits::RULES_PER_DEF - 2); let mut added = 0;
    for i in &order { if added >= 2 { break; } let prop = Prop::ALL[*i]; let v = props.get(prop);
        if let Some(t) = lib.traits.iter().find(|t| t.prop == prop && ((t.up && change[*i] > 0 && v >= 60) || (!t.up && change[*i] < 0 && v <= 20))) { rules.push(t.rule.clone()); added += 1; } }
    let root = if r.root.is_empty() { parent.name.clone() } else { r.root.clone() };
    let (key, name) = grammar::species_name(lib, seed, event, &top, &root, &|k| reg.species_ix.contains_key(&k) || reg.block_ix.contains_key(&k) || reg.item_ix.contains_key(&k));
    let mut look = parent.look; if r.tint != 0 { look.base = blend(look.base, r.tint, 45); look.accent = blend(look.accent, r.tint, 25); }
    let mut body = parent.body; if let Some(pl) = r.plan { body.plan = pl; }
    if props.get(Prop::Nocturnal) >= 60 { body.glow_eyes = true; }
    if props.get(Prop::Aggressive) >= 70 && change[Prop::Aggressive as usize] > 0 { body.spikes = true; }
    if props.get(Prop::Armor) >= 60 { body.shell = true; }
    if change[Prop::Burrow as usize] > 0 { body.leg_pct = (body.leg_pct as u32 * 80 / 100) as u8; }
    if change[Prop::Senses as usize] > 0 || change[Prop::Fearful as usize] > 0 { body.ears = body.ears.saturating_add(1).min(4); }
    let mut tags = parent.tags.clone(); for t in &r.tags { if !tags.contains(t) { tags.push(*t); } } tags.truncate(8);
    let mut habitat = parent.habitat.clone(); habitat.weight = 0;
    let plural = grammar::plural(&name);
    let def = SpeciesDef { key, name, plural, lore: String::new(), tags, props, rules, look, body, hp: parent.hp, damage: parent.damage, drops: parent.drops.clone(), habitat, voice: parent.voice, origin: Origin::Director };
    NewSpecies { def, top }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::director::defs::library;
    #[test] fn child_stays_inside_the_change_cap() {
        let lib = library(); let reg = &ws_content::content().registry;
        let Some(parent) = reg.species(sym!("wolf")) else { return };
        for (wild, ch) in [(0u32, Channel::Hunt), (50, Channel::Kind), (100, Channel::Mine), (100, Channel::Fell)] {
            let r = SpeciesRecipe { channel: ch, ..Default::default() };
            let n = species(lib, reg, &r, parent, None, ch, wild, 7, 3);
            let mut base = parent.props; base.set(Prop::Breeds, 0);
            assert!(n.def.props.distance(&base) <= 40 + wild, "{ch:?} changed {}", n.def.props.distance(&base));
            assert!(n.def.key.is_some() && !reg.species_ix.contains_key(&n.def.key) && n.def.habitat.weight == 0 && n.def.origin == Origin::Director);
            let mut c = Creation::Species(n.def.clone()); assert!(validate::creation(&mut c, reg).is_ok());
        }
    }
    #[test] fn unbound_rules_are_dropped_and_dials_invert() {
        let host = |k: &str| LawRule { host: Sel::key(Sym::new(k)), rule: Rule::new(Trigger::Born, &[], &[Effect::Heal { who: Who::Me, amount: 1 }]) };
        let mut l = Law { rules: vec![host("bind"), host("bind2"), host("wolf")], mods: vec![PropMod { sel: Sel::key(Sym::new("bind")), prop: Prop::Breeds, op: Math::Add, v: 20 }], dials: vec![DialMod { dial: Dial::GrowthRate, v: 200 }], ..Default::default() };
        let src = l.clone(); bind_law(&mut l, sym!("woolback"), Sym::NONE);
        assert_eq!(l.rules.len(), 2); assert_eq!(l.rules[0].host.id, sym!("woolback")); assert_eq!(l.mods[0].sel.id, sym!("woolback"));
        let inv = invert_law(&src).unwrap(); assert_eq!(inv.dials[0].v, 50); assert_eq!(inv.mods[0].op, Math::Sub);
    }
}
