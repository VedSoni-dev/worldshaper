//! Every sentence the player reads from this crate. Plain words, the real numbers, and not too solemn.
use crate::inst::{a, cap_first, plural, pretty};
use crate::state::{Contrib, Names, Who, NEGLECT, NEGLECT_GRACE, SUB_BELIEF, SUB_CHAIN, SUB_NONE};
use ws_types::*;

pub fn count(n: u32, one: &str, many: &str) -> String { if n == 1 { format!("1 {one}") } else { format!("{n} {many}") } }
fn times(n: u32) -> String { match n { 1 => "once".into(), 2 => "twice".into(), _ => format!("{n} times") } }
fn minutes(ticks: u32) -> String { let m = (ticks / 1200).max(1); count(m, "minute", "minutes") }

/// "felled 78 paleleaf logs". `n` names the thing when `named`, otherwise the verb's own noun is used.
pub fn phrase(c: &Contrib, n: &Names, named: bool, quote: &str, of: (u8, u8), parent: &str) -> String {
    use Verb::*;
    // Neglect is counted from when it began to matter; the sentence says how long it really was.
    let k = if c.sub < 8 && c.sub != 4 { c.count.saturating_add(NEGLECT_GRACE[c.sub as usize] as u32 * 1200) } else { c.count };
    match c.sub {
        SUB_BELIEF => { let what = if quote.is_empty() { format!("that about {}", if named { n.ss.as_str() } else { "it" }) } else { format!("\"{quote}\"") }; return format!("{} of {} villagers believe {what}", c.count, of.1.max(of.0).max(1)); }
        SUB_CHAIN => return format!("lived with {parent} for {}", minutes(k)),
        0 => return format!("left the villagers alone for {}", minutes(k)),
        1 => return format!("left your crops alone for {}", minutes(k)),
        2 => return format!("ignored your animals for {}", minutes(k)),
        3 => return format!("stayed away from home for {}", minutes(k)),
        4 => return format!("stayed indoors for {}", count(k.max(1), "whole night", "whole nights")),
        5 => return format!("stayed in one place for {}", minutes(k)),
        6 => return format!("left {} to its own devices for {}", if named { format!("the {}", n.s) } else { "your creation".into() }, minutes(k)),
        7 => return format!("left the {} in peace for {}", if named { n.ss.as_str() } else { "wildlife" }, minutes(k)),
        _ => {}
    }
    if !named {
        return match c.verb {
            Dig => format!("dug {}", count(k, "block", "blocks")), Place => format!("placed {}", count(k, "block", "blocks")), Fell => format!("felled {}", count(k, "log", "logs")),
            Kill => format!("killed {}", count(k, "creature", "creatures")), Hurt => format!("hit villagers {}", times(k)), Plant => format!("planted {}", count(k, "thing", "things")),
            Harvest => format!("harvested {}", times(k)), Craft => format!("made {}", count(k, "thing", "things")), Fuse => format!("fused {}", count(k, "new thing", "new things")),
            Describe => format!("imagined {}", count(k, "new thing", "new things")), Cast => format!("cast {}", count(k, "spell", "spells")), Miscast => format!("botched {}", count(k, "spell", "spells")),
            Talk => format!("talked to villagers {}", times(k)), Claim => format!("made {}", count(k, "claim", "claims")), Give => format!("gave {}", count(k, "gift", "gifts")),
            Steal => format!("stole {}", times(k)), Trade => format!("made {}", count(k, "trade", "trades")), Feed => format!("fed animals {}", times(k)), Tame => format!("tamed {}", count(k, "animal", "animals")),
            Burn => format!("set fire to {}", count(k, "block", "blocks")), Light => format!("set out {}", count(k, "light", "lights")), Eat => format!("ate {}", count(k, "meal", "meals")), Sleep => format!("slept through {}", count(k, "night", "nights")),
            Walk => format!("walked {} metres", k.saturating_mul(64)), Swim => format!("swam {} metres", k.saturating_mul(8)), Discover => format!("found {}", count(k, "new place", "new places")), Die => format!("died {}", times(k)),
            Idle => format!("stood still for {}", minutes(k.saturating_mul(600))), Build => format!("built {}", count(k, "base", "bases")), Worship => format!("preached {}", times(k)),
            Break => format!("broke {}", count(k, "built block", "built blocks")), Neglect => format!("looked away for {}", minutes(k)),
        };
    }
    let (u, uu) = (n.u.as_str(), n.uu.as_str());
    match c.verb {
        Dig => format!("dug {} of {u}", count(k, "block", "blocks")), Place => format!("placed {} of {u}", count(k, "block", "blocks")), Fell => format!("felled {}", count(k, u, uu)),
        Kill => format!("killed {}", count(k, u, uu)), Hurt => format!("hit {uu} {}", times(k)), Plant => format!("planted {}", count(k, u, uu)), Harvest => format!("harvested {u} {}", times(k)),
        Craft => format!("made {}", count(k, u, uu)), Fuse => format!("fused the {u} into being"), Describe => format!("imagined the {u}"), Cast => format!("cast {u} {}", times(k)), Miscast => format!("botched {u} {}", times(k)),
        Talk => format!("talked about {uu} {}", times(k)), Claim => if quote.is_empty() { format!("made claims about {} {}", n.ss, times(k)) } else { format!("said so {}", times(k)) }, Give => format!("gave {u} as a gift {}", times(k)), Steal => format!("stole {u} {}", times(k)),
        Trade => format!("traded {u} {}", times(k)), Feed => format!("fed {uu} {}", times(k)), Tame => format!("tamed {}", count(k, u, uu)), Burn => format!("set fire to {} of {u}", count(k, "block", "blocks")), Light => if c.what.key.as_str() == "night_awake" { format!("stayed up under the open sky for {}", count(k, "night", "nights")) } else { format!("set out {}", count(k, "light", "lights")) },
        Eat => format!("ate {u} {}", times(k)), Sleep => format!("slept through {}", count(k, "night", "nights")), Walk => format!("walked {} metres", k.saturating_mul(64)), Swim => format!("swam {} metres", k.saturating_mul(8)), Discover => format!("found {u}"),
        Die => format!("died {}", times(k)), Idle => format!("stood still for {}", minutes(k.saturating_mul(600))), Build => format!("built {}", count(k, "base", "bases")), Worship => format!("preached {u} {}", times(k)),
        Break => format!("broke {} of {u}", count(k, "block", "blocks")), Neglect => format!("looked away from {uu} for {}", minutes(k)),
    }
}

