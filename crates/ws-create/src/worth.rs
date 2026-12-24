//! Worth: what a thing costs the world, and what imagining or fusing it must be paid with (docs/GIFTS.md,
//! "nothing from nothing"). Computed from definitions alone, never by AI, never from law-changed properties.
//! Three channels are conserved by every making: `total` and `value` add up, `hard` is the hardest thing offered.
//! Wonder is the only thing that buys what the offering lacks. How to tune: docs/build/gifts.md.
use crate::make;
use ws_types::*;
use Prop as P;

/// One Wonder covers this many motes of missing worth, or `HARD_PER_WONDER` points of missing hardness.
pub const MOTES_PER_WONDER: u32 = 25;
pub const HARD_PER_WONDER: u32 = 2;
/// Motes per point of Value. Trade credit follows Value, so this channel is what keeps traders honest.
pub const VALUE_MOTES: u32 = 10;
/// Bare hands shape anything this soft for free.
pub const FREE_HARD: u32 = 10;
/// What multiplies by itself, or gives for ever, may be no finer than this.
pub const COMMON_VALUE: u8 = 10;
pub const COMMON_HARD: u8 = 40;
/// Taking a thing apart returns at most this share of what went in.
pub const DISMANTLE_PCT: u32 = 60;
/// Wonder to bring a new kind of thing into the world at all.
pub const FEE_DESCRIBE: u16 = 2;
pub const FEE_FUSE: u16 = 1;
/// Shrink steps when the offering falls short, with the word each one puts in front of the name.
pub const TIERS: [(u32, &str, &str); 4] = [(75, "thin", "Thin"), (50, "glass", "Glass"), (25, "paper", "Paper"), (0, "pretend", "Pretend")];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Worth { /** motes, everything counted */ pub total: u32, /** motes of trade value inside `total` */ pub value: u32, /** hardness 0..=100 */ pub hard: u32 }
impl Worth {
    /// Putting things together: worth and value add, hardness is the hardest.
    pub fn plus(self, o: Worth) -> Worth { Worth { total: self.total.saturating_add(o.total), value: self.value.saturating_add(o.value), hard: self.hard.max(o.hard) } }
    pub fn times(self, n: u32) -> Worth { Worth { total: self.total.saturating_mul(n), value: self.value.saturating_mul(n), hard: self.hard } }
    /// True when `self` needs nothing that `have` does not hold.
    pub fn within(self, have: Worth) -> bool { self.total <= have.total && self.value <= have.value && self.hard <= have.hard.max(FREE_HARD) }
}

fn weight(p: Prop) -> u32 {
    match p {
        P::Heat | P::Cold | P::Toxic | P::Sharp | P::Charged | P::Magic | P::Explosive | P::Strength | P::Armor | P::Healing | P::Flying | P::Levity | P::Corrosive | P::Sacred | P::Dread => 3,
        P::Glow | P::Speed | P::Alive | P::Edible | P::Fuel | P::Swimming | P::Burrow | P::Smart | P::Senses | P::Stealth | P::Charm | P::Size | P::Spread | P::Growth | P::Fertile | P::Bouncy | P::Jump | P::Conductive | P::Tameable | P::Aggressive | P::Breeds | P::Climbable | P::Slick | P::Sticky | P::Loud => 1,
        _ => 0,
    }
}
fn potency(p: &Props) -> u32 { p.iter().map(|(k, v)| v as u32 * weight(k)).sum::<u32>() / 5 }
fn base(kind: ThingKind) -> u32 { match kind { ThingKind::Block | ThingKind::Item => 2, ThingKind::Creature => 30, ThingKind::Spell | ThingKind::Building => 20 } }

