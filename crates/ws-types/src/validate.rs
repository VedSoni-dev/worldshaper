//! Validation for anything that did not ship with the game: AI replies, imports, library files.
//! Numbers are clamped, broken rules are dropped, structural nonsense is rejected.
use crate::{flow::Creation, law::*, limits as l, props::*, registry::Registry, rules::*, sym::Sym, text::clean, things::*};

#[derive(Debug, Clone, PartialEq)] pub struct Invalid(pub String);
type R<T> = Result<T, Invalid>;
fn bad<T>(s: impl Into<String>) -> R<T> { Err(Invalid(s.into())) }

fn sel(s: &mut Sel) { for (_, _, v) in &mut s.need { *v = (*v).min(100); } }
fn at(w: &mut Where) {
    match w {
        Where::Offset(x, y, z) => { let m = l::EFFECT_RADIUS as i8; for v in [x, y, z] { *v = (*v).clamp(-m, m); } }
        Where::RandomNear { r, sel: s } => { *r = (*r).clamp(1, l::EFFECT_RADIUS); sel(s) }
        Where::Ring { r, sel: s, max } => { *r = (*r).clamp(1, l::EFFECT_RADIUS); *max = (*max).clamp(1, l::RING_MAX); sel(s) }
        _ => {}
    }
}
/// `kind` = what hosts the rule. Unknown references make the rule invalid.
pub fn rule(r: &mut Rule, kind: ThingKind, reg: &Registry) -> R<()> {
    if r.effects.is_empty() { return bad("rule does nothing"); }
    let block_ok = |k: Sym| k.is_some() && reg.block_ix.contains_key(&k);
    let block_host = kind == ThingKind::Block; let being = kind == ThingKind::Creature;
    use Trigger::*;
    let ok = match &mut r.on {
        RandomTick => block_host || being, Every { ticks } => { *ticks = (*ticks).max(l::MIN_EVERY); kind != ThingKind::Spell }
        Placed | NeighborChanged => block_host, Broken { by } => { sel(by); block_host } Touched { by } => { sel(by); kind != ThingKind::Spell } Hit { by } => { sel(by); block_host || being }
        Strikes { what } => { sel(what); being || kind == ThingKind::Item } Used => true, Eaten => kind != ThingKind::Spell, Ate { what } => { sel(what); being }
        FlagSet(_) | FlagCleared(_) | LevelMax => kind != ThingKind::Spell, Born | Hurt | Hears { .. } | Spoken { .. } => being,
        Died { by } => { sel(by); being } Killed { what } | Sees { what } => { sel(what); being }
        DayPhase(_) | Weather(_) => block_host || being, Counter { .. } | Signal(_) => true,
    };
    if !ok { return bad(format!("{:?} cannot fire on a {}", r.on, kind.label())); }
    for c in &mut r.conds { match &mut c.c {
        Cond::Prop { v, .. } => *v = (*v).min(100), Cond::Is { sel: s, .. } | Cond::Adjacent { what: s, .. } | Cond::Holding { what: s, .. } => sel(s),
        Cond::Near { what, r, n, .. } => { sel(what); *r = (*r).clamp(1, l::EFFECT_RADIUS); *n = (*n).min(16) } _ => {} } }
    let mut costed = false; let mut rate = 0u32;
    for e in &mut r.effects { costed |= e.cost() > 0; match e {
        Effect::SetBlock { at: a, to } => { at(a); if let BlockRef::Id(k) = to && !block_ok(*k) { return bad(format!("unknown block {k}")); } }
        Effect::SetFlag { at: a, .. } | Effect::Break { at: a, .. } | Effect::Feel { at: a, .. } => at(a), Effect::SetLevel { at: a, delta } => { at(a); *delta = (*delta).clamp(-15, 15) }
        Effect::Spread { to, into, count, .. } => { if !block_host { return bad("only blocks spread"); } sel(into); *count = (*count).clamp(1, l::SPREAD_COUNT); r.cooldown = r.cooldown.max(l::CD_SPREAD); rate += *count as u32; if let BlockRef::Id(k) = to && !block_ok(*k) { return bad(format!("unknown block {k}")); } }
        Effect::Explode { r: rad, power } => { *rad = (*rad).clamp(1, l::EFFECT_RADIUS); *power = (*power).min(100); r.cooldown = r.cooldown.max(l::CD_EXPLODE) }
        Effect::Spawn { what, count, r: rad, .. } => { *count = (*count).clamp(1, l::SPAWN_COUNT); *rad = (*rad).clamp(1, l::EFFECT_RADIUS); r.cooldown = r.cooldown.max(l::CD_SPAWN); rate += *count as u32;
            match what { SpawnRef::Species(k) if !reg.species_ix.contains_key(k) => return bad(format!("unknown species {k}")), SpawnRef::Same if !being => return bad("only creatures copy themselves"), _ => {} } }
        Effect::Transform { into, .. } => if !block_ok(*into) && !reg.species_ix.contains_key(into) && !reg.item_ix.contains_key(into) { return bad(format!("unknown thing {into}")); }
        Effect::Damage { amount, .. } | Effect::Heal { amount, .. } => *amount = (*amount).min(60), Effect::ModProp { v, dur, .. } => { *v = (*v).min(100); if *dur == 0 { *v = (*v).min(25) } }
        Effect::Push { force, .. } => *force = (*force).min(100), Effect::Teleport { r: rad, .. } => *rad = (*rad).clamp(1, 32),
        Effect::Drop { item, count } => { *count = (*count).clamp(1, l::DROP_COUNT); if !block_ok(*item) && !reg.item_ix.contains_key(item) { return bad(format!("unknown item {item}")); } }
        Effect::Teach { r: rad, .. } => { *rad = (*rad).min(16); r.cooldown = r.cooldown.max(l::CD_TEACH) } Effect::Count { key, delta } => { if !key.id.as_str().starts_with("c_") { return bad("counter is read-only"); } *delta = (*delta).clamp(-100, 100) }
        Effect::Emit { r: rad, .. } => *rad = (*rad).clamp(1, 16), Effect::Weather { dur, .. } => { *dur = (*dur).min(12_000); r.cooldown = r.cooldown.max(l::CD_WEATHER) } _ => {}
    } }
    r.chance = r.chance.min(10_000); if costed && r.on == RandomTick { r.chance = r.chance.min(2500); }
    if rate > 0 { // replication <= 0.05 per tick
        r.cooldown = r.cooldown.max((rate * r.chance as u32 / 500).min(65_000) as u16); }
    r.budget.cap = if r.budget.cap == 0 { 8 } else { r.budget.cap.min(l::BUDGET_CAP) }; r.budget.regen = r.budget.regen.min(l::BUDGET_REGEN);
    Ok(())
}
fn rules(v: &mut Vec<Rule>, kind: ThingKind, reg: &Registry) { v.retain_mut(|r| rule(r, kind, reg).is_ok()); v.truncate(l::RULES_PER_DEF); }
fn name(s: &mut String) -> R<()> { *s = clean(s, l::NAME_LEN); if s.is_empty() { bad("no name") } else { Ok(()) } }
fn drops(v: &mut Vec<DropDef>, reg: &Registry) { v.retain(|d| reg.exists(d.item)); v.truncate(6); for d in v { d.max = d.max.min(8); d.min = d.min.min(d.max); d.chance_pct = d.chance_pct.min(100); } }