/// ("paleleaf logs felled", 78): the counted thing, for the book's cause table.
pub fn count_label(c: &Contrib, n: &Names, named: bool) -> (String, u32) {
    let label = match c.sub {
        SUB_BELIEF => "villagers who believe it".to_string(), SUB_CHAIN => "minutes under the earlier law".into(),
        4 => "nights spent indoors".into(), 0..=7 => format!("minutes of neglect ({})", NEGLECT[c.sub as usize]),
        _ => match c.verb {
            Verb::Walk => "metres walked".into(), Verb::Swim => "metres swum".into(), Verb::Idle => "minutes stood still".into(), Verb::Sleep => "nights slept".into(), Verb::Die => "deaths".into(),
            Verb::Hurt => "blows landed on villagers".into(), Verb::Talk => "things said to villagers".into(), Verb::Worship => "sermons given".into(),
            v if named => format!("{} {}", n.uu, v.label()), v => format!("{} {}", match v { Verb::Kill | Verb::Tame | Verb::Feed => "animals", Verb::Dig | Verb::Place | Verb::Burn | Verb::Break | Verb::Light => "blocks", Verb::Fell => "logs", Verb::Cast | Verb::Miscast => "spells", Verb::Claim => "claims", Verb::Give => "gifts", _ => "things" }, v.label()),
        },
    };
    let n = match (c.sub, c.verb) { (4, _) | (SUB_BELIEF, _) => c.count, (0..=7, _) => c.count / 1200 + NEGLECT_GRACE[c.sub as usize] as u32, (SUB_CHAIN, _) => (c.count / 1200).max(1), (_, Verb::Walk) => c.count.saturating_mul(64), (_, Verb::Swim) => c.count.saturating_mul(8), (_, Verb::Idle) => (c.count / 2).max(1), _ => c.count };
    (text::clean(&label, limits::NAME_LEN), n)
}