/// A definition seen the same way whether it sits in the registry or is still a draft.
struct View<'a> { kind: ThingKind, props: &'a Props, rules: &'a [Rule], drops: &'a [DropDef], hp: u32, damage: u32, places: Sym, spell: Option<&'a SpellDef>, building: Option<&'a StructureDef> }
impl<'a> View<'a> {
    fn of(c: &'a Creation) -> View<'a> {
        static NONE: Props = Props::EMPTY;
        match c {
            Creation::Block(d) => View { kind: ThingKind::Block, props: &d.props, rules: &d.rules, drops: &d.drops, hp: 0, damage: 0, places: Sym::NONE, spell: None, building: None },
            Creation::Item(d) => View { kind: ThingKind::Item, props: &d.props, rules: &d.rules, drops: &[], hp: 0, damage: 0, places: d.places, spell: None, building: None },
            Creation::Species(d) => View { kind: ThingKind::Creature, props: &d.props, rules: &d.rules, drops: &d.drops, hp: d.hp as u32, damage: d.damage as u32, places: Sym::NONE, spell: None, building: None },
            Creation::Spell(d) => View { kind: ThingKind::Spell, props: &d.props, rules: &d.rules, drops: &[], hp: 0, damage: 0, places: Sym::NONE, spell: Some(d), building: None },
            Creation::Building(d) => View { kind: ThingKind::Building, props: &NONE, rules: &[], drops: &[], hp: 0, damage: 0, places: Sym::NONE, spell: None, building: Some(d) },
        }
    }
    fn of_thing(t: Thing, reg: &'a Registry) -> Option<View<'a>> {
        static NONE: Props = Props::EMPTY;
        Some(match t.kind {
            ThingKind::Block => { let d = reg.block_by_key(t.key).filter(|d| d.key == t.key && !reg.block_id(t.key).is_air())?; View { kind: t.kind, props: &d.props, rules: &d.rules, drops: &d.drops, hp: 0, damage: 0, places: Sym::NONE, spell: None, building: None } }
            ThingKind::Item => { let d = reg.item(t.key)?; View { kind: t.kind, props: &d.props, rules: &d.rules, drops: &[], hp: 0, damage: 0, places: d.places, spell: None, building: None } }
            ThingKind::Creature => { let d = reg.species(t.key)?; View { kind: t.kind, props: &d.props, rules: &d.rules, drops: &d.drops, hp: d.hp as u32, damage: d.damage as u32, places: Sym::NONE, spell: None, building: None } }
            ThingKind::Spell => { let d = reg.spell(t.key)?; View { kind: t.kind, props: &d.props, rules: &d.rules, drops: &[], hp: 0, damage: 0, places: Sym::NONE, spell: Some(d), building: None } }
            ThingKind::Building => { let d = reg.structure(t.key)?; View { kind: t.kind, props: &NONE, rules: &[], drops: &[], hp: 0, damage: 0, places: Sym::NONE, spell: None, building: Some(d) } }
        })
    }
}

/// Things an effect brings into the world, with how many.
fn product(e: &Effect, reg: &Registry) -> Option<(Thing, u32)> {
    match e {
        Effect::Drop { item, count } => Some((if reg.item_ix.contains_key(item) { Thing::item(*item) } else { Thing::block(*item) }, (*count).max(1) as u32)),
        Effect::Spawn { what: SpawnRef::Species(s), count, .. } => Some((Thing::creature(*s), (*count).max(1) as u32)),
        Effect::SetBlock { to: BlockRef::Id(b), .. } | Effect::Spread { to: BlockRef::Id(b), .. } => Some((Thing::block(*b), 1)),
        Effect::Transform { into, .. } => Some((if reg.species_ix.contains_key(into) { Thing::creature(*into) } else { Thing::block(*into) }, 1)),
        _ => None,
    }
}
/// True for effects that make more of the host itself.
fn copies_self(e: &Effect) -> bool { matches!(e, Effect::Spawn { what: SpawnRef::Same, .. } | Effect::Spread { to: BlockRef::Me, .. } | Effect::SetBlock { to: BlockRef::Me, .. }) }
fn rule_worth(r: &Rule, reg: &Registry, depth: u8) -> Worth {
    let mut w = Worth::default();
    for e in &r.effects {
        let own = match e {
            Effect::Damage { amount, .. } | Effect::Heal { amount, .. } => *amount as u32 * 2, Effect::Explode { r, power } => (*r as u32).pow(3) + *power as u32,
            Effect::ModProp { v, dur, .. } => *v as u32 / 2 + if *dur == 0 { *v as u32 } else { 0 }, Effect::Teleport { r, .. } => *r as u32 * 2, Effect::Push { force, .. } => *force as u32 / 4,
            Effect::Weather { .. } => 60, Effect::Teach { .. } => 40, Effect::Spawn { count, .. } => 20 * *count as u32, Effect::Goal { .. } | Effect::Feel { .. } => 4, _ => 2,
        };
        w.total += own;
        if depth > 0 && let Some((t, n)) = product(e, reg) { let p = thing_at(t, reg, depth - 1).times(n); w.total += p.total; w.value += p.value; w.hard = w.hard.max(p.hard); }
    }
    let often = match r.on { Trigger::Every { ticks } => (1200 / ticks.max(1) as u32).clamp(1, 6), Trigger::RandomTick => 2, _ => 1 };
    let scale = |v: u32| (v as u64 * r.chance.min(10_000) as u64 * often as u64 / 10_000).min(600) as u32;
    Worth { total: scale(w.total).max(1), value: scale(w.value), hard: w.hard }
}
fn view_worth(v: &View, reg: &Registry, depth: u8) -> Worth {
    if let Some(d) = v.building { return bill(d, reg).iter().fold(Worth { total: base(ThingKind::Building), ..Default::default() }, |a, (t, n)| a.plus(thing_at(*t, reg, depth.saturating_sub(1)).times(*n))); }
    let p = v.props; let hard = p.get(P::Hard) as u32;
    let mut w = Worth { value: p.get(P::Value) as u32 * VALUE_MOTES, hard, total: 0 };
    w.total = base(v.kind) + w.value + hard * hard / 40 + potency(p);
    if v.kind == ThingKind::Creature { w.total += v.hp / 2 + v.damage * 4; }
    if let Some(s) = v.spell { w.total += s.power as u32 * 2 + s.radius as u32 * 4 + s.range as u32 / 2; }
    for r in v.rules { let x = rule_worth(r, reg, depth); w.total += x.total; w.value += x.value; w.hard = w.hard.max(x.hard); }
    if depth > 0 {
        // what it leaves behind when broken or killed, and what it puts down when used
        for d in v.drops { let n = (d.max.max(d.min).max(1) as u32 * d.chance_pct.clamp(1, 100) as u32).div_ceil(100); let x = thing_at(d.item, reg, depth - 1).times(n); w.total += x.total; w.value += x.value; w.hard = w.hard.max(x.hard); }
        if v.places.is_some() { let x = thing_at(Thing::block(v.places), reg, depth - 1); w.total += x.total; w.value += x.value; w.hard = w.hard.max(x.hard); }
    }
    w
}
fn thing_at(t: Thing, reg: &Registry, depth: u8) -> Worth { View::of_thing(t, reg).map(|v| view_worth(&v, reg, depth)).unwrap_or_default() }

/// Worth of one of any registered thing. Unknown things are worth nothing.
pub fn of_thing(t: Thing, reg: &Registry) -> Worth { thing_at(t, reg, 2) }
/// Worth of one of a draft.
pub fn of_creation(c: &Creation, reg: &Registry) -> Worth { view_worth(&View::of(c), reg, 2) }
/// What a pile of things is worth as an offering.
pub fn of_pile(things: &[(Thing, u16)], reg: &Registry) -> Worth { things.iter().fold(Worth::default(), |a, (t, n)| if *n == 0 { a } else { a.plus(of_thing(*t, reg).times(*n as u32)) }) }
/// The trade channel: villagers credit and charge by Value alone (ws-mind/trade.rs).
pub fn trade_value(t: Thing, reg: &Registry) -> u32 { of_thing(t, reg).value / VALUE_MOTES }
/// Blocks a building is raised from, most used first. The materials are the whole price of raising it.
pub fn bill(d: &StructureDef, reg: &Registry) -> Vec<(Thing, u32)> {
    let mut n = vec![0u32; d.palette.len()];
    for l in &d.layers { for row in l { for b in row.bytes() { if let Some(i) = validate::palette_index(b) && i < n.len() { n[i] += 1; } } } }
    let mut out: Vec<(Thing, u32)> = Vec::new();
    for (i, k) in d.palette.iter().enumerate().skip(1) { if n[i] == 0 || k.as_str() == "air" || !reg.block_ix.contains_key(k) { continue; } match out.iter_mut().find(|x| x.0.key == *k) { Some(x) => x.1 += n[i], None => out.push((Thing::block(*k), n[i])) } }
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    out
}

// ---------------------------------------------------------------- nothing gives for ever

/// Common enough to be handed out for ever. A seedling counts: what it grows into still has to grow.
fn common(t: Thing, reg: &Registry) -> bool { if t.key.as_str().ends_with("_sapling") { return true; } let w = of_thing(t, reg); w.value <= COMMON_VALUE as u32 * VALUE_MOTES && w.hard <= COMMON_HARD as u32 }
fn replicates(c: &Creation) -> bool {
    let p = make::props(c);
    (matches!(c, Creation::Block(_)) && p.get(P::Spread) > 0) || (matches!(c, Creation::Species(_)) && p.get(P::Breeds) > 0) || make::rules(c).iter().any(|r| r.effects.iter().any(copies_self))
}
/// Would `c` hand out `t` for ever? It multiplies, or a rule gives `t` and nothing is used up by it.
pub fn gives_without_end(c: &Creation, t: Thing, reg: &Registry) -> bool {
    replicates(c) || make::rules(c).iter().any(|r| !(r.effects.iter().any(|e| matches!(e, Effect::Consume)) || matches!(r.on, Trigger::Died { .. } | Trigger::Broken { .. } | Trigger::Eaten)) && r.effects.iter().any(|e| product(e, reg).is_some_and(|x| x.0 == t)))
}
/// Bring a thing down to common stuff. True when it was finer than that.
pub fn mark_down(c: &mut Creation) -> bool { cap(c, P::Value, COMMON_VALUE) | cap(c, P::Hard, COMMON_HARD) }
fn cap(c: &mut Creation, p: Prop, max: u8) -> bool { match make::props_mut(c) { Some(x) if x.get(p) > max => { x.set(p, max); true } _ => false } }
/// Structural safety, free and always applied: a thing that multiplies is marked down to common stuff, and a
/// rule or drop that would hand out fine things without end is taken out. Returns what was done, in plain words.
pub fn tame(c: &mut Creation, reg: &Registry) -> Vec<String> {
    let mut notes = Vec::new(); let name = c.name().to_string(); let multiplies = replicates(c);
    if let Some(rules) = make::rules_mut(c) {
        let mut cut: Vec<String> = Vec::new();
        for r in rules.iter_mut() {
            let once = r.effects.iter().any(|e| matches!(e, Effect::Consume)) || matches!(r.on, Trigger::Died { .. } | Trigger::Broken { .. } | Trigger::Eaten);
            // a thing this world does not hold yet cannot be priced, so it cannot be handed out either (see `settle_with`)
            r.effects.retain(|e| match product(e, reg) { Some((t, _)) if !reg.exists(t) || !(common(t, reg) || (once && !multiplies)) => { cut.push(if reg.exists(t) { reg.name(t).to_lowercase() } else { t.key.as_str().replace('_', " ") }); false } _ => true });
        }
        rules.retain(|r| !r.effects.is_empty());
        cut.sort(); cut.dedup();
        if !cut.is_empty() { notes.push(format!("{name} would have gone on giving {} for ever. Nothing gives for ever: that part was left out.", cut.join(" and "))); }
    }
    if let Creation::Block(BlockDef { drops, .. }) | Creation::Species(SpeciesDef { drops, .. }) = c { drops.retain(|x| reg.exists(x.item)); }
    if multiplies {
        let fine = cap(c, P::Value, COMMON_VALUE) | cap(c, P::Hard, COMMON_HARD);
        let drops = match c { Creation::Block(d) => Some(&mut d.drops), Creation::Species(d) => Some(&mut d.drops), _ => None };
        let before = drops.as_ref().map_or(0, |d| d.len());
        if let Some(d) = drops { d.retain(|x| common(x.item, reg)); if d.len() != before { notes.push(format!("{name} multiplies, so it may only leave common things behind.")); } }
        if fine { notes.push(format!("{name} multiplies by itself, so the world marked it down: anything that spreads is worth what grass is worth.")); }
    }
    notes
}

// ---------------------------------------------------------------- the offering

#[derive(Clone, Copy, Debug)]
pub struct Offer<'a> { /** what goes in, consumed whatever comes out */ pub things: &'a [(Thing, u16)], /** Wonder the maker holds */ pub wonder: u16, pub fused: bool, /** this exact thing already exists here: no fee */ pub known: bool, /** most copies one making may give (blocks) */ pub max_count: u16 }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quote { /** copies made */ pub count: u16, /** Wonder to take */ pub wonder: u16, /** 100 = as asked, else the tier it was shrunk to */ pub pct: u32, pub need: Worth, pub have: Worth, /** for the page */ pub notes: Vec<String> }

fn fee(o: &Offer) -> u16 { if o.known { 0 } else if o.fused { FEE_FUSE } else { FEE_DESCRIBE } }
/// Wonder that covers what `have` lacks for `need`.
pub fn wonder_gap(need: Worth, have: Worth) -> u32 {
    let motes = need.total.saturating_sub(have.total).max(need.value.saturating_sub(have.value));
    motes.div_ceil(MOTES_PER_WONDER) + need.hard.saturating_sub(have.hard.max(FREE_HARD)).div_ceil(HARD_PER_WONDER)
}
/// The same thing at `pct` of its strength. 100 returns it unchanged. Shrunk things get their own key, so the
/// cheap one can never be swapped for the real one by registering it again.
pub fn shrunk(c: &Creation, pct: u32) -> Creation {
    let mut c = c.clone(); if pct >= 100 { return c; }
    let Some(&(_, slug, word)) = TIERS.iter().find(|t| t.0 <= pct) else { return c };
    if let Some(p) = make::props_mut(&mut c) {
        for &k in Prop::ALL { if weight(k) > 0 || matches!(k, P::Hard | P::Value) { p.set(k, (p.get(k) as u32 * pct / 100) as u8); } }
    }
    let scale = |v: u32| (v * pct / 100).max(1);
    match &mut c {
        Creation::Block(d) => {
            if pct <= 50 { d.props.set(P::Brittle, d.props.get(P::Brittle).max(60)); }
            if pct == 0 { d.rules.clear(); d.drops.clear(); d.no_drop = false; }
        }
        Creation::Item(d) => { if pct <= 50 { d.props.set(P::Brittle, d.props.get(P::Brittle).max(60)); }
            d.damage_pct = scale(d.damage_pct as u32) as u16; if pct == 0 { d.rules.clear(); d.places = Sym::NONE; d.workable = false; } }
        Creation::Species(d) => { d.hp = if d.hp == 0 { 0 } else { scale(d.hp as u32) as u16 }; d.damage = (d.damage as u32 * pct / 100) as u8; if pct == 0 { d.rules.clear(); d.drops.clear(); } }
        Creation::Spell(d) => { d.power = scale(d.power as u32) as u8; d.radius = scale(d.radius as u32) as u8; if pct == 0 { d.rules.clear(); } }
        Creation::Building(_) => return c,
    }
    let name = format!("{word} {}", c.name()); let key = Sym::new(&format!("{}.{slug}", c.thing().key.as_str().chars().take(38).collect::<String>()));
    let lore = "It looks the part. That is all it does.".to_string();
    match &mut c {
        Creation::Block(d) => { d.key = key; d.name = name; d.lore = lore; } Creation::Item(d) => { d.key = key; d.name = name; d.lore = lore; }
        Creation::Species(d) => { d.key = key; d.plural = make::plural(&name); d.name = name; d.lore = lore; } Creation::Spell(d) => { d.key = key; d.name = name; d.lore = lore; } Creation::Building(_) => {}
    }
    c
}
fn pile_words(things: &[(Thing, u16)], reg: &Registry) -> String {
    let mut v: Vec<String> = things.iter().filter(|x| x.1 > 0).take(3).map(|(t, n)| format!("{n} {}", reg.name(*t).to_lowercase())).collect();
    if v.is_empty() { return "nothing at all".into(); }
    let last = v.pop().unwrap_or_default(); if v.is_empty() { last } else { format!("{} and {last}", v.join(", ")) }
}
/// Something everyone has seen that is worth about `motes`, for "it would take an offering like ...".
fn like(need: Worth, reg: &Registry) -> String {
    let mut best: Option<(u32, Sym)> = None;
    for d in reg.items.iter().filter(|d| d.origin == Origin::Core && d.role == ItemRole::Material) {
        let w = of_thing(Thing::item(d.key), reg); if w.hard + FREE_HARD < need.hard || w.value == 0 && need.value > 0 { continue; }
        let n = need.total.div_ceil(w.total.max(1)).max(need.value.div_ceil(w.value.max(1))); if n == 0 || n > 64 { continue; }
        if best.is_none_or(|b| (n, d.key) < b) { best = Some((n, d.key)); }
    }
    match best { Some((1, k)) => reg.name(Thing::item(k)).to_lowercase(), Some((n, k)) => format!("{n} {}", reg.name(Thing::item(k)).to_lowercase()), None => "the hardest, rarest thing you can carry".into() }
}
fn short_line(c: &Creation, need: Worth, have: Worth, o: &Offer, tier: &str, more: u32, reg: &Registry) -> String {
    let (name, gave) = (c.name().to_string(), pile_words(o.things, reg)); let lower = name.to_lowercase();
    let take = format!("The real one would take {more} more Wonder, or an offering like {}.", like(need, reg));
    if need.hard > have.hard.max(FREE_HARD) && need.value <= have.value {
        format!("Nothing you offered is harder than {}, and wishing is soft. The world made a {tier} {lower}: handsome, and it will not survive being used. {take}", if o.things.is_empty() { "your own hands".into() } else { gave })
    } else if need.value > have.value {
        format!("The world looked through your offering for anything precious and found {gave}. So here is a {tier} {lower}: it will fool a fenhen, not a trader. {take}")
    } else {
        format!("{name} wants more than {gave}. The world made as much of it as that buys: a {tier} one. {take}")
    }
}
/// Price a making and, when the offering falls short, shrink the creation to what was paid for. Pure: the caller
/// takes `quote.wonder` and the offered things. Err = refused, with the line to show.
pub fn settle(c: &mut Creation, o: &Offer, reg: &Registry) -> Result<Quote, String> {
    let mut notes = tame(c, reg);
    let fee = fee(o); let have = of_pile(o.things, reg);
    if let Creation::Building(_) = c {
        // A building is a plan: describing it costs the fee, raising it costs its materials (`bill`).
        if o.wonder < fee { return Err(format!("A plan is a new idea, and new ideas cost {fee} Wonder. You have {}. Go and look at something you have never seen.", o.wonder)); }
        return Ok(Quote { count: 1, wonder: fee, pct: 100, need: of_creation(c, reg), have, notes });
    }
    if o.wonder < fee { return Err(format!("Even a small new thing costs {fee} Wonder to begin, and your jar holds {}. Wonder comes from firsts: go somewhere, meet something, survive something.", o.wonder)); }
    let unit = of_creation(c, reg);
    let afford = |u: Worth| (o.max_count.max(1) as u32).min(have.total.checked_div(u.total).unwrap_or(u32::MAX)).min(have.value.checked_div(u.value).unwrap_or(u32::MAX)).max(1);
    let count = afford(unit); let need = unit.times(count);
    let full = fee as u32 + wonder_gap(need, have);
    if full <= o.wonder as u32 { return Ok(Quote { count: count as u16, wonder: full as u16, pct: 100, need, have, notes }); }
    for &(pct, slug, _) in &TIERS {
        let small = shrunk(c, pct); let u = of_creation(&small, reg); let cost = fee as u32 + wonder_gap(u, have);
        if cost > o.wonder as u32 { continue; }
        notes.insert(0, short_line(c, unit, have, o, slug, full - o.wonder as u32, reg));
        *c = small;
        return Ok(Quote { count: 1, wonder: cost as u16, pct, need: u, have, notes });
    }
    let name = c.name().to_lowercase(); let more = full - o.wonder as u32;
    Err(match c {
        Creation::Species(_) => format!("Life is never made from nothing. Even a pretend {name} wants {more} more Wonder, or something that was once alive to start from. You offered {}.", pile_words(o.things, reg)),
        Creation::Spell(_) => format!("A spell is the dearest kind of nothing. {} wants {more} more Wonder than your jar holds; even a pretend one will not come for {}.", c.name(), pile_words(o.things, reg)),
        _ => format!("Even a pretend {name} has to be made of something. You offered {}. Hold anything at all and try again: a stick will do.", pile_words(o.things, reg)),
    })
}
/// `settle` for a sentence that invents other things on the way ("a tree that grows gold apples" also makes the
/// gold apple). The parts are priced as if they were already in the world, and a part that would be handed out
/// again and again is marked down to common stuff first. Register the parts as they come back.
pub fn settle_with(c: &mut Creation, parts: &mut [Creation], o: &Offer, reg: &Registry) -> Result<Quote, String> {
    if parts.is_empty() { return settle(c, o, reg); }
    let mut marked: Vec<String> = Vec::new();
    for p in parts.iter_mut() { if gives_without_end(c, p.thing(), reg) && mark_down(p) { marked.push(p.name().to_lowercase()); } }
    let mut with = reg.clone();
    for p in parts.iter() { with.insert(p.clone(), true); }
    with.rebuild(&[]);
    for p in parts.iter_mut() { let _ = tame(p, &with); }
    let mut q = settle(c, o, &with)?;
    if !marked.is_empty() { q.notes.push(format!("What it gives without end ({}) is marked down to common stuff: pretty, and worth what grass is worth.", marked.join(", "))); }
    Ok(q)
}
/// `settle` without changing the draft: what it would cost and how it would come out.
pub fn quote(c: &Creation, o: &Offer, reg: &Registry) -> Result<Quote, String> { settle(&mut c.clone(), o, reg) }
/// After an AI refined a forming draft: it may restyle, never enrich. Returns true when it had to be cut back.
pub fn clamp_to(c: &mut Creation, paid: Worth, reg: &Registry) -> bool {
    let _ = tame(c, reg);
    if of_creation(c, reg).within(paid) { return false; }
    let Some(orig) = make::props_mut(c).map(|p| *p) else { return false };
    let at = |c: &mut Creation, pct: u32| { if let Some(p) = make::props_mut(c) { for &k in Prop::ALL { if weight(k) > 0 || matches!(k, P::Hard | P::Value) { p.set(k, (orig.get(k) as u32 * pct / 100) as u8); } } } };
    // give up what it leaves behind first, then its last habits, before it is watered down below half
    loop {
        let (mut lo, mut hi) = (0u32, 100u32);
        while lo < hi { let mid = (lo + hi).div_ceil(2); at(c, mid); if of_creation(c, reg).within(paid) { lo = mid; } else { hi = mid - 1; } }
        at(c, lo);
        if lo >= 50 && of_creation(c, reg).within(paid) { break; }
        let shed = match c { Creation::Block(BlockDef { drops, .. }) | Creation::Species(SpeciesDef { drops, .. }) if !drops.is_empty() => { drops.pop(); true } _ => false } || make::rules_mut(c).is_some_and(|r| r.len() > 1 && r.pop().is_some());
        if !shed { break; }
    }
    if !of_creation(c, reg).within(paid) { if let Some(r) = make::rules_mut(c) { r.clear(); } match c { Creation::Block(d) => d.drops.clear(), Creation::Species(d) => { d.drops.clear(); d.hp = d.hp.min(1); d.damage = 0; } Creation::Item(d) => d.places = Sym::NONE, _ => {} } }
    true
}

// ---------------------------------------------------------------- the other ways matter changes hands

/// What taking a thing apart gives back: never more than `DISMANTLE_PCT` of what went in, never anything finer
/// or harder than the thing itself. Player creations return parents, crafted things return recipe inputs.
pub fn dismantle(t: Thing, reg: &Registry) -> Vec<(Thing, u16)> {
    let me = of_thing(t, reg); if me.total == 0 { return Vec::new(); }
    let mut parts: Vec<(Thing, u32)> = Vec::new();
    match make::from_registry(t, reg).as_ref().map(make::origin) {
        Some(Origin::Player { parents, .. }) if !parents.is_empty() => for p in parents { match parts.iter_mut().find(|x| x.0 == *p) { Some(x) => x.1 += DISMANTLE_PCT, None => parts.push((*p, DISMANTLE_PCT)) } },
        Some(Origin::Core) => if let Some(r) = reg.recipes.iter().filter(|r| r.output.0 == t && r.material_units == 0).min_by_key(|r| r.key) {
            // per-unit share of each exact input, in hundredths
            for (ing, n) in &r.inputs { if let Ingredient::Exact(x) = ing { parts.push((*x, *n as u32 * DISMANTLE_PCT / r.output.1.max(1) as u32)); } }
        },
        _ => {}
    }
    let budget = Worth { total: me.total * DISMANTLE_PCT / 100, value: me.value * DISMANTLE_PCT / 100, hard: me.hard };
    let mut out = Vec::new(); let mut got = Worth::default();
    parts.sort_by_key(|(p, _)| (of_thing(*p, reg).total, *p));
    for (p, hundredths) in parts {
        let w = of_thing(p, reg); if p == t || w.total == 0 || w.hard > budget.hard.max(FREE_HARD) { continue; }
        let mut n = hundredths / 100;
        while n > 0 && !(got.total + w.total * n <= budget.total && got.value + w.value * n <= budget.value) { n -= 1; }
        if n > 0 { got = got.plus(w.times(n)); out.push((p, n.min(u16::MAX as u32) as u16)); }
    }
    out
}
/// What a turning spell may make of `from` when it reaches for `want`: `want` itself if it is no finer, else the
/// registered thing of that kind closest to `want` that `from` can pay for. The note says why it fell short.
pub fn transmute(from: Thing, want: Thing, reg: &Registry) -> (Thing, Option<String>) {
    let have = of_thing(from, reg); let target = of_thing(want, reg);
    if !reg.exists(want) || want.kind != from.kind || !matches!(from.kind, ThingKind::Block | ThingKind::Item) { return (from, Some(format!("{} will not turn into that.", reg.name(from)))); }
    if target.within(have) { return (want, None); }
    let wp = reg.props(want); let mut best: Option<(u32, Sym)> = None;
    let mut see = |key: Sym, p: &Props, core: bool| { if !core { return; } let t = Thing { kind: from.kind, key }; if of_thing(t, reg).within(have) { let d = wp.distance(p); if best.is_none_or(|b| (d, key) < b) { best = Some((d, key)); } } };
    match from.kind { ThingKind::Block => for d in reg.blocks.iter().skip(1).filter(|d| d.key.is_some()) { see(d.key, &d.props, d.origin == Origin::Core) }, _ => for d in &reg.items { see(d.key, &d.props, d.origin == Origin::Core) } }
    let got = best.map(|b| Thing { kind: from.kind, key: b.1 }).unwrap_or(from);
    let became = if got == from { "it stayed what it was".to_string() } else { format!("it became {} instead", reg.name(got).to_lowercase()) };
    (got, Some(format!("{} is not enough to become {}. A turning only rearranges what is there: {became}, and {} more Wonder would have made up the difference.", reg.name(from), reg.name(want).to_lowercase(), wonder_gap(target, have))))
}
/// Wonder a spell costs on top of its sway: strong magic is paid for, weak magic is free.
pub fn spell_wonder(s: &SpellDef) -> u16 { if s.power > 80 { 2 } else if s.power > 60 { 1 } else { 0 } }

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn reg() -> Registry { ws_content::content().registry.clone() }
    fn item(k: &str) -> Thing { Thing::item(Sym::new(k)) }
    fn block(k: &str) -> Thing { Thing::block(Sym::new(k)) }
    fn add(reg: &mut Registry, mut c: Creation, parents: Vec<Thing>) -> Thing {
        let o = Origin::Player { parents, words: String::new() };
        match &mut c { Creation::Block(d) => d.origin = o, Creation::Item(d) => d.origin = o, Creation::Species(d) => d.origin = o, Creation::Spell(d) => d.origin = o, Creation::Building(d) => d.origin = o }
        let t = c.thing(); assert!(reg.insert(c, true)); reg.rebuild(&[]); t
    }
    /// Things spread over the whole range of worth, the same every run.
    fn sample(reg: &Registry, n: usize) -> Vec<Thing> {
        let mut all: Vec<(u32, Thing)> = reg.blocks.iter().skip(1).filter(|d| d.key.is_some()).map(|d| Thing::block(d.key)).chain(reg.items.iter().map(|d| Thing::item(d.key))).map(|t| (of_thing(t, reg).total, t)).collect();
        all.sort();
        (0..n).map(|i| all[i * (all.len() - 1) / (n - 1).max(1)].1).collect()
    }