/// Props that make no sense for a block host are cleared so created blocks cannot smuggle in creature behaviour.
const CREATURE_ONLY: &[Prop] = &[Prop::Hunger, Prop::Breeds, Prop::Aging, Prop::Speed, Prop::Jump, Prop::Flying, Prop::Swimming, Prop::Burrow, Prop::Size, Prop::Aggressive, Prop::Fearful, Prop::Social, Prop::Curious, Prop::Tameable, Prop::Smart, Prop::Senses, Prop::Nocturnal];
const BLOCK_ONLY: &[Prop] = &[Prop::Solid, Prop::Fluid, Prop::Loose, Prop::Opaque, Prop::Slick, Prop::Climbable, Prop::Porous, Prop::Meltable, Prop::Freezable, Prop::Spread, Prop::Fertile];

pub fn creation(c: &mut Creation, reg: &Registry) -> R<()> {
    if c.thing().key.is_none() { return bad("no key"); }
    match c {
        Creation::Block(d) => { name(&mut d.name)?; d.lore = clean(&d.lore, l::LORE_LEN); d.props.sanitize(); for p in CREATURE_ONLY { d.props.set(*p, 0); } rules(&mut d.rules, ThingKind::Block, reg); drops(&mut d.drops, reg); d.tags.truncate(8); let me = d.key; d.forms.retain(|(_, k)| *k == me || k.as_str() == "air" || reg.block_ix.contains_key(k)); d.forms.truncate(8);
            if d.props.get(Prop::Spread) > 0 && d.props.get(Prop::Hard) > 80 { d.props.set(Prop::Hard, 80); } if d.props.get(Prop::Hard) >= 100 { d.props.set(Prop::Hard, 95); } }
        Creation::Item(d) => { name(&mut d.name)?; d.lore = clean(&d.lore, l::LORE_LEN); d.props.sanitize(); for p in CREATURE_ONLY.iter().chain(BLOCK_ONLY) { d.props.set(*p, 0); } rules(&mut d.rules, ThingKind::Item, reg); d.tags.truncate(8); d.stack = d.stack.clamp(1, 99); d.damage_pct = d.damage_pct.min(300); d.cooldown = d.cooldown.max(4); d.reach_dm = d.reach_dm.clamp(10, 60); if !reg.block_ix.contains_key(&d.places) { d.places = Sym::NONE; } }
        Creation::Species(d) => { name(&mut d.name)?; d.plural = clean(&d.plural, l::NAME_LEN); d.lore = clean(&d.lore, l::LORE_LEN); d.props.sanitize(); for p in BLOCK_ONLY { d.props.set(*p, 0); } if !d.props.has(Prop::Alive) { d.props.set(Prop::Alive, 20); } rules(&mut d.rules, ThingKind::Creature, reg); drops(&mut d.drops, reg); d.tags.truncate(8); d.hp = d.hp.min(600); d.damage = d.damage.min(60); d.habitat.biomes.retain(|b| reg.biome_ix.contains_key(b)); d.habitat.group_max = d.habitat.group_max.min(8); d.habitat.group_min = d.habitat.group_min.min(d.habitat.group_max); }
        Creation::Spell(d) => { name(&mut d.name)?; d.lore = clean(&d.lore, l::LORE_LEN); d.props.sanitize(); d.power = d.power.min(100); d.range = d.range.min(32); d.radius = d.radius.min(8); d.cooldown = d.cooldown.max(10); d.sway = d.sway.max(1); rules(&mut d.rules, ThingKind::Spell, reg); }
        Creation::Building(d) => { name(&mut d.name)?; let (x, y, z) = d.size; if x == 0 || y == 0 || z == 0 || x > 48 || y > 48 || z > 48 { return bad("building size"); }
            if d.palette.len() > 60 || d.layers.len() > y as usize { return bad("building layout"); } let n = d.palette.len();
            for k in d.palette.iter_mut().skip(1) { if k.as_str() != "air" && !reg.block_ix.contains_key(k) { *k = Sym::new("air"); } }
            for lay in &d.layers { if lay.len() > z as usize { return bad("building layer"); } for row in lay { if row.len() > x as usize || !row.bytes().all(|b| b == b'.' || palette_index(b).is_some_and(|i| i < n)) { return bad("building row"); } } } }
    }
    Ok(())
}
/// 'a'..='z' = 1..=26, 'A'..='Z' = 27..=52, '0'..='9' = 53..=62.
pub fn palette_index(b: u8) -> Option<usize> { match b { b'a'..=b'z' => Some((b - b'a') as usize + 1), b'A'..=b'Z' => Some((b - b'A') as usize + 27), b'0'..=b'9' => Some((b - b'0') as usize + 53), _ => None } }

