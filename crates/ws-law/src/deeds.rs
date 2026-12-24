//! Events -> deeds. A deed is one countable thing somebody did to one kind of thing.
use crate::{ledger::{split_topic, Ledger}, state::Who};
use ws_types::*;

#[derive(Clone, Copy, Debug)]
pub struct Deed { pub who: Who, pub verb: Verb, pub what: Thing, pub n: u32, pub pos: BlockPos, /** percent multiplier, 100 = plain */ pub extra: u32, /** the victim, listener or animal */ pub other: EntityId }

/// Base points of one unit.
pub fn base_pts(v: Verb) -> u32 {
    use Verb::*;
    match v {
        Dig | Place => 2, Fell | Harvest => 12, Kill => 60, Hurt => 40, Plant => 15, Craft => 25, Fuse => 150, Describe => 250, Cast => 40, Miscast => 60, Talk => 20, Claim => 120,
        Give => 80, Steal => 150, Trade => 30, Feed => 20, Tame => 100, Eat | Light => 5, Burn => 30, Sleep => 100, Walk | Swim => 10, Discover => 50, Die => 200, Idle => 20, Neglect => 0, Build => 50, Worship => 120, Break => 6,
    }
}

/// Keys this crate looks for in content. Interned once.
#[derive(Clone, Copy)]
pub struct Syms {
    pub villager: Sym, pub trunk: Sym, pub crop: Sym, pub sapling: Sym, pub seed: Sym, pub ore: Sym, pub crystal: Sym, pub plant: Sym, pub flower: Sym, pub fungus: Sym, pub leaf: Sym,
    pub built: Sym, pub station: Sym, pub light: Sym, pub bird: Sym, pub bind: Sym, pub bind_leaf: Sym, pub bind_sapling: Sym, pub bind_fruit: Sym, pub bind_trunk: Sym, pub nothing: Sym, pub you: Sym, pub creed: Sym,
}
impl Default for Syms {
    fn default() -> Self {
        let s = Sym::new;
        Syms { villager: s("villager"), trunk: s("trunk"), crop: s("crop"), sapling: s("sapling"), seed: s("seed"), ore: s("ore"), crystal: s("crystal"), plant: s("plant"), flower: s("flower"), fungus: s("fungus"), leaf: s("leaf"),
            built: s("built"), station: s("station"), light: s("light"), bird: s("bird"), bind: s(BIND), bind_leaf: s("bind.leaf"), bind_sapling: s("bind.sapling"), bind_fruit: s("bind.fruit"), bind_trunk: s("bind.trunk"), nothing: s("no.such.thing"), you: s("you"), creed: s("creed") }
    }
}

/// The kind a key has in this world, for things that are only known by name (claims, drops, topics).
pub fn thing_of(reg: &Registry, key: Sym) -> Thing {
    let kind = if reg.species_ix.contains_key(&key) { ThingKind::Creature } else if reg.block_ix.contains_key(&key) { ThingKind::Block } else if reg.item_ix.contains_key(&key) { ThingKind::Item } else if reg.spell_ix.contains_key(&key) { ThingKind::Spell } else { ThingKind::Building };
    Thing { kind, key }
}
/// Host kind, tags and effective properties of a thing, for `Sel::matches`.
pub fn facts<'a>(reg: &'a Registry, t: Thing, sy: &Syms) -> (Kinds, &'a [Sym], Props) {
    let kind = match t.kind { ThingKind::Block => Kinds::BLOCK, ThingKind::Item => Kinds::ITEM, ThingKind::Creature => if t.key == sy.villager { Kinds::VILLAGER } else { Kinds::CREATURE }, ThingKind::Spell => Kinds::SPELL, ThingKind::Building => if t.key == sy.you { Kinds::PLAYER } else { Kinds::ANY } };
    if t.key.is_none() || !reg.exists(t) { return (kind, &[], Props::EMPTY); }
    (kind, reg.tags(t), reg.props(t))
}