    #[test]
    fn worth_follows_value_hardness_and_power() {
        let r = reg();
        let (stick, stone, keening) = (of_thing(item("stick"), &r), of_thing(block("stone"), &r), of_thing(item("keening"), &r));
        assert!(stick.total < 60 && stone.total < 120, "common things are cheap: stick {stick:?}, stone {stone:?}");
        assert!(keening.total > 8 * stick.total && keening.hard > 90, "the last metal is dear: {keening:?}");
        assert!(of_thing(item("careful_crown"), &r).value >= 900, "relics carry value");
        assert_eq!(of_thing(item("no_such_thing"), &r), Worth::default());
        let wolf = of_thing(Thing::creature(Sym::new("wolf")), &r); assert!(wolf.total >= 60, "life is never cheap: {wolf:?}");
    }

    #[test]
    fn a_beginner_gets_a_glass_sword_and_is_told_what_the_real_one_takes() {
        let r = reg();
        let made = crate::describe("a diamond sword", &r).expect("describe always makes something");
        let full = of_creation(&made.creation, &r);
        assert!(full.total > 300 && full.hard >= 50, "a diamond sword is dear: {full:?}");
        // a stick and three Wonder
        let pile = [(item("stick"), 1)]; let o = Offer { things: &pile, wonder: 3, fused: false, known: false, max_count: 1 };
        let mut c = made.creation.clone(); let q = settle(&mut c, &o, &r).expect("shrunk, not refused");
        assert!(q.pct < 100 && q.wonder <= 3 && c.thing() != made.creation.thing(), "a different, lesser thing: {q:?}");
        assert!(of_creation(&c, &r).value == 0 || of_creation(&c, &r).value <= of_pile(&pile, &r).value + 25, "worthless to a trader");
        println!("{}", q.notes[0]);
        assert!(q.notes[0].contains("more Wonder") && q.notes[0].contains("1 stick"), "says what was offered and what it would take: {}", q.notes[0]);
        // nothing at all in the jar: refused, with a reason
        let e = settle(&mut made.creation.clone(), &Offer { wonder: 0, ..o }, &r).unwrap_err(); println!("{e}"); assert!(e.contains("Wonder"));
        // enough Wonder: the real thing
        let rich = Offer { wonder: 400, ..o }; let mut c = made.creation.clone(); let q = settle(&mut c, &rich, &r).unwrap();
        assert!(q.pct == 100 && c == made.creation && q.wonder as u32 >= full.total / MOTES_PER_WONDER);
    }

