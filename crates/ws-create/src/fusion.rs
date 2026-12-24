//! `fuse`: any two things. Pure and commutative: the same pair gives the same creation in every world.
use crate::{building, lexicon::lexicon, make::{self, Draft}, naming, Made};
use ws_types::*;
use Prop as P;

fn rank(k: ThingKind) -> u8 { match k { ThingKind::Creature => 5, ThingKind::Building => 4, ThingKind::Item => 3, ThingKind::Block => 2, ThingKind::Spell => 1 } }
fn why(d: ThingKind, m: ThingKind) -> &'static str {
    if d == m { return if d == ThingKind::Block { "the firmer, then the stronger, of two blocks leads" } else { "the stronger of two equals leads" }; }
    match d { ThingKind::Creature => "living things keep their shape", ThingKind::Building => "a building stays a building", ThingKind::Item => "a made thing keeps its use", ThingKind::Block => "a spell soaks into matter", ThingKind::Spell => "" }
}
fn thing_hash(t: Thing) -> u64 { rng::hash2(t.key.stable_hash(), t.kind as u64 + 1) }
const TWIN: &[(Prop, &str)] = &[(P::Heat, "Scorching"), (P::Cold, "Bitter"), (P::Glow, "Radiant"), (P::Explosive, "Volatile"), (P::Toxic, "Vile"), (P::Aggressive, "Dire"), (P::Speed, "Swift"), (P::Sharp, "Keen"), (P::Magic, "Arcane"), (P::Fluid, "Deep"), (P::Hard, "Dense"), (P::Value, "Rich"), (P::Alive, "Elder"), (P::Flammable, "Tinder"), (P::Edible, "Hearty"), (P::Mass, "Heavy")];

pub fn fuse(a: Thing, b: Thing, binder: Option<Thing>, reg: &Registry) -> Result<Made, String> {
    let lx = lexicon();
    let get = |t: Thing| make::resolve(t, reg, lx).ok_or_else(|| format!("There is no {} called \"{}\" in this world.", t.kind.label().to_lowercase(), t.key));
    let (ca, cb) = (get(a)?, get(b)?);
    let (pa, pb) = (make::power(&make::props(&ca)), make::power(&make::props(&cb)));
    // Between two blocks the one you can stand on leads, then a plant, then a liquid: lava makes a hot mushroom, not mushroomy lava.
    let body = |c: &Creation| match c { Creation::Block(d) => if d.props.get(P::Solid) >= 50 { 2 } else if d.props.get(P::Fluid) == 0 { 1 } else { 0 }, _ => 0 };
    let a_leads = (rank(a.kind), body(&ca), pa, std::cmp::Reverse(a.key)) >= (rank(b.kind), body(&cb), pb, std::cmp::Reverse(b.key));
    let (dt, mt, dc, mc) = if a_leads { (a, b, ca, cb) } else { (b, a, cb, ca) };
    let seed = rng::hash2(thing_hash(a).min(thing_hash(b)), thing_hash(a).max(thing_hash(b)));
    let mut parents = vec![a, b]; parents.sort(); if let Some(x) = binder { parents.push(x); }
    let (dn, mn) = (dc.name().to_string(), mc.name().to_string());
    if let Creation::Building(base) = &dc { return fuse_building(base, &mc, mt, parents, reg); }

    let lead;
    let mut d = Draft::start(dc, naming::stem_of(dt, &dn, lx), seed);
    d.parents = parents; d.revert = Some(dt);
    d.depth = 1 + make::depth(a, reg, 6).max(make::depth(b, reg, 6));
    if a == b {
        d.absorb(&mc, reg); d.raw = { let mut p = d.raw; for &k in Prop::ALL { let v = d.base_props.get(k) as u32; p.set(k, (v + v / 4).min(100) as u8); } p };
        let adj = TWIN.iter().filter(|(k, _)| make::legal(d.kind(), *k)).max_by_key(|(k, _)| (d.base_props.get(*k), std::cmp::Reverse(*k as u8))).filter(|(k, _)| d.base_props.get(*k) > 0).map(|x| x.1).unwrap_or("Twice");
        d.name = Some(format!("{adj} {dn}")); d.inherited.dedup();
        lead = Some(format!("Two of the same: everything {} is, pressed together and a quarter stronger.", dn.to_lowercase()));
    } else {
        d.absorb(&mc, reg);
        d.mods.push((0, 100, naming::stem_of(mt, &mn, lx)));
        lead = Some(format!("{dn} leads ({}); {} changes it.", why(dt.kind, mt.kind), mn.to_lowercase()));
    }
    if let Some(bt) = binder {
        let bp = reg.props(bt); let stable = reg.tags(bt).contains(&Sym::new("stable"));
        d.binder = if stable { 60 } else if reg.tags(bt).contains(&Sym::new("reagent")) { 30 + bp.get(P::Sacred).min(20) } else { ((bp.get(P::Hard) as u32 + bp.get(P::Mass) as u32) / 5 + bp.get(P::Sacred) as u32 / 3).min(40) as u8 };
        d.notes.push(if d.binder >= 20 { format!("Bound with {}: steadier by {}.", reg.name(bt).to_lowercase(), d.binder / 2) } else { format!("{} is not steady enough to bind much.", reg.name(bt)) });
    }
    let mut m = make::finish(d, reg)?;
    if let Some(l) = lead && m.creation.thing().key.as_str() != "dross" { m.notes.insert(0, l); }
    Ok(m)
}