/// Words for the thing a contribution is about. The bound thing has its proper names; a deed on some other named thing
/// (a feed that asks for scarecrows, say) is named from its key.
pub fn names_for(c: &Contrib, bind: Thing) -> (Option<Names>, bool) {
    if c.sub != SUB_NONE { return (None, bind.key.is_some()); }
    if c.what.key.is_none() { return (None, false); }
    if c.what == bind { return (None, true); }
    let u = pretty(c.what.key); let uu = plural(&u);
    (Some(Names { s: u.clone(), ss: uu.clone(), u, uu, q: String::new() }), true)
}

pub fn cause_kind(c: &Contrib) -> CauseKind {
    match (c.sub, c.verb) {
        (SUB_BELIEF, _) => CauseKind::Belief, (0..=7, _) | (_, Verb::Neglect | Verb::Idle) => CauseKind::Neglect, (_, Verb::Talk | Verb::Claim) => CauseKind::Words,
        (_, Verb::Fuse | Verb::Describe) => CauseKind::Creation, (_, Verb::Cast | Verb::Miscast) => CauseKind::Magic, _ => CauseKind::Deed,
    }
}

/// Percentages that add up to exactly 100 (largest remainder).
pub fn shares(contrib: &[Contrib]) -> ArrayVec<u8, 4> {
    let mut out = ArrayVec::new();
    let total: u64 = contrib.iter().take(4).map(|c| c.pts.max(1) as u64).sum();
    if total == 0 { return out; }
    let mut rest: ArrayVec<(u64, usize), 4> = ArrayVec::new();
    let mut sum = 0u32;
    for (i, c) in contrib.iter().take(4).enumerate() { let x = c.pts.max(1) as u64 * 100; out.push((x / total) as u8); sum += (x / total) as u32; rest.push((x % total, i)); }
    rest.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for &(_, i) in rest.iter().cycle().take(100u32.saturating_sub(sum) as usize) { out[i] += 1; }
    out
}

pub struct CauseIn<'a> { pub contrib: &'a [Contrib], pub names: &'a Names, pub bind: Thing, pub at: BlockPos, pub quote: &'a str, pub of: (u8, u8), pub parent: &'a str, pub parent_kind: Option<CauseKind>, pub from: Vec<EntryId>, pub witnessed: bool }

/// Build the shared `Cause` from contributions: at most four deeds, each with its real count and its share.
pub fn cause(i: CauseIn) -> (Cause, ArrayVec<u8, 4>) {
    let sh = shares(i.contrib);
    let mut parts: Vec<(String, u8)> = Vec::new(); let mut counts = Vec::new();
    let mut last_who = None;
    for (c, pct) in i.contrib.iter().zip(&sh) {
        let (own, named) = names_for(c, i.bind);
        let names = own.as_ref().unwrap_or(i.names);
        let mut p = phrase(c, names, named, i.quote, i.of, i.parent);
        if c.sub != SUB_BELIEF && last_who != Some(c.who) { p = format!("{} {p}", if c.who == Who::You { "you" } else { "the villagers" }); }
        last_who = if c.sub == SUB_BELIEF { None } else { Some(c.who) };
        counts.push(count_label(c, names, named));
        // A deed that weighed under one percent stays in the table but out of the sentence.
        if *pct == 0 && !parts.is_empty() { last_who = None; continue; }
        parts.push((p, *pct));
    }
    // Shares are only worth printing when there is more than one thing to share between.
    let several = parts.len() > 1;
    let mut parts: Vec<String> = parts.into_iter().map(|(p, pct)| if several { format!("{p} ({pct} %)") } else { p }).collect();
    let joined = match parts.len() { 0 => "nobody is quite sure".to_string(), 1 => parts.remove(0), n => { let tail = parts.remove(n - 1); format!("{} and {tail}", parts.join(", ")) } };
    let mut line = cap_first(&joined); line.push('.');
    if i.witnessed { line.push_str(" A villager saw."); }
    let top = i.contrib.first();
    let kind = match top { Some(c) if c.sub == SUB_CHAIN => i.parent_kind.unwrap_or(CauseKind::Deed), Some(c) => cause_kind(c), None => CauseKind::Deed };
    let who = top.map(|c| c.who).unwrap_or(Who::You);
    let cause = Cause { kind, actor: if who == Who::You { "you".into() } else { "the villagers".into() }, actor_id: if who == Who::You { EntityId::PLAYER } else { EntityId::NONE },
        line: text::clean(&line, limits::LORE_LEN), at: i.at, from: i.from, counts, thing: i.bind.key.is_some().then_some(i.bind) };
    (cause, sh)
}