    #[test]
    fn every_fusion_gives_back_no_more_than_went_in() {
        let mut r = reg(); let s = sample(&r, 34); let mut made_things = Vec::new(); let mut checked = 0;
        for (i, &a) in s.iter().enumerate() { for &b in &s[i..] {
            let Ok(m) = crate::fuse(a, b, None, &r) else { continue };
            let pile = [(a, 1), (b, 1)]; let have = of_pile(&pile, &r);
            for wonder in [0u16, 5, 40] {
                let mut c = m.creation.clone();
                // with an empty jar the fee is waived, so that what is tested is matter alone
                let Ok(q) = settle(&mut c, &Offer { things: &pile, wonder, fused: true, known: wonder == 0, max_count: 4 }, &r) else { assert!(wonder < 40, "{a:?}+{b:?} refused with a full jar"); continue };
                let out = of_creation(&c, &r).times(q.count as u32);
                let paid = Worth { total: have.total + q.wonder as u32 * MOTES_PER_WONDER, value: have.value + q.wonder as u32 * MOTES_PER_WONDER, hard: have.hard.max(FREE_HARD) + q.wonder as u32 * HARD_PER_WONDER };
                assert!(out.within(paid) && q.wonder <= wonder, "{a:?} + {b:?} with {wonder} Wonder: out {out:?} x{} > paid {paid:?}", q.count);
                if wonder == 0 { assert_eq!(q.wonder, 0); if made_things.len() < 40 && checked % 7 == 0 { made_things.push((c, vec![a, b])); } }
                checked += 1;
            }
        } }
        assert!(checked > 1000, "only {checked} fusions checked");
        // second and third generation: creations fused with each other and with themselves
        let mut gen2: Vec<Thing> = made_things.into_iter().map(|(c, p)| add(&mut r, c, p)).collect(); gen2.dedup();
        let mut deep = 0;
        for round in 0..2 {
            let mut next = Vec::new();
            for (i, &a) in gen2.iter().enumerate() { for &b in gen2[i..].iter().step_by(3 + round) {
                let Ok(m) = crate::fuse(a, b, None, &r) else { continue };
                let pile = [(a, 1), (b, 1)]; let have = of_pile(&pile, &r); let mut c = m.creation.clone();
                let Ok(q) = settle(&mut c, &Offer { things: &pile, wonder: 0, fused: true, known: true, max_count: 4 }, &r) else { continue };
                assert!(of_creation(&c, &r).times(q.count as u32).within(have), "deep fusion {a:?} + {b:?} made worth");
                deep += 1; if next.len() < 12 { next.push((c, vec![a, b])); }
            } }
            gen2 = next.into_iter().map(|(c, p)| add(&mut r, c, p)).collect();
        }
        assert!(deep > 60, "only {deep} deep fusions");
    }