/// A building keeps its shape and takes its walls from the other thing.
fn fuse_building(base: &StructureDef, m: &Creation, mt: Thing, parents: Vec<Thing>, reg: &Registry) -> Result<Made, String> {
    let main = make::main_block(base);
    let mut notes = vec![];
    let (block, label) = match m {
        Creation::Block(b) if reg.block_ix.contains_key(&b.key) => (Some(b.key), b.name.clone()),
        Creation::Item(i) if reg.block_ix.contains_key(&i.places) => (Some(i.places), i.name.clone()),
        Creation::Item(i) if reg.block_ix.contains_key(&i.key) => (Some(i.key), i.name.clone()),
        Creation::Building(o) => { let k = make::main_block(o); (Some(k).filter(|k| k.is_some() && *k != main).or_else(|| o.palette.iter().skip(1).copied().find(|k| *k != main && k.as_str() != "air" && reg.bprops(reg.block_id(*k)).get(P::Solid) >= 50)), o.name.clone()) }
        other => { let near = building::nearest_block(&make::props(other), make::look(other), reg); if let Some(n) = near { notes.push(format!("{} cannot be stacked into walls; {} is the closest thing that can.", other.name(), reg.name(Thing::block(n)).to_lowercase())); } (near, other.name().to_string()) }
    };
    let Some(block) = block.filter(|b| *b != main) else { return Err(format!("{} would not change {}.", m.name(), base.name)); };
    let mut d = base.clone();
    for k in d.palette.iter_mut().skip(1) { if *k == main { *k = block; } }
    let bname = reg.name(Thing::block(block)).to_string();
    let first = label.split(' ').next_back().unwrap_or(&label).to_string();
    let name = format!("{} {}", naming::title(&first), base.name.split(' ').next_back().unwrap_or("Building"));
    let (name, key) = naming::unique(&name, |k| match reg.structure(k) { Some(s) => !matches!(&s.origin, Origin::Player { parents: p2, .. } if *p2 == parents), None => false });
    d.key = key; d.name = name; d.origin = Origin::Player { parents, words: String::new() };
    notes.insert(0, format!("{} keeps its shape; its {} becomes {}.", base.name, reg.name(Thing::block(main)).to_lowercase(), bname.to_lowercase()));
    let _ = mt;
    let color = reg.look(Thing::block(block)).base;
    let mut c = Creation::Building(d); validate::creation(&mut c, reg).map_err(|e| e.0)?;
    Ok(Made { creation: c, instability: 0, color, notes, words: vec![] })
}