/// What the villagers wrongly think caused it. Picked by hash, so the same law always gets the same excuse.
pub fn folk_theory(seed: u64) -> String {
    const WHO: [&str; 6] = ["The miller", "Half of Wrenfold", "The oldest villager", "Somebody's aunt", "The bell-ringer", "A child with strong opinions"];
    const WHY: [&str; 8] = ["blames the weather", "says it was always like this", "blames a bad batch of bread", "thinks the moon did it", "says it started when the well went quiet", "blames the last traveller before you", "is certain it is a phase", "says the bell was rung wrong once"];
    let mut r = Rng::from_seed(seed);
    format!("{} {}.", WHO[r.below(WHO.len() as u32) as usize], WHY[r.below(WHY.len() as u32) as usize])
}

pub fn day_of(tick: u64, day_ticks: u64) -> u64 { tick / day_ticks.max(1) + 1 }

// ---------- what a law does, one sentence per rule ----------
fn prop_word(p: Prop) -> &'static str {
    use Prop::*;
    match p {
        Solid => "solid", Hard => "hard", Mass => "heavy", Fluid => "runny", Loose => "crumbly", Opaque => "opaque", Glow => "bright", Slick => "slippery", Bouncy => "bouncy", Sticky => "sticky", Climbable => "climbable", Brittle => "brittle", Buoyant => "floaty", Porous => "porous",
        Heat => "hot", Cold => "cold", Flammable => "flammable", Fuel => "good as fuel", Meltable => "easy to melt", Freezable => "easy to freeze", Wet => "wet", Conductive => "conductive", Charged => "charged", Explosive => "explosive", Corrosive => "corrosive", Toxic => "poisonous",
        Alive => "alive", Growth => "fast-growing", Spread => "quick to spread", Fertile => "fertile", Edible => "edible", Healing => "healing", Hunger => "hungry", Sunfed => "fed by the sun", Thirsty => "thirsty", Decay => "quick to rot", Breeds => "quick to breed", Aging => "quick to age",
        Speed => "fast", Jump => "springy", Flying => "able to fly", Swimming => "good at swimming", Burrow => "good at burrowing", Strength => "strong", Armor => "armoured", Sharp => "sharp", Size => "big", Aggressive => "aggressive", Fearful => "skittish", Social => "sociable", Curious => "curious",
        Tameable => "tameable", Smart => "clever", Senses => "sharp-eyed", Nocturnal => "nocturnal", Stealth => "sneaky", Magic => "magical", Sacred => "sacred", Dread => "dreaded", Value => "valuable", Charm => "charming", Loud => "loud", Levity => "weightless",
    }
}
fn kinds_word(k: Kinds) -> &'static str {
    match k.0 { 0 => "everything", 1 => "blocks", 2 => "creatures", 4 => "villagers", 8 => "you", 16 => "items", 32 => "spells", 6 => "creatures and villagers", 12 => "villagers and you", 14 => "every living thing", 10 => "creatures and you", _ => "many things" }
}
fn key_name(k: Sym, reg: &Registry, many: bool) -> String {
    let t = crate::deeds::thing_of(reg, k);
    let n = crate::inst::names(reg, t);
    if n.u.is_empty() { pretty(k) } else if many { n.uu } else { n.u }
}
/// "wolves", "all predators", "anything nocturnal", "villagers".
fn sel_words(s: &Sel, reg: &Registry) -> String {
    if s.id.is_some() { return key_name(s.id, reg, true); }
    let mut out = if s.tag.is_some() { format!("all {}", plural(&pretty(s.tag))) } else { kinds_word(s.kinds).to_string() };
    for (i, &(p, cmp, v)) in s.need.iter().enumerate() {
        let w = match cmp { Cmp::Ge | Cmp::Gt if v >= 60 => format!("very {}", prop_word(p)), Cmp::Ge | Cmp::Gt => prop_word(p).to_string(), Cmp::Le | Cmp::Lt => format!("not very {}", prop_word(p)), Cmp::Eq => format!("exactly {v} {}", prop_word(p)) };
        out.push_str(if i == 0 { " that are " } else { " and " }); out.push_str(&w);
    }
    out
}
fn who_word(w: Who2) -> &'static str { match w { Who2::Me => "it", Who2::Other => "the other", Who2::Owner => "its owner", Who2::Target => "the target" } }
type Who2 = ws_types::Who;
fn phase_word(p: Phase) -> &'static str { match p { Phase::Dawn => "at dawn", Phase::Day => "by day", Phase::Dusk => "at dusk", Phase::Night => "at night", Phase::Noon => "at noon", Phase::Midnight => "at midnight", Phase::Moonrise => "at moonrise" } }
fn weather_word(k: WeatherKind) -> &'static str { match k { WeatherKind::Clear => "clear skies", WeatherKind::Cloudy => "cloud", WeatherKind::Rain => "rain", WeatherKind::Storm => "a storm", WeatherKind::Snow => "snow", WeatherKind::Fog => "fog", WeatherKind::Ash => "falling ash" } }
fn flag_word(f: Flag) -> &'static str { match f { Flag::Burning => "burning", Flag::Wet => "wet", Flag::Charged => "charged", Flag::Hexed => "hexed" } }
fn block_word(b: &BlockRef, reg: &Registry) -> String { match b { BlockRef::Id(k) => key_name(*k, reg, false), BlockRef::Me => "itself".into(), BlockRef::Air => "nothing".into(), BlockRef::Form(f) => format!("its {} form", format!("{f:?}").to_lowercase()) } }
fn where_word(w: &Where) -> &'static str { match w { Where::Here => "the spot", Where::Above => "the block above", Where::Below => "the block below", Where::Other => "the other thing", Where::Target => "the target", Where::Offset(..) => "a block nearby", Where::RandomNear { .. } => "something nearby", Where::Ring { .. } => "things around it" } }