    #[test]
    fn describing_makes_nothing_from_nothing() {
        let r = reg(); let mut n = 0;
        let piles: [&[(Thing, u16)]; 4] = [&[], &[(item("stick"), 3)], &[(block("stone"), 8)], &[(item("russet"), 2), (item("hide"), 1)]];
        for words in ["a diamond sword", "a golden apple", "a tree that grows gold apples", "a wolf that drops diamonds", "glowing moss that spreads", "a harrow pick", "an exploding chicken", "a tiny dragon that breathes fire",
            "a block of solid gold", "a healing flower", "a keening helm", "a fish made of lightning", "a stone that turns into treasure", "bread that never runs out", "a magic wand of ice", "a cloud you can stand on", "a rabbit that lays gems", "a lantern that never goes out"] {
            let Ok(m) = crate::describe(words, &r) else { continue };
            for pile in piles { for wonder in [0u16, 2, 6, 30] {
                let have = of_pile(pile, &r); let mut c = m.creation.clone();
                let Ok(q) = settle(&mut c, &Offer { things: pile, wonder, fused: false, known: false, max_count: 4 }, &r) else { continue };
                let out = of_creation(&c, &r).times(q.count as u32); let w = (q.wonder - FEE_DESCRIBE.min(q.wonder)) as u32;
                let paid = Worth { total: have.total + w * MOTES_PER_WONDER, value: have.value + w * MOTES_PER_WONDER, hard: have.hard.max(FREE_HARD) + w * HARD_PER_WONDER };
                assert!(q.wonder >= FEE_DESCRIBE && q.wonder <= wonder && out.within(paid), "\"{words}\" with {pile:?} and {wonder} Wonder: {out:?} > {paid:?}");
                assert!(!replicates(&c) || (make::props(&c).get(P::Value) <= COMMON_VALUE && make::props(&c).get(P::Hard) <= COMMON_HARD), "\"{words}\" multiplies and is fine");
                for rule in make::rules(&c) { let once = rule.effects.iter().any(|e| matches!(e, Effect::Consume)) || matches!(rule.on, Trigger::Died { .. } | Trigger::Broken { .. } | Trigger::Eaten);
                    for e in &rule.effects { if let Some((t, _)) = product(e, &r) { assert!(common(t, &r) || (once && !replicates(&c)), "\"{words}\" hands out {t:?} for ever"); } } }
                n += 1;
            } }
        }
        assert!(n > 100, "only {n} describes priced");
    }