pub fn law(w: &mut Law, reg: &Registry) -> R<()> {
    if w.key.is_none() { return bad("no key"); } name(&mut w.name)?; w.text = clean(&w.text, l::LORE_LEN);
    w.rules.retain_mut(|r| { sel(&mut r.host); let k = r.host.kinds; let kind = if k.0 & Kinds::LIVING.0 != 0 { ThingKind::Creature } else if k == Kinds::ITEM { ThingKind::Item } else if k == Kinds::SPELL { ThingKind::Spell } else { ThingKind::Block }; rule(&mut r.rule, kind, reg).is_ok() });
    w.rules.truncate(l::RULES_PER_LAW); w.mods.truncate(l::MODS_PER_LAW); for m in &mut w.mods { sel(&mut m.sel); m.v = m.v.min(100); }
    w.dials.truncate(l::DIALS_PER_LAW); for d in &mut w.dials { d.v = clamp_dial(d.dial, d.v); } w.strength = w.strength.min(100); w.replaces.truncate(8); w.tags.truncate(8);
    w.cause.actor = clean(&w.cause.actor, l::NAME_LEN); w.cause.line = clean(&w.cause.line, l::LORE_LEN); w.cause.counts.truncate(4); w.cause.from.truncate(8); for c in &mut w.cause.counts { c.0 = clean(&c.0, l::NAME_LEN); }
    if w.rules.is_empty() && w.mods.is_empty() && w.dials.is_empty() { return bad("law has no effect"); }
    Ok(())
}
/// Percent range each dial may reach, also applied to the product of all laws. Tints pass through as colours.
pub fn clamp_dial(d: Dial, v: u32) -> u32 {
    match d { Dial::Gravity => v.clamp(25, 300), Dial::DayLength | Dial::NightLength => v.clamp(50, 400), Dial::GrowthRate => v.min(400), Dial::SkyTint | Dial::GrassTint | Dial::WaterTint => v & 0xFF_FFFF, Dial::MoonCount => v.clamp(0, 500), Dial::CreatureRate | Dial::PredatorRate | Dial::DarkRate => v.min(300), Dial::TradePrice => v.clamp(25, 400), _ => v.min(400) }
}