fn trigger_words(t: &Trigger, reg: &Registry) -> String {
    use Trigger::*;
    match t {
        RandomTick => "now and then".into(), Every { ticks } => format!("every {}", if *ticks >= 1200 { count(*ticks as u32 / 1200, "minute", "minutes") } else { count((*ticks as u32 / 20).max(1), "second", "seconds") }),
        Placed => "when placed".into(), Broken { by } => format!("when broken by {}", sel_words(by, reg)), NeighborChanged => "when something next to them changes".into(), Touched { by } => format!("when touched by {}", sel_words(by, reg)),
        Hit { by } => format!("when hit by {}", sel_words(by, reg)), Strikes { what } => format!("on striking {}", sel_words(what, reg)), Used => "when used".into(), Eaten => "when eaten".into(), Ate { what } => format!("after eating {}", sel_words(what, reg)),
        FlagSet(f) => format!("on becoming {}", flag_word(*f)), FlagCleared(f) => format!("once no longer {}", flag_word(*f)), LevelMax => "when fully grown".into(), Born => "when born".into(), Hurt => "when hurt".into(),
        Died { by } => format!("when killed by {}", sel_words(by, reg)), Killed { what } => format!("after killing {}", sel_words(what, reg)), Sees { what } => format!("on seeing {}", sel_words(what, reg)), Hears { .. } => "on hearing a noise".into(),
        DayPhase(p) => phase_word(*p).into(), Weather(k) => format!("when {} sets in", weather_word(*k)), Counter { .. } => "once a count is reached".into(), Spoken { topic } => format!("when someone mentions {}", pretty(*topic)), Signal(s) => format!("at the signal \"{}\"", pretty(*s)),
    }
}
fn cond_words(c: &Condition, reg: &Registry) -> String {
    let not = if c.not { "not " } else { "" };
    match &c.c {
        Cond::Prop { who, prop, cmp, v } => format!("{not}if {} is {} {} ({v})", who_word(*who), if matches!(cmp, Cmp::Ge | Cmp::Gt) { "at least this" } else { "no more than this" }, prop_word(*prop)),
        Cond::Flag { who, flag } => format!("if {} is {not}{}", who_word(*who), flag_word(*flag)), Cond::Level { .. } => format!("{not}at a certain size"),
        Cond::Is { who, sel } => format!("if {} is {not}one of {}", who_word(*who), sel_words(sel, reg)),
        Cond::Near { what, r, cmp, n } => if matches!(cmp, Cmp::Ge | Cmp::Gt) != c.not { format!("with {} or more of {} within {r} m", (*n).max(1), sel_words(what, reg)) } else { format!("with fewer than {} of {} within {r} m", (*n).max(1), sel_words(what, reg)) },
        Cond::Adjacent { what, .. } => format!("{not}next to {}", sel_words(what, reg)),
        Cond::Light { cmp, .. } => (if matches!(cmp, Cmp::Le | Cmp::Lt) != c.not { "in the dark" } else { "in the light" }).into(),
        Cond::Phase(p) => format!("{not}{}", phase_word(*p)), Cond::Weather(k) => format!("{not}in {}", weather_word(*k)), Cond::Biome(b) => format!("{not}in the {}", pretty(*b)),
        Cond::Height { cmp, y } => format!("{} height {y}", if matches!(cmp, Cmp::Le | Cmp::Lt) != c.not { "below" } else { "above" }),
        Cond::Health { who, cmp, pct } => format!("if {} is {} {pct} % health", who_word(*who), if matches!(cmp, Cmp::Le | Cmp::Lt) != c.not { "under" } else { "over" }),
        Cond::Holding { who, what } => format!("if {} is {not}holding {}", who_word(*who), sel_words(what, reg)), Cond::Counter { .. } => format!("{not}once enough has happened"),
    }
}
fn effect_words(e: &Effect, reg: &Registry) -> String {
    use Effect::*;
    match e {
        SetBlock { at, to } => format!("turn {} into {}", where_word(at), block_word(to, reg)), SetFlag { at, flag, on } => format!("{} {} {}", if *on { "make" } else { "stop" }, where_word(at), if *on { flag_word(*flag) } else { match flag { Flag::Burning => "burning", Flag::Wet => "being wet", Flag::Charged => "being charged", Flag::Hexed => "being hexed" } }),
        SetLevel { delta, .. } => (if *delta >= 0 { "grow a little" } else { "shrink a little" }).into(), Spread { to, .. } => format!("spread {} to the blocks beside them", block_word(to, reg)), Break { at, .. } => format!("break {}", where_word(at)),
        Explode { r, .. } => format!("explode ({r} m)"), Spawn { what, count: n, .. } => match what { SpawnRef::Species(k) => format!("bring {} into the world", count(*n as u32, &key_name(*k, reg, false), &key_name(*k, reg, true))), SpawnRef::Same => format!("make {} more of themselves", n) },
        Transform { who, into } => format!("turn {} into {}", who_word(*who), a(&key_name(*into, reg, false))), Damage { who, amount, .. } => format!("hurt {} ({amount})", who_word(*who)), Heal { who, amount } => format!("heal {} ({amount})", who_word(*who)),
        ModProp { who, prop, op, v, dur } => format!("make {} {} {} ({v}){}", who_word(*who), match op { Math::Sub | Math::Min => "less", _ => "more" }, prop_word(*prop), if *dur > 0 { format!(" for {}", count((*dur as u32 / 20).max(1), "second", "seconds")) } else { String::new() }),
        Push { who, dir, .. } => format!("push {} {}", who_word(*who), match dir { PushDir::Away => "away", PushDir::Toward => "closer", PushDir::Up => "up", PushDir::Down => "down", PushDir::Facing => "forward" }), Teleport { who, .. } => format!("blink {} somewhere nearby", who_word(*who)),
        Drop { item, count: n } => format!("drop {}", count(*n as u32, &key_name(*item, reg, false), &key_name(*item, reg, true))), Consume => "vanish".into(),
        Goal { goal, toward, .. } => { let t = who_word(*toward); match goal { GoalKind::Idle => format!("stop and stare at {t}"), GoalKind::Wander => "wander off".into(), GoalKind::Flee => format!("run from {t}"), GoalKind::Attack => format!("attack {t}"), GoalKind::Follow => format!("follow {t}"), GoalKind::Seek => format!("go to {t}"), GoalKind::Take => format!("take {t}"), GoalKind::Guard => format!("guard {t}"), GoalKind::Worship => "stop to pray".into(), GoalKind::Sleep => "go to sleep".into(), GoalKind::Graze => "graze".into(), GoalKind::Return => "go home".into(), GoalKind::Work => "get to work".into(), GoalKind::Talk => format!("talk to {t}"), GoalKind::Gather => "gather round".into() } }
        Feel { mood, delta, .. } => format!("feel {} {}", if *delta >= 0 { "more" } else { "less" }, format!("{mood:?}").to_lowercase()), Remember { .. } => "remember it".into(), Teach { .. } => "teach the habit to others".into(), Count { .. } => "keep count".into(),
        Emit { signal, .. } => format!("call out ({})", pretty(*signal)), Weather { kind, .. } => format!("bring {}", weather_word(*kind)), Fx { .. } => "make a small show of it".into(), Say { .. } => "say something about it".into(), Record { .. } => "get written into the book".into(),
    }
}