    #[test]
    fn things_a_sentence_invents_on_the_way_are_priced_too() {
        let r = reg(); let mut n = 0;
        for words in ["a tree that grows gold apples", "a wolf that drops diamonds", "a chicken that lays golden eggs", "a stone that spawns ruby beetles", "a flower that drops silver coins when eaten"] {
            let Ok((m, parts)) = crate::describe_parts(words, &r) else { continue };
            let mut parts: Vec<Creation> = parts.into_iter().map(|p| p.creation).collect(); if parts.is_empty() { continue; }
            // alone: whatever the world cannot price yet is not handed out
            let mut alone = m.creation.clone(); let _ = settle(&mut alone, &Offer { things: &[], wonder: 500, fused: false, known: false, max_count: 1 }, &r).unwrap();
            for rule in make::rules(&alone) { for e in &rule.effects { if let Some((t, _)) = product(e, &r) { assert!(r.exists(t), "\"{words}\" hands out unpriced {t:?}"); } } }
            // together: priced as a whole, and nothing fine is given without end
            let mut c = m.creation.clone(); let pile = [(item("stick"), 2)];
            let q = settle_with(&mut c, &mut parts, &Offer { things: &pile, wonder: 500, fused: false, known: false, max_count: 1 }, &r).unwrap();
            let mut with = r.clone(); for p in &parts { with.insert(p.clone(), true); } with.rebuild(&[]);
            let out = of_creation(&c, &with); let w = (q.wonder - FEE_DESCRIBE) as u32; let have = of_pile(&pile, &r);
            assert!(out.within(Worth { total: have.total + w * MOTES_PER_WONDER, value: have.value + w * MOTES_PER_WONDER, hard: have.hard.max(FREE_HARD) + w * HARD_PER_WONDER }), "\"{words}\": {out:?} for {} Wonder", q.wonder);
            for rule in make::rules(&c) { let once = rule.effects.iter().any(|e| matches!(e, Effect::Consume)) || matches!(rule.on, Trigger::Died { .. } | Trigger::Broken { .. } | Trigger::Eaten);
                for e in &rule.effects { if let Some((t, _)) = product(e, &with) { assert!(common(t, &with) || (once && !replicates(&c)), "\"{words}\" gives {t:?} for ever: {:?}", of_thing(t, &with)); } } }
            n += 1;
        }
        println!("{n} sentences with invented parts priced");
    }