/// What kind of deed a sentence is. Calling something holy is preaching, calling it worth money is business, a good word about
/// somebody is only talk; the rest are claims about how things are.
pub fn said_as(pred: Sym) -> Verb {
    let p = pred.as_str(); match p.strip_prefix("not_").unwrap_or(p) { "is_god" | "is_sacred" | "is_holy" | "is_forbidden" => Verb::Worship, "is_valuable" => Verb::Trade, "is_friend" | "is_safe" | "helped" | "loves" => Verb::Talk, _ => Verb::Claim }
}

pub struct Ctx<'a> { pub w: &'a dyn WorldRead, pub sy: &'a Syms, pub harvested: &'a [BlockPos], pub planted: &'a [BlockPos] }

fn who_of(w: &dyn WorldRead, actor: EntityId) -> Option<Who> {
    if actor == EntityId::PLAYER { Some(Who::You) } else if actor.is_none() { None } else { w.entity(actor).filter(|i| i.kind == Kinds::VILLAGER).map(|_| Who::Folk) }
}

/// One event -> at most one deed. Also keeps the small running sums that turn metres and idle ticks into units.
pub fn classify(e: &Event, cx: &Ctx, led: &mut Ledger) -> Option<Deed> {
    use EventKind::*;
    // Cheap reject before asking the world who the actor is.
    if matches!(e.kind, BlockChanged { .. } | Exploded { .. } | Born { .. } | Respawned | ConvictionSpread { .. } | BellRung | VillagerMood { .. } | CreationStage { .. } | Omen { .. } | LawBorn { .. } | LawChanged { .. } | DayPhase(_) | WeatherStarted(_) | SeasonStarted(_) | SignalFired { .. }) { return None; }
    let who = if matches!(e.kind, PlayerDied { .. }) { Who::You } else { who_of(cx.w, e.actor)? };
    let (reg, sy) = (cx.w.registry(), cx.sy);
    let tagged = |block: Sym, tags: &[Sym]| reg.block_by_key(block).is_some_and(|d| d.tags.iter().any(|t| tags.contains(t)));
    // The sim names a villager by their own key ("maren"), which is no species.
    let folk = |species: Sym| species == sy.villager || (species.is_some() && !reg.species_ix.contains_key(&species));
    let mut d = Deed { who, verb: Verb::Dig, what: Thing::default(), n: 1, pos: e.pos, extra: 100, other: EntityId::NONE };
    match &e.kind {
        BlockBroken { block } => {
            d.what = Thing::block(*block);
            d.verb = if tagged(*block, &[sy.trunk]) { if led.fell_credit.len() < 16 || led.fell_credit.contains_key(&(who, *block)) { *led.fell_credit.entry((who, *block)).or_insert(0) += 1; } Verb::Fell }
                else if tagged(*block, &[sy.crop]) { if cx.harvested.contains(&e.pos) { return None; } Verb::Harvest }
                else if tagged(*block, &[sy.ore, sy.crystal, sy.plant, sy.flower, sy.fungus, sy.leaf]) { Verb::Harvest }
                else if tagged(*block, &[sy.built, sy.station, sy.light]) { Verb::Break } else { Verb::Dig };
        }
        TreeFelled { tree, logs } => {
            let trunk = reg.tree(*tree).map(|t| t.trunk).unwrap_or(*tree);
            let credit = led.fell_credit.remove(&(who, trunk)).unwrap_or(0);
            let extra = (*logs as u32).saturating_sub(credit);
            if credit > *logs as u32 { led.fell_credit.insert((who, trunk), credit - *logs as u32); }
            if extra == 0 { return None; }
            d.verb = Verb::Fell; d.what = Thing::block(trunk); d.n = extra;
        }
        BlockPlaced { block } => {
            d.what = Thing::block(*block);
            if who == Who::You && reg.block_by_key(*block).is_some_and(|b| b.role == BlockRole::Bed) { led.bed = Some(e.pos); }
            d.verb = if tagged(*block, &[sy.sapling, sy.crop, sy.seed]) { if cx.planted.contains(&e.pos) { return None; } Verb::Plant } else { Verb::Place };
        }
        Ignited { block } => { d.verb = Verb::Burn; d.what = Thing::block(*block); }
        Hurt { who: victim, species, .. } => {
            if *victim == EntityId::PLAYER || !(folk(*species) || cx.w.entity(*victim).is_some_and(|i| i.kind == Kinds::VILLAGER)) { return None; }
            d.verb = Verb::Hurt; d.what = Thing::creature(sy.villager); d.other = *victim;
        }
        Killed { who: victim, species } => {
            if *victim == EntityId::PLAYER { return None; }
            d.other = *victim;
            if folk(*species) || cx.w.entity(*victim).is_some_and(|i| i.kind == Kinds::VILLAGER) { d.verb = Verb::Hurt; d.what = Thing::creature(sy.villager); d.n = 10; } else { d.verb = Verb::Kill; d.what = Thing::creature(*species); }
        }
        Tamed { who: pet, species } => { d.verb = Verb::Tame; d.what = Thing::creature(*species); d.other = *pet; }
        Fed { who: pet, species, .. } => { d.verb = Verb::Feed; d.what = Thing::creature(*species); d.other = *pet; }
        PlayerDied { .. } => d.verb = Verb::Die,
        Slept => { d.verb = Verb::Sleep; if who == Who::You && led.bed.is_none() { led.bed = Some(e.pos); } }
        Ate { item } => { d.verb = Verb::Eat; d.what = Thing::item(*item); }
        Crafted { thing, count } => { d.verb = Verb::Craft; d.what = *thing; d.n = (*count).max(1) as u32; }
        Harvested { crop } => { d.verb = Verb::Harvest; d.what = Thing::block(*crop); }
        Planted { crop } => { d.verb = Verb::Plant; d.what = Thing::block(*crop); }
        Moved { meters } => {
            if who != Who::You { return None; }
            led.walked = led.walked.saturating_add(*meters as u32);
            d.n = led.walked / 64; led.walked %= 64;
            if d.n == 0 { return None; }
            d.verb = Verb::Walk;
        }
        IdleFor { ticks } => {
            if who != Who::You { return None; }
            // A shorter streak than last time means you moved in between: count from zero again.
            if *ticks <= led.idle_ticks { led.idle_seen = 0; }
            led.idle_ticks = *ticks;
            let units = ticks / 600;
            if units <= led.idle_seen { return None; }
            d.n = units - led.idle_seen; led.idle_seen = units; d.verb = Verb::Idle;
        }
        Landmark { key } | BiomeEntered { biome: key } => {
            d.verb = Verb::Discover; d.what = Thing { kind: ThingKind::Building, key: *key };
            if led.cell(who, Verb::Discover, d.what).total > 0 { return None; }
        }
        Said { to, .. } => { d.verb = Verb::Talk; d.other = *to; }
        ClaimMade { topic, believed, .. } => { let t = split_topic(*topic); d.verb = said_as(t.pred); if d.verb == Verb::Talk { return None; } d.what = thing_of(reg, split_topic(*topic).subject); if *believed >= 50 { d.extra = 150; } }
        Gave { to, thing, .. } => { d.verb = Verb::Give; d.what = *thing; d.other = *to; }
        Traded { with, thing } => { d.verb = Verb::Trade; d.what = *thing; d.other = *with; }
        Stole { from, thing } => { d.verb = Verb::Steal; d.what = *thing; d.other = *from; }
        Created { thing, how, .. } => { d.verb = if *how == Verb::Describe { Verb::Describe } else { Verb::Fuse }; d.what = *thing; }
        Cast { spell, .. } => { d.verb = Verb::Cast; d.what = Thing::spell(*spell); }
        Miscast { spell, .. } => { d.verb = Verb::Miscast; d.what = Thing::spell(*spell); }
        BaseFound { .. } => d.verb = Verb::Build,
        // Deeds the sim reports by name: eight metres swum, a light set down, a night spent awake under the sky.
        Recorded { kind } => {
            if who != Who::You { return None; }
            d.verb = match kind.as_str() { "swim" => Verb::Swim, "light" => Verb::Light, "fish_caught" => { d.what = Thing::creature(Sym::new("driftfish")); Verb::Kill } "night_awake" => { d.what = Thing { kind: ThingKind::Building, key: *kind }; d.n = 12; Verb::Light } _ => return None };
        }
        _ => return None,
    }
    Some(d)
}