/// Up to six plain sentences: what this law changes. Uses the law as authored; numbers in brackets are at its current strength.
pub fn explain(law: &Law, reg: &Registry) -> Vec<String> {
    let mut out = Vec::new();
    for m in law.mods.iter().take(3) {
        let subj = cap_first(&sel_words(&m.sel, reg));
        let adj = prop_word(m.prop);
        out.push(match m.op {
            Math::Add => format!("{subj} are {}more {adj} (+{}).", if m.v >= 50 { "far " } else if m.v >= 25 { "much " } else { "" }, m.v), Math::Sub => format!("{subj} are {}less {adj} (-{}).", if m.v >= 50 { "far " } else if m.v >= 25 { "much " } else { "" }, m.v),
            Math::Set if m.v == 0 => format!("{subj} are no longer {adj}."), Math::Set => format!("{subj} are now {adj} ({}).", m.v), Math::Min => format!("{subj} can be no more than a little {adj} ({}).", m.v), Math::Max => format!("{subj} are at least a little {adj} ({}).", m.v),
        });
    }
    for d in law.dials.iter().take(2) {
        out.push(if crate::sig::is_tint(d.dial) { format!("The {} changes.", d.dial.label()) } else { format!("{}: {} to {} % of normal.", cap_first(d.dial.label()), if d.v >= 100 { "up" } else { "down" }, d.v) });
    }
    for r in &law.rules {
        if out.len() >= 6 { break; }
        let mut s = format!("{}, {}", cap_first(&sel_words(&r.host, reg)), trigger_words(&r.rule.on, reg));
        for c in r.rule.conds.iter().take(2) { s.push(' '); s.push_str(&cond_words(c, reg)); }
        s.push_str(": ");
        s.push_str(&r.rule.effects.iter().map(|e| effect_words(e, reg)).collect::<Vec<_>>().join(", "));
        if r.rule.chance < 10_000 { s.push_str(&format!(" ({} % of the time)", (r.rule.chance as u32 / 100).max(1))); }
        s.push('.');
        out.push(text::clean(&s, limits::LORE_LEN));
    }
    out
}