    #[test]
    fn taking_apart_and_turning_never_gain() {
        let r = reg(); let mut n = 0;
        for rec in &r.recipes {
            let t = rec.output.0; let me = of_thing(t, &r); let parts = dismantle(t, &r); let back = of_pile(&parts, &r);
            assert!(back.total <= me.total && back.value <= me.value && back.hard <= me.hard.max(FREE_HARD), "dismantling {t:?} gives {back:?} from {me:?}");
            // never more of an input than one output's share of it
            if let Some(first) = r.recipes.iter().filter(|x| x.output.0 == t && x.material_units == 0).min_by_key(|x| x.key) {
                for (p, k) in &parts { let put: u32 = first.inputs.iter().filter(|(i, _)| *i == Ingredient::Exact(*p)).map(|x| x.1 as u32).sum(); assert!(*k as u32 * first.output.1.max(1) as u32 * 100 <= put * DISMANTLE_PCT, "{t:?} returns {k} {p:?} of {put}"); }
            }
            n += parts.len();
        }
        assert!(n > 50, "dismantling returned almost nothing ({n})");
        let s = sample(&r, 40);
        for &a in &s { for &b in &s { let (got, note) = transmute(a, b, &r); assert!(of_thing(got, &r).within(of_thing(a, &r)), "turning {a:?} toward {b:?} gave {got:?}"); assert!(note.is_some() || got == b); } }
        let (got, note) = transmute(block("loam"), block("harrow_ore"), &r); assert_ne!(got, block("harrow_ore")); println!("{}", note.unwrap());
    }

    /// Exhaustive search over small packs: fuse, take apart, turn, describe and trade at par, five steps deep.
    /// No state reachable without Wonder may hold more worth, more value or anything harder than the start.
    #[test]
    fn no_loop_of_makings_turns_a_profit() {
        let mut r = reg();
        let market = [item("stick"), block("stone"), item("russet"), item("bellmetal"), item("harrow"), item("salt_pinch"), item("hide"), block("plank"), block("clearpane"), item("lumen_dust")];
        let words = ["a diamond sword", "a golden apple", "a glowing stone"];
        let start: Vec<Vec<Thing>> = vec![vec![item("stick"), item("stick"), block("stone")], vec![item("russet"), item("russet"), item("hide")], vec![item("harrow"), block("plank"), item("salt_pinch")], vec![block("stone"), block("stone"), block("stone"), block("stone")]];
        let pot = |bag: &[Thing], r: &Registry| bag.iter().fold(Worth::default(), |a, t| a.plus(of_thing(*t, r)));
        let (mut states, mut steps) = (0u32, 0u32);
        for s0 in start {
            let limit = pot(&s0, &r); let limit = Worth { hard: limit.hard.max(FREE_HARD), ..limit };
            let mut seen: BTreeSet<Vec<Thing>> = BTreeSet::new(); let mut frontier = vec![{ let mut s = s0.clone(); s.sort(); s }];
            for _depth in 0..5 {
                let mut next = Vec::new();
                for bag in frontier { if !seen.insert(bag.clone()) || seen.len() > 1500 { continue; } states += 1;
                    let mut push = |mut b: Vec<Thing>, r: &Registry, how: &str| { b.sort(); let p = pot(&b, r); assert!(p.within(limit), "profit by {how}: {b:?} is {p:?}, started with {limit:?}"); steps += 1; if b.len() <= 5 { next.push(b); } };
                    for i in 0..bag.len() {
                        let rest = |skip: &[usize]| -> Vec<Thing> { bag.iter().enumerate().filter(|(k, _)| !skip.contains(k)).map(|x| *x.1).collect() };
                        for j in i + 1..bag.len() {
                            let (a, b) = (bag[i], bag[j]); let Ok(m) = crate::fuse(a, b, None, &r) else { continue };
                            let pile = [(a, 1), (b, 1)]; let mut c = m.creation;
                            let Ok(q) = settle(&mut c, &Offer { things: &pile, wonder: 0, fused: true, known: false, max_count: 4 }, &r) else { continue };
                            let t = if r.exists(c.thing()) { c.thing() } else { add(&mut r, c, vec![a, b]) };
                            let mut nb = rest(&[i, j]); for _ in 0..q.count { nb.push(t); } push(nb, &r, "fusing");
                        }
                        let mut nb = rest(&[i]); for (p, n) in dismantle(bag[i], &r) { for _ in 0..n { nb.push(p); } } push(nb, &r, "taking apart");
                        for &want in &market { let (got, _) = transmute(bag[i], want, &r); if got != bag[i] { let mut nb = rest(&[i]); nb.push(got); push(nb, &r, "turning"); }
                            // a trade at par: a villager never credits more Value than the thing has
                            if want != bag[i] && trade_value(want, &r) <= trade_value(bag[i], &r) && of_thing(want, &r).within(of_thing(bag[i], &r)) { let mut nb = rest(&[i]); nb.push(want); push(nb, &r, "trading"); } }
                        for w in words { let Ok(m) = crate::describe(w, &r) else { continue }; let pile = [(bag[i], 1)]; let mut c = m.creation;
                            // the fee is waived here on purpose: even a free idea must not create matter
                            let Ok(q) = settle(&mut c, &Offer { things: &pile, wonder: 0, fused: false, known: true, max_count: 4 }, &r) else { continue };
                            let t = if r.exists(c.thing()) { c.thing() } else { add(&mut r, c, vec![]) };
                            let mut nb = rest(&[i]); for _ in 0..q.count { nb.push(t); } push(nb, &r, "describing"); }
                    }
                }
                frontier = next;
            }
        }
        println!("loop search: {states} packs, {steps} steps, no profit");
        assert!(states > 300 && steps > 3000, "the search was too small: {states} packs, {steps} steps");
    }

    #[test]
    fn an_ai_may_restyle_but_not_enrich() {
        let r = reg(); let m = crate::fuse(block("stone"), item("stick"), None, &r).unwrap(); let paid = of_creation(&m.creation, &r);
        let mut rich = m.creation.clone(); if let Some(p) = make::props_mut(&mut rich) { p.set(P::Value, 100); p.set(P::Hard, 100); p.set(P::Magic, 90); }
        assert!(clamp_to(&mut rich, paid, &r) && of_creation(&rich, &r).within(paid));
        let mut same = m.creation.clone(); assert!(!clamp_to(&mut same, paid, &r) && same == m.creation);
    }
}
