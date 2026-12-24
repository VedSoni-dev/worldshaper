//! Words -> promises: checkable statements about a thing ("glows", "flies", "explodes when touched", "is made of ice").
//! Pure. The Proving Ground (ws-sim `proving.rs`) measures each one in a pocket world; `repair.rs` mends what fails.
//! How it fits together: docs/build/proving.md.
use crate::{acts::{Act, When}, color, describe::{self, AdjUse, ClauseP, Np, Parsed}, hear, lexicon::{lexicon, Class, Lex, Lexicon, Mat, PartKind}, make};
use ws_types::*;
use Prop as P;

/// Who is on the receiving end of a deed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Whom { Any, You, Folk, Beasts, Blocks, Itself }
/// Something it does. `alt` are the readings the describer may have settled on instead ("follows" on a hat pulls).
#[derive(Clone, PartialEq, Debug)] pub struct Deed { pub act: Act, pub alt: Vec<Act>, pub whens: Vec<When>, pub whom: Whom, /** "never melts" */ pub not: bool }
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Want { AtLeast(u8), AtMost(u8), About(u8) }
/// What any thing of its kind must manage, said or not.
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Facet { Lives, Moves, Fights, Hits, Digs, Feeds, Shields, Casts, Places, Stands, Floor, Door, Lit, Headroom, Roof }
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Risk { Budget, FoodWeb, Houses, Stops, Fair }
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Fault { Silhouette, Grass, Snow, Night, Twin, Words, Size }
#[derive(Clone, PartialEq, Debug)]
pub enum Check { Prop(Prop, Want), Colour(u32), Part(PartKind, /** wanted */ bool, /** how many, 0 = any */ u8), /** "made of ice": what the stuff is like */ Stuff { props: Vec<(Prop, u8)>, colour: u32, key: Sym }, Deed(Deed), Works(Facet), Safe(Risk), Look(Fault) }
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Src { /** the player's words */ Words, /** read off a draft that came without words */ Draft, Implied, Safety, Look }
#[derive(Clone, PartialEq, Debug)] pub struct Promise { pub text: String, pub check: Check, pub src: Src }
impl Promise {
    fn new(text: impl Into<String>, check: Check, src: Src) -> Promise { Promise { text: text.into(), check, src } }
    /// Counts toward "promises kept": something that was asked for and understood.
    pub fn asked(&self) -> bool { matches!(self.src, Src::Words | Src::Draft) }
}
/// How a promise came out.
#[derive(Clone, PartialEq, Debug)] pub enum Verdict { Kept, /** plain words: what happened instead */ Broken(String), /** could not be put to the test here */ Untested }
impl Verdict { pub fn kept(&self) -> bool { matches!(self, Verdict::Kept) } pub fn broken(&self) -> bool { matches!(self, Verdict::Broken(_)) } }

#[derive(Clone, Default, Debug)]
pub struct Reading { pub promises: Vec<Promise>, /** words nobody understood */ pub unknown: Vec<String>, /** the colours named for the whole thing */ pub colours: Vec<u32> }

/// What a property a block or item cannot hold is carried over to (the table in `make::finish`).
pub fn carried(kind: ThingKind, p: Prop) -> Option<Prop> {
    Some(match (kind, p) {
        (ThingKind::Creature, P::Fluid) => P::Swimming, (ThingKind::Creature, P::Slick) => P::Speed, (ThingKind::Creature, P::Climbable) => P::Jump, (ThingKind::Creature, P::Spread) => P::Breeds, (ThingKind::Creature, P::Hard) => P::Armor,
        (ThingKind::Block | ThingKind::Item, P::Flying) => P::Levity, (ThingKind::Block | ThingKind::Item, P::Size) => P::Mass, (ThingKind::Block | ThingKind::Item, P::Jump) => P::Bouncy, (ThingKind::Block | ThingKind::Item, P::Swimming) => P::Buoyant,
        (ThingKind::Block, P::Aggressive) => P::Sharp, (ThingKind::Block, P::Social) => P::Charm, (ThingKind::Item, P::Slick) => P::Sharp, _ => return None })
}
/// The readings a deed may legitimately come out as.
pub fn kin(act: Act) -> &'static [Act] {
    use Act::*;
    match act {
        Follow => &[Pull, Befriend], Flee => &[Scare], Worship => &[Awe, Halo], Guard => &[Mod(P::Armor, 45), Hunt, Harm], Launch => &[Push, Thump, Hop], Push => &[Launch, Thump], Thump => &[Launch, Push, Hop], Hop => &[Thump, Launch],
        Sing => &[Chime, Howl, Squeak], Howl => &[Sing, Squeak], Squeak => &[Sing, Chime], Chime => &[Sing, Squeak], Drop => &[Spawn, Trail], Spawn => &[Drop, Split], Split => &[Spawn], Trail => &[Ooze, Drop, Transform], Ooze => &[Trail, Soak],
        Hunt => &[Harm, Eat], Eat => &[Break, Hunt, Absorb], Break => &[Corrode, Eat, Explode], Corrode => &[Break], Fertilize => &[Bloom, Drop, Spread], Bloom => &[Fertilize, Spread], Spread => &[Bloom], Scare => &[Haunt, Flee], Haunt => &[Scare],
        Awe => &[Halo, Worship], Halo => &[Awe], Harm => &[Thorn, Hunt], Thorn => &[Harm], Douse => &[Soak, Absorb], Soak => &[Douse, Ooze], Absorb => &[Douse], Ignite => &[Melt, Smoke], Melt => &[Ignite], Smoke => &[Ignite, Steam], Steam => &[Smoke],
        Vanish => &[Teleport, Die], Steal => &[Heal, Harm], Transform => &[Spawn], Heal => &[Fertilize], Teleport => &[Vanish], Befriend => &[Follow, Cheer], Cheer => &[Befriend, Sing], Sleep => &[Mod(P::Speed, -40)], Pull => &[Follow], Die => &[Vanish], Sparkle => &[Mod(P::Glow, 40)], _ => &[],
    }
}

fn word(e: &Lex) -> &str { e.word() }
fn joined(parts: &[&str]) -> String { parts.iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" ") }
/// The strongest thing a describing word asks for.
fn main_ask(e: &Lex, kind: ThingKind) -> Option<(Prop, Want)> {
    let legal = |p: Prop| make::legal(kind, p) || carried(kind, p).is_some() || kind == ThingKind::Building;
    if let Some((p, v)) = e.set.iter().copied().find(|x| legal(x.0)) { return Some((p, if v == 0 { Want::AtMost(10) } else { Want::About(v) })); }
    let (p, v) = e.d.iter().copied().filter(|x| legal(x.0)).max_by_key(|x| (x.1.abs(), std::cmp::Reverse(x.0 as u8)))?;
    Some((p, if v > 0 { Want::AtLeast((v / 2).clamp(8, 30) as u8) } else { Want::AtMost(25) }))
}
fn flip(w: Want) -> Want { match w { Want::AtLeast(_) => Want::AtMost(12), Want::About(v) if v >= 50 => Want::AtMost(30), Want::About(_) => Want::AtLeast(40), Want::AtMost(_) => Want::AtLeast(20) } }

fn adj_promise(u: &AdjUse, kind: ThingKind, lead: &str, out: &mut Vec<Promise>) {
    let Some((p, want)) = main_ask(u.e, kind) else { return };
    let want = if u.neg { flip(want) } else { want };
    let w = word(u.e);
    out.push(Promise::new(if u.neg { format!("{lead} not {w}") } else { format!("{lead} {w}") }, Check::Prop(p, want), Src::Words));
}

fn whom_of(np: &Np, lx: &Lexicon, reg: &Registry) -> Whom {
    let Some(t) = describe::target_of(np, lx, reg) else { return Whom::Any };
    if t.who == Some(Who::Owner) || t.sel.kinds == Kinds::PLAYER { return Whom::You; }
    if t.who == Some(Who::Me) { return Whom::Itself; }
    if t.block { return Whom::Blocks; }
    if t.sel.kinds == Kinds::VILLAGER { return Whom::Folk; }
    if t.sel.kinds == Kinds::CREATURE || t.sel.kinds == Kinds(6) { return Whom::Beasts; }
    if t.sel.kinds == Kinds::ITEM { return Whom::Blocks; }
    Whom::Any
}
/// A noun that is an element to throw rather than a thing to hand over ("sneezes sparks", "throws fire").
fn element(n: &Lex, lx: &Lexicon, reg: &Registry) -> Option<Act> {
    if lx.kind_of(n) != ThingKind::Block { return None; }
    if !matches!(lx.root(n).m.or(n.m), Some(Mat::Fire | Mat::Gas | Mat::Liquid | Mat::Ice)) { return None; }
    make::payload(&make::props(&make::archetype(n, lx, reg)), make::Via::Spell).first().map(|x| x.0)
}
fn weather_act(n: &Lex) -> Option<Act> { match n.word() { "snow" => Some(Act::Snow), "cloud" => Some(Act::Fog), "storm" => Some(Act::Storm), "sun" => Some(Act::Clear), "the rain" => Some(Act::Rain), _ => None } }
fn when_text(whens: &[(When, Np)], kind: ThingKind) -> String { whens.iter().filter(|w| w.0 != When::Always).map(|(w, np)| w.label(&np.label(), kind)).collect::<Vec<_>>().join(" ") }

fn clause_promises(c: &ClauseP, kind: ThingKind, lx: &Lexicon, reg: &Registry, out: &mut Vec<Promise>) {
    let whens: Vec<When> = c.whens.iter().map(|w| w.0).filter(|w| *w != When::Always).collect();
    let wt = when_text(&c.whens, kind);
    // "is fast at night", "is not hot"
    for u in &c.adjs {
        let timed = !whens.is_empty() && c.verb.is_none() && !c.causative && matches!(kind, ThingKind::Creature | ThingKind::Item) && !u.neg;
        if timed && kind == ThingKind::Creature && u.e.d.iter().any(|x| x.0 == P::Jump && x.1 > 0) { out.push(Promise::new(joined(&["jumps", &wt]), Check::Deed(Deed { act: Act::Hop, alt: kin(Act::Hop).to_vec(), whens: whens.clone(), whom: Whom::Itself, not: false }), Src::Words)); continue; }
        if timed && let Some((p, dv)) = u.e.d.iter().copied().max_by_key(|x| x.1.abs()) {
            out.push(Promise::new(joined(&["is", word(u.e), &wt]), Check::Deed(Deed { act: Act::Mod(p, dv.clamp(-100, 100) as i8), alt: vec![], whens: whens.clone(), whom: Whom::Itself, not: false }), Src::Words));
        } else { adj_promise(u, kind, "is", out); }
    }
    let target = c.target.label();
    if c.causative {
        let (act, said): (Option<Act>, String) = if let Some(u) = &c.result { (describe::cause_act(u), word(u.e).to_string()) }
            else if let Some(v) = c.verb { (v.act.or_else(|| v.d.iter().copied().max_by_key(|x| x.1.abs()).map(|(k, dv)| Act::Mod(k, dv.clamp(-100, 100) as i8))), if c.said.is_empty() { word(v).to_string() } else { c.said.clone() }) }
            else if let Some(n) = c.result_noun { (weather_act(n), word(n).to_string()) }
            else { (c.target.nouns.last().and_then(|n| weather_act(n).or_else(|| element(n, lx, reg))), String::new()) };
        let Some(act) = act else { return }; let act = if c.target.is_empty() { act } else { crate::acts::caused(act) };
        let mut whom = whom_of(&c.target, lx, reg);
        if whom == Whom::Any && kind == ThingKind::Item && !matches!(act, Act::Rain | Act::Storm | Act::Snow | Act::Fog | Act::Clear) { whom = Whom::You; }
        let text = if said.is_empty() { joined(&["makes", &target, &wt]) } else { joined(&["makes", if target.is_empty() { "it" } else { &target }, &said, &wt]) };
        // with nobody to act on, the thing itself changes ("makes light")
        if let (Act::Mod(p, dv), true, true) = (act, c.target.is_empty(), kind != ThingKind::Item && kind != ThingKind::Spell) { out.push(Promise::new(text, Check::Prop(p, if dv > 0 { Want::AtLeast(15) } else { Want::AtMost(25) }), Src::Words)); return; }
        out.push(Promise::new(text, Check::Deed(Deed { act, alt: kin(act).to_vec(), whens, whom, not: c.neg }), Src::Words));
        return;
    }
    let Some(v) = c.verb else { return };
    let said = if c.said.is_empty() { word(v).to_string() } else { c.said.clone() };
    let said_is = if said.ends_with("ing") { format!("is {said}") } else { said.clone() };
    let into = c.into.label();
    let text = if c.neg { joined(&["never", &said, &target, &wt]) } else if into.is_empty() { joined(&[&said_is, &target, &wt]) } else { joined(&[&said_is, &target, "into", &into, &wt]) };
    let Some(mut act) = v.act else {
        // "jumps when hit" is something it does, not how springy it is
        if kind == ThingKind::Creature && !whens.is_empty() && !c.neg && v.d.iter().any(|x| x.0 == P::Jump && x.1 > 0) { out.push(Promise::new(text, Check::Deed(Deed { act: Act::Hop, alt: kin(Act::Hop).to_vec(), whens, whom: Whom::Itself, not: false }), Src::Words)); return; }
        // a doing word that is really a property ("floats", "glows")
        if let Some((p, dv)) = v.d.iter().copied().filter(|x| make::legal(kind, x.0) || carried(kind, x.0).is_some()).max_by_key(|x| x.1.abs()) {
            let want = if (dv > 0) != c.neg { Want::AtLeast((dv.abs() / 2).clamp(8, 30) as u8) } else { Want::AtMost(12) };
            if whens.is_empty() || !matches!(kind, ThingKind::Creature | ThingKind::Item) { out.push(Promise::new(text, Check::Prop(p, want), Src::Words)); }
            else { out.push(Promise::new(text, Check::Deed(Deed { act: Act::Mod(p, dv.clamp(-100, 100) as i8), alt: vec![], whens, whom: Whom::Itself, not: c.neg }), Src::Words)); }
        }
        return;
    };
    let mut whom = whom_of(&c.target, lx, reg); let mut whens = whens; let mut alt: Vec<Act> = Vec::new();
    if kind == ThingKind::Item && act == Act::Steal { whom = Whom::Any; }
    let tnoun = c.target.nouns.last().copied();
    if act == Act::Transform && tnoun.is_some_and(|n| n.when.is_some()) { act = Act::Clear; whom = Whom::Any; }
    // "fears the dark", "howls at the moon": the noun is an hour or a weather
    if (matches!(act.style(), crate::acts::Style::Seeker) || matches!(act, Act::Sing | Act::Howl)) && let Some(w) = tnoun.and_then(|n| n.when) { whens.push(w); whom = Whom::Any; }
    if kind != ThingKind::Creature { let was = act; act = match act { Act::Flee => Act::Scare, Act::Follow => Act::Pull, Act::Worship => Act::Awe, Act::Guard => Act::Mod(P::Armor, 45), a => a }; if act != was { alt.push(was); } }
    if let Some(n) = tnoun && let Some(e) = element(n, lx, reg) && matches!(act, Act::Launch | Act::Squeak | Act::Drop | Act::Soak | Act::Howl | Act::Spawn | Act::Trail) { alt.push(act); act = e; whom = Whom::Any; }
    if let Some(n) = tnoun && let Some(wa) = weather_act(n) && matches!(act, Act::Rain | Act::Drop | Act::Spawn | Act::Storm) { alt.push(wa); }
    // acting on blocks happens around it; a property change with nobody to act on changes the thing itself
    if let Act::Mod(p, dv) = act && (whom == Whom::Blocks || (c.target.is_empty() && kind != ThingKind::Item && kind != ThingKind::Spell)) {
        out.push(Promise::new(text, Check::Prop(p, if (dv > 0) != c.neg { Want::AtLeast(15) } else { Want::AtMost(25) }), Src::Words)); return;
    }
    if matches!(act, Act::Mod(..)) && whom == Whom::Any && kind == ThingKind::Item { whom = Whom::You; }
    if act == Act::Storm && whens.contains(&When::Storm) { alt.push(act); act = Act::Shock; }
    for a in kin(act) { if !alt.contains(a) { alt.push(*a); } }
    out.push(Promise::new(text, Check::Deed(Deed { act, alt, whens, whom, not: c.neg }), Src::Words));
}

/// What a material is like, for "made of ice" and "lava wolf".
fn stuff(n: &'static Lex, lx: &Lexicon, reg: &Registry) -> Check {
    let a = make::archetype(n, lx, reg); let p = make::props(&a);
    const TELL: &[Prop] = &[P::Cold, P::Heat, P::Glow, P::Fluid, P::Brittle, P::Slick, P::Flammable, P::Value, P::Charged, P::Toxic, P::Edible, P::Magic, P::Wet, P::Levity, P::Explosive, P::Conductive, P::Bouncy, P::Sticky, P::Hard, P::Sharp, P::Dread, P::Sacred, P::Healing, P::Stealth, P::Flying, P::Swimming, P::Aggressive];
    let mut top: Vec<(Prop, u8)> = TELL.iter().map(|k| (*k, p.get(*k))).filter(|x| x.1 >= 35).collect();
    top.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0))); top.truncate(3);
    Check::Stuff { props: top, colour: make::look(&a).base, key: a.thing().key }
}

/// Read a sentence into promises about the thing it made. `kind` is the kind of the creation the words became.
pub fn read(words: &str, kind: ThingKind, reg: &Registry) -> Reading {
    let lx = lexicon();
    let h = hear::hear(words, &|| 0);
    let mut r = Reading::default();
    if h.blank { return r; }
    let p: Parsed = describe::parse(&h.words, lx);
    r.unknown = p.toks.iter().filter(|t| !t.used && !t.comma && t.num.is_none()).map(|t| t.text.clone()).collect();
    let out = &mut r.promises;
    for u in p.head.adjs.iter().chain(&p.of_adjs) {
        // "boots of speed", "healing pie": for things you wear, eat or cast the word is what it does to you
        let gives = matches!(kind, ThingKind::Item | ThingKind::Spell) && !u.neg && (u.e.act.is_some() || (!u.e.d.is_empty() && u.e.d.iter().all(|x| !make::legal(ThingKind::Item, x.0) && make::legal(ThingKind::Creature, x.0))));
        if gives && let Some(act) = describe::cause_act(u) {
            let whom = if kind == ThingKind::Spell || act.style() != crate::acts::Style::Directed { Whom::Any } else { Whom::You };
            // either it does it, or it simply is it ("a healing pie" heals, "a cursed sword" is dreadful)
            let mut alt = kin(act).to_vec(); if let Some((pp, _)) = main_ask(u.e, kind) { alt.push(Act::Mod(pp, 1)); }
            out.push(Promise::new(format!("is {}", word(u.e)), Check::Deed(Deed { act, alt, whens: vec![], whom, not: false }), Src::Words));
        } else { adj_promise(u, kind, "is", out); }
    }
    for c in &p.head.colours { r.colours.push(*c); let name = p.toks.iter().find(|t| t.lex.is_some_and(|e| e.c == Class::Colour && e.col == *c)).map(|t| t.text.clone()).unwrap_or_else(|| "that colour".into()); out.push(Promise::new(format!("is {name}"), Check::Colour(*c), Src::Words)); }
    // earlier nouns and "made of" materials
    let n_head = p.head.nouns.len();
    for (i, n) in p.head.nouns.iter().enumerate() { if i + 1 < n_head { out.push(Promise::new(format!("has {} in it", p.head.surf[i]), stuff(n, lx, reg), Src::Words)); } }
    for (i, (n, surf)) in p.materials.iter().enumerate() {
        // with no head noun the first material is the thing itself
        if n_head == 0 && i == 0 { continue; }
        out.push(Promise::new(format!("is made of {surf}"), stuff(n, lx, reg), Src::Words));
    }
    for pu in &p.parts {
        let Some(part) = pu.e.part else { continue };
        let w = word(pu.e);
        let n = pu.num.filter(|n| *n > 0 && *n <= 8).map(|n| n as u8).unwrap_or(0);
        out.push(Promise::new(if pu.neg { format!("has no {w}") } else if n > 1 { format!("has {n} {w}") } else { format!("has {w}") }, Check::Part(part, !pu.neg, n), Src::Words));
    }
    for c in &p.clauses { clause_promises(c, kind, lx, reg, out); }
    // the same promise twice reads as one
    let mut seen: Vec<String> = Vec::new();
    r.promises.retain(|x| if seen.contains(&x.text) { false } else { seen.push(x.text.clone()); true });
    r.promises.truncate(12);
    r
}

fn whom_text(w: Whom) -> &'static str { match w { Whom::Any => "", Whom::You => "you", Whom::Folk => "villagers", Whom::Beasts => "creatures", Whom::Blocks => "what is near", Whom::Itself => "itself" } }
fn when_of(t: &Trigger) -> Option<When> {
    Some(match t {
        Trigger::Touched { .. } => When::Touched, Trigger::Hit { .. } | Trigger::Strikes { .. } => When::Hit, Trigger::Used => When::Used, Trigger::Eaten => When::Eaten, Trigger::Died { .. } | Trigger::Broken { .. } => When::Dies, Trigger::Hurt => When::Hurt,
        Trigger::Born | Trigger::Placed => When::Made, Trigger::Killed { .. } => When::Kills, Trigger::Sees { .. } => When::Sees, Trigger::Hears { .. } => When::Hears,
        Trigger::DayPhase(p) => match p { Phase::Dawn => When::Dawn, Phase::Day => When::Day, Phase::Dusk => When::Dusk, Phase::Night => When::Night, Phase::Noon => When::Noon, Phase::Midnight => When::Midnight, Phase::Moonrise => When::Moonrise },
        Trigger::Weather(k) => match k { WeatherKind::Rain => When::Rain, WeatherKind::Storm => When::Storm, WeatherKind::Snow => When::Snow, WeatherKind::Fog => When::Fog, WeatherKind::Clear => When::Clear, _ => return None },
        Trigger::FlagSet(Flag::Wet) => When::Wet, Trigger::FlagSet(Flag::Burning) => When::Burning, Trigger::FlagSet(Flag::Charged) => When::Charged, _ => return None })
}
fn when_of_cond(c: &Condition) -> Option<When> {
    if c.not { return None; }
    Some(match &c.c {
        Cond::Phase(p) => match p { Phase::Night => When::Night, Phase::Day => When::Day, Phase::Dawn => When::Dawn, Phase::Dusk => When::Dusk, Phase::Noon => When::Noon, Phase::Midnight => When::Midnight, Phase::Moonrise => When::Moonrise },
        Cond::Weather(k) => match k { WeatherKind::Rain => When::Rain, WeatherKind::Storm => When::Storm, WeatherKind::Snow => When::Snow, WeatherKind::Fog => When::Fog, WeatherKind::Clear => When::Clear, _ => return None },
        Cond::Flag { who: Who::Me, flag } => match flag { Flag::Wet => When::Wet, Flag::Burning => When::Burning, Flag::Charged => When::Charged, Flag::Hexed => return None },
        Cond::Light { cmp: Cmp::Le | Cmp::Lt, .. } => When::Dark, Cond::Light { .. } => When::Lit, Cond::Height { cmp: Cmp::Lt | Cmp::Le, .. } => When::Deep, Cond::Height { .. } => When::High,
        Cond::Health { who: Who::Me, cmp: Cmp::Le | Cmp::Lt, .. } => When::Weak, Cond::Near { cmp: Cmp::Le | Cmp::Lt | Cmp::Eq, .. } => When::Alone, Cond::Near { .. } => When::Near, _ => return None })
}
/// The deed a rule amounts to, read off its first telling effect.
pub fn deed_of(r: &Rule) -> Option<Deed> {
    let who_whom = |w: Who| match w { Who::Me => Whom::Itself, Who::Owner => Whom::You, _ => Whom::Any };
    let mut found: Option<(Act, Whom)> = None;
    for e in &r.effects {
        let d: Option<(Act, Whom)> = match e {
            Effect::Explode { .. } => Some((Act::Explode, Whom::Any)),
            Effect::SetFlag { flag: Flag::Burning, on: true, .. } => Some((Act::Ignite, Whom::Any)), Effect::SetFlag { flag: Flag::Burning, on: false, .. } => Some((Act::Douse, Whom::Any)),
            Effect::SetFlag { flag: Flag::Wet, on: true, .. } => Some((Act::Soak, Whom::Any)), Effect::SetFlag { flag: Flag::Charged, on: true, .. } => Some((Act::Shock, Whom::Any)),
            Effect::Damage { who, kind, .. } => Some((match kind { DamageKind::Fire => Act::Ignite, DamageKind::Cold => Act::Freeze, DamageKind::Shock => Act::Shock, DamageKind::Poison => Act::Poison, _ => Act::Harm }, who_whom(*who))),
            Effect::Heal { who, .. } => Some((Act::Heal, who_whom(*who))),
            Effect::Push { who: Who::Me, dir, .. } if *dir != PushDir::Up => None, // a lunge is how it moves, not what it does
            Effect::Push { who, dir, .. } => Some((match dir { PushDir::Up => if *who == Who::Me { Act::Hop } else { Act::Launch }, PushDir::Toward => Act::Pull, _ => Act::Push }, who_whom(*who))),
            Effect::Teleport { who, .. } => Some((Act::Teleport, who_whom(*who))), Effect::Spawn { what: SpawnRef::Same, .. } => Some((Act::Split, Whom::Any)), Effect::Spawn { .. } => Some((Act::Spawn, Whom::Any)), Effect::Drop { .. } => Some((Act::Drop, Whom::Any)),
            Effect::Spread { .. } => Some((Act::Spread, Whom::Blocks)), Effect::Transform { who, .. } => Some((Act::Transform, who_whom(*who))), Effect::Consume => Some((Act::Vanish, Whom::Itself)),
            Effect::Weather { kind, .. } => Some((match kind { WeatherKind::Rain => Act::Rain, WeatherKind::Storm => Act::Storm, WeatherKind::Snow => Act::Snow, WeatherKind::Fog => Act::Fog, _ => Act::Clear }, Whom::Any)),
            Effect::ModProp { who, prop, op, v, .. } => Some((Act::Mod(*prop, if matches!(op, Math::Sub | Math::Min) { -((*v).min(100) as i8) } else { (*v).min(100) as i8 }), who_whom(*who))),
            Effect::Goal { who: Who::Me, goal, .. } => match goal { GoalKind::Follow => Some((Act::Follow, Whom::Any)), GoalKind::Flee => Some((Act::Flee, Whom::Any)), GoalKind::Attack => Some((Act::Hunt, Whom::Any)), GoalKind::Guard => Some((Act::Guard, Whom::Any)), GoalKind::Worship => Some((Act::Worship, Whom::Any)), GoalKind::Take => Some((Act::Steal, Whom::Any)), _ => None },
            Effect::Goal { goal, .. } => match goal { GoalKind::Sleep => Some((Act::Sleep, Whom::Any)), GoalKind::Follow => Some((Act::Befriend, Whom::Any)), GoalKind::Flee => Some((Act::Scare, Whom::Any)), _ => None },
            Effect::Feel { mood, .. } => Some((match mood { Mood::Joy => Act::Cheer, Mood::Fear => Act::Scare, Mood::Anger => Act::Anger, Mood::Sorrow => Act::Sadden, Mood::Awe => Act::Awe, _ => Act::Cheer }, Whom::Any)),
            Effect::Break { at: Where::Here, .. } => Some((Act::Vanish, Whom::Itself)), Effect::Break { .. } => Some((Act::Break, Whom::Blocks)),
            Effect::SetBlock { to: BlockRef::Form(f), .. } => Some((match f { Form::Frozen => Act::Freeze, Form::Melted => Act::Melt, Form::Withered | Form::Rotted => Act::Wither, Form::Burnt => Act::Ignite, Form::Soaked => Act::Soak, _ => Act::Transform }, Whom::Blocks)),
            Effect::SetBlock { to: BlockRef::Air, .. } => Some((Act::Absorb, Whom::Blocks)), Effect::SetBlock { .. } => Some((Act::Transform, Whom::Blocks)), Effect::SetLevel { .. } => Some((Act::Fertilize, Whom::Blocks)),
            Effect::Emit { .. } if matches!(r.on, Trigger::Hurt | Trigger::Sees { .. } | Trigger::Died { .. }) => Some((Act::Pack, Whom::Any)), _ => None,
        };
        if d.is_some() { found = d; break; }
    }
    // nothing but a show
    let (act, whom) = found.or_else(|| r.effects.iter().find_map(|e| if let Effect::Fx { fx, sound } = e { Some((if sound.is_some() { Act::Sing } else if fx.as_str() == "smoke" { Act::Smoke } else if fx.as_str() == "steam" { Act::Steam } else { Act::Sparkle }, Whom::Any)) } else { None }))?;
    let mut whens: Vec<When> = when_of(&r.on).into_iter().collect();
    for c in &r.conds { if let Some(w) = when_of_cond(c) && !whens.contains(&w) && w != When::Near { whens.push(w); } }
    Some(Deed { act, alt: kin(act).to_vec(), whens, whom, not: false })
}
fn deed_text(d: &Deed, kind: ThingKind) -> String {
    let whens: Vec<String> = d.whens.iter().map(|w| w.label("", kind)).collect();
    joined(&[d.act.verb(), if matches!(d.act, Act::Explode | Act::Sing | Act::Howl | Act::Hop | Act::Sparkle | Act::Vanish | Act::Split | Act::Smoke | Act::Steam | Act::Rain | Act::Storm | Act::Snow | Act::Fog | Act::Clear | Act::Pack | Act::Spread | Act::Drop | Act::Spawn) { "" } else { whom_text(d.whom) }, &whens.join(" ")])
}

/// Can a visitor with ordinary things bring about the moment this rule waits for?
fn stageable(r: &Rule) -> bool {
    let plain = |s: &Sel| s.id.is_none() && s.tag.is_none() && s.need.is_empty();
    (match &r.on { Trigger::Touched { by: s } | Trigger::Hit { by: s } | Trigger::Broken { by: s } | Trigger::Died { by: s } => plain(s), Trigger::Strikes { .. } | Trigger::Sees { .. } | Trigger::Ate { .. } => true, Trigger::Counter { .. } | Trigger::Signal(_) | Trigger::Spoken { .. } | Trigger::NeighborChanged { .. } => false, _ => true })
        && r.conds.iter().all(|c| when_of_cond(c).is_some() && !matches!(&c.c, Cond::Near { what, .. } if !plain(what)))
}
/// Promises of a draft that came without words (a fusion, an AI draft, a Director species, an import): what its
/// rules do and what it most strongly is.
pub fn of_creation(c: &Creation, base: Option<&Props>) -> Vec<Promise> {
    let kind = c.thing().kind; let mut out: Vec<Promise> = Vec::new();
    for r in make::rules(c) {
        // a weakness is no promise, and a moment nobody can stage ("near a flock", "after the third time") is not one to test
        if r.effects.iter().any(|e| matches!(e, Effect::Damage { who: Who::Me, .. } | Effect::ModProp { who: Who::Me, op: Math::Sub | Math::Min, .. })) || !stageable(r) { continue; }
        let Some(d) = deed_of(r) else { continue };
        let text = deed_text(&d, kind);
        if !out.iter().any(|p| p.text == text) { out.push(Promise::new(text, Check::Deed(d), Src::Draft)); }
    }
    const TELL: &[Prop] = &[P::Glow, P::Heat, P::Cold, P::Explosive, P::Toxic, P::Levity, P::Flying, P::Bouncy, P::Sticky, P::Slick, P::Healing, P::Charged, P::Swimming, P::Aggressive, P::Fearful, P::Stealth, P::Spread, P::Edible];
    let p = make::props(c);
    let mut top: Vec<(Prop, u8)> = TELL.iter().map(|k| (*k, p.get(*k))).filter(|x| x.1 >= 40 && make::legal(kind, x.0) && base.is_none_or(|b| x.1 >= b.get(x.0).saturating_add(15))).collect();
    top.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    for (k, v) in top.into_iter().take(3) { out.push(Promise::new(make::prop_gloss(k), Check::Prop(k, Want::AtLeast((v / 2).clamp(15, 35))), Src::Draft)); }
    out.truncate(10);
    out
}

/// What a thing of this kind has to manage whether anyone said so or not.
pub fn implied(c: &Creation) -> Vec<Promise> {
    let f = |t: &str, f: Facet| Promise::new(t, Check::Works(f), Src::Implied);
    match c {
        Creation::Species(d) => { let mut v = vec![f("lives", Facet::Lives)]; if d.props.get(P::Speed) > 0 || d.props.get(P::Flying) > 0 || d.props.get(P::Swimming) > 0 { v.push(f("gets about", Facet::Moves)); } v.push(f("can be fought", Facet::Fights)); v }
        Creation::Item(d) => match d.role { ItemRole::Weapon | ItemRole::Ammo | ItemRole::Bow => vec![f("hits what you strike", Facet::Hits)], ItemRole::Tool => vec![f("digs", Facet::Digs)], ItemRole::Food => vec![f("can be eaten", Facet::Feeds)], ItemRole::Armor | ItemRole::Shield => vec![f("guards you when worn", Facet::Shields)], _ => vec![] },
        Creation::Block(_) => vec![f("can be placed", Facet::Places)],
        Creation::Spell(_) => vec![f("does something you can see", Facet::Casts)],
        Creation::Building(d) if d.tags.iter().any(|t| t.as_str() == crate::building::OPEN_AIR) => vec![f("stands on the ground", Facet::Stands)],
        Creation::Building(_) => vec![f("stands on the ground", Facet::Stands), f("has a floor", Facet::Floor), f("has a door you can walk through", Facet::Door), f("has light inside", Facet::Lit), f("has headroom", Facet::Headroom), f("has a roof", Facet::Roof)],
    }
}
pub fn safety(c: &Creation) -> Vec<Promise> {
    let s = |t: &str, r: Risk| Promise::new(t, Check::Safe(r), Src::Safety);
    let rules = make::rules(c); let p = make::props(c);
    let grows = p.get(P::Spread) > 0 || p.get(P::Breeds) > 0 || rules.iter().any(|r| r.effects.iter().any(|e| matches!(e, Effect::Spread { .. } | Effect::Spawn { .. })));
    let mut v = Vec::new();
    if matches!(c, Creation::Building(_)) { return v; }
    v.push(s("stays in budget", Risk::Budget));
    if grows { v.push(s("stops spreading", Risk::Stops)); }
    if matches!(c, Creation::Species(_) | Creation::Block(_)) { v.push(s("leaves the food web standing", Risk::FoodWeb)); }
    v.push(s("spares houses", Risk::Houses));
    if matches!(c, Creation::Item(_) | Creation::Spell(_)) { v.push(s("does not make survival trivial", Risk::Fair)); }
    v
}
pub fn looks(c: &Creation, r: &Reading) -> Vec<Promise> {
    let l = |t: &str, f: Fault| Promise::new(t, Check::Look(f), Src::Look);
    if matches!(c, Creation::Building(_)) { return vec![l("is the right size", Fault::Size)]; }
    let mut v = vec![l("has a readable shape", Fault::Silhouette), l("stands out on grass", Fault::Grass), l("stands out on snow", Fault::Snow), l("can be seen at night", Fault::Night), l("looks like nothing else here", Fault::Twin), l("is the right size", Fault::Size)];
    if !r.colours.is_empty() { v.push(l("has the colours you named", Fault::Words)); }
    if matches!(c, Creation::Spell(_)) { v.retain(|p| matches!(p.check, Check::Look(Fault::Night | Fault::Words | Fault::Twin))); }
    v
}

/// Promises that can be judged without a world: properties, colours, parts, stuff. None = needs the pocket world.
pub fn holds(check: &Check, c: &Creation, reg: &Registry) -> Option<Verdict> {
    let kind = c.thing().kind; let p = make::props(c);
    let val = |k: Prop| p.get(k).max(carried(kind, k).map(|x| p.get(x)).unwrap_or(0));
    Some(match check {
        Check::Prop(k, want) => {
            if let Creation::Building(_) = c { return Some(Verdict::Untested); }
            // what a creature is like shows in its body too
            let v = if *k == P::Size && kind != ThingKind::Creature { p.get(P::Mass) } else { val(*k) };
            let lo = p.get(*k).min(carried(kind, *k).map(|x| p.get(x)).unwrap_or(100));
            match want {
                Want::AtLeast(n) => if v >= *n { Verdict::Kept } else if !make::legal(kind, *k) && carried(kind, *k).is_none() { Verdict::Broken(format!("{} cannot be {}", crate::acts::article(&kind.label().to_lowercase()), make::prop_gloss(*k))) } else { Verdict::Broken(format!("it came out barely {} ({v})", make::prop_gloss(*k))) },
                Want::AtMost(n) => if lo <= *n { Verdict::Kept } else { Verdict::Broken(format!("it is still {} ({lo})", make::prop_gloss(*k))) },
                Want::About(n) => if v.abs_diff(*n) <= 22 || (*n >= 65 && v >= 60) || (*n <= 30 && v <= 30) { Verdict::Kept } else { Verdict::Broken(format!("it came out at {v}, not {n}")) },
            }
        }
        Check::Colour(col) => { let l = make::look(c); if let Creation::Building(d) = c { return Some(if used(d).iter().any(|k| reg.block_by_key(*k).is_some_and(|b| color::dist(b.look.base, *col) < 0.24)) { Verdict::Kept } else { Verdict::Broken("no block of that colour went into it".into()) }); }
            let d = color::dist(l.base, *col).min(color::dist(l.accent, *col) + 0.04).min(if l.top != 0 { color::dist(l.top, *col) + 0.04 } else { 9.0 });
            if d < 0.2 || hue_near(l.base, *col) { Verdict::Kept } else { Verdict::Broken("the colour drifted".into()) } }
        Check::Part(part, wanted, n) => match c {
            Creation::Species(d) => { let b = &d.body; let has = match part { PartKind::Wings => Some(b.wings), PartKind::Horns => Some(b.horns > 0), PartKind::Spikes => Some(b.spikes), PartKind::Mane | PartKind::Fur => Some(b.mane), PartKind::Shell => Some(b.shell), PartKind::Tail => Some(b.tail_pct >= 100), PartKind::Legs => Some(b.leg_pct > 20 && !matches!(b.plan, BodyPlan::Fish | BodyPlan::Serpent | BodyPlan::Blob | BodyPlan::Wisp)), PartKind::Eyes => Some(b.eyes > 0), PartKind::Ears => Some(b.ears > 0), PartKind::Neck => Some(b.neck_pct >= 100), PartKind::Head => Some(b.head_pct > 0), _ => None };
                let count_ok = *n == 0 || match part { PartKind::Eyes => b.eyes == *n, PartKind::Horns => b.horns == (*n).min(4), _ => true };
                match has { Some(h) if h == *wanted && (count_ok || !*wanted) => Verdict::Kept, Some(true) if *wanted => Verdict::Broken(format!("it has them, but not {n}")), Some(_) => Verdict::Broken(if *wanted { "it never grew".into() } else { "it is still there".into() }), None => Verdict::Untested } }
            Creation::Building(d) => building_part(d, *part, *wanted, reg),
            _ => Verdict::Untested,
        },
        Check::Stuff { props, colour, key } => {
            if let Creation::Building(d) = c { return Some(if used(d).iter().any(|k| *k == *key || reg.block_by_key(*k).is_some_and(|b| color::dist(b.look.base, *colour) < 0.16)) { Verdict::Kept } else { Verdict::Broken("it was built of something else".into()) }); }
            let hits = props.iter().filter(|(k, v)| val(*k) as u32 * 100 >= *v as u32 * 40).count();
            let l = make::look(c); let near = color::dist(l.base, *colour).min(color::dist(l.accent, *colour)) < 0.16;
            if (props.is_empty() && near) || (!props.is_empty() && hits * 2 >= props.len()) || (near && hits > 0) || (props.is_empty() && color::dist(l.base, *colour) < 0.3) { Verdict::Kept } else { Verdict::Broken("little of it shows".into()) }
        }
        // a property change on the thing itself with no condition is just a property
        // a thing that always gives light gives light at night
        Check::Deed(Deed { act: Act::Mod(P::Glow, 1..), whens, not: false, .. }) if !whens.is_empty() && whens.iter().all(|w| matches!(w, When::Night | When::Dark | When::Dusk | When::Midnight | When::Moonrise)) && p.get(P::Glow) >= 20 => Verdict::Kept,
        Check::Deed(d) if d.whens.is_empty() && d.whom == Whom::Itself && !d.not => if let Act::Mod(k, dv) = d.act { if (dv > 0 && val(k) >= 15) || (dv < 0 && p.get(k) <= 30) { Verdict::Kept } else { return None } } else { return None },
        _ => return None,
    })
}
fn hue_near(a: u32, b: u32) -> bool {
    let (x, y) = (color::to_lab(a), color::to_lab(b));
    let (cx, cy) = ((x.a * x.a + x.b * x.b).sqrt(), (y.a * y.a + y.b * y.b).sqrt());
    if cy < 0.04 { return cx < 0.05 && (x.l - y.l).abs() < 0.22; }
    if cx < 0.035 { return false; }
    let cos = (x.a * y.a + x.b * y.b) / (cx * cy);
    cos > 0.86 && (x.l - y.l).abs() < 0.4
}
/// Blocks a plan really uses (a palette may list more).
fn used(d: &StructureDef) -> Vec<Sym> { let mut n = [false; 64]; for b in d.layers.iter().flat_map(|l| l.iter()).flat_map(|r| r.bytes()) { if let Some(i) = validate::palette_index(b) { n[i & 63] = true; } } d.palette.iter().enumerate().skip(1).filter(|(i, _)| n[i & 63]).map(|x| *x.1).collect() }
fn building_part(d: &StructureDef, part: PartKind, wanted: bool, reg: &Registry) -> Verdict {
    if let Some(h) = crate::repair::build::has_part(d, part, reg) { return if h == wanted { Verdict::Kept } else if wanted { Verdict::Broken("it was left out".into()) } else { Verdict::Broken("it is still there".into()) }; }
    let blocks: Vec<&BlockDef> = used(d).iter().filter_map(|k| reg.block_by_key(*k)).collect();
    let any = |f: &dyn Fn(&BlockDef) -> bool| blocks.iter().any(|b| f(b));
    let tag = |b: &BlockDef, t: &str| b.tags.iter().any(|x| x.as_str() == t);
    let has = match part {
        PartKind::Door => any(&|b| b.role == BlockRole::Door || b.shape == Shape::Door), PartKind::Window => any(&|b| tag(b, "glass") || b.shape == Shape::Pane || b.props.get(P::Opaque) < 40 && b.props.get(P::Solid) >= 50 && b.shape == Shape::Cube),
        PartKind::Light => any(&|b| b.props.get(P::Glow) >= 30), PartKind::Bell => any(&|b| b.role == BlockRole::Bell), PartKind::Bed => any(&|b| b.role == BlockRole::Bed), PartKind::Fence => any(&|b| b.shape == Shape::Fence),
        PartKind::Hearth => any(&|b| b.station == StationKind::Hearth || b.props.get(P::Heat) >= 40), PartKind::Crate => any(&|b| b.role == BlockRole::Crate), PartKind::Garden => any(&|b| tag(b, "plant") || tag(b, "flower") || tag(b, "crop")),
        PartKind::Moat => any(&|b| b.props.get(P::Fluid) > 0), PartKind::Flag => any(&|b| tag(b, "cloth") && b.role == BlockRole::None),
        PartKind::Chimney | PartKind::Turret => { let foot = d.size.0 as usize * d.size.2 as usize; d.layers.last().is_some_and(|l| { let n: usize = l.iter().map(|r| r.bytes().filter(|b| *b != b'.').count()).sum(); n > 0 && n * 3 <= foot }) }
        _ => return Verdict::Untested,
    };
    if has == wanted { Verdict::Kept } else if wanted { Verdict::Broken("it was left out".into()) } else { Verdict::Broken("it is still there".into()) }
}

/// Split a long ask into the things and laws it names: "a train made of whales that carries me between two bells,
/// and a law that bells ring at dawn". The first piece is the main thing; pieces that read as laws start with `law:`.
pub fn pieces(words: &str) -> Vec<String> {
    let clean = text::clean(words, limits::DESCRIBE_LEN);
    let lower = clean.to_lowercase();
    let mut cuts: Vec<(usize, usize, bool)> = Vec::new(); // (at, skip, law)
    const LAW: &[&str] = &[" and a law that ", ", a law that ", ". a law that ", "; a law that ", " with a law that ", " and the law that ", " under a law that "];
    // the article stays with the piece it starts
    const MORE: &[(&str, usize)] = &[("; ", 2), (". ", 2), (" plus a ", 6), (" plus an ", 6), (", and a ", 6), (", and an ", 6), (" and also a ", 10), (" and also an ", 10), (" along with a ", 12), (" along with an ", 12), (" together with a ", 15), (" together with an ", 15)];
    for (pat, skip, law) in LAW.iter().map(|p| (*p, p.len(), true)).chain(MORE.iter().map(|(p, n)| (*p, *n, false))) {
        let mut from = 0;
        while let Some(i) = lower[from..].find(pat) { let at = from + i; cuts.push((at, skip, law)); from = at + pat.len(); }
    }
    cuts.sort_by(|a, b| a.0.cmp(&b.0).then(b.2.cmp(&a.2)));
    // where two cuts overlap the law wins (", and a law that")
    cuts.dedup_by(|b, a| if b.0 < a.0 + a.1 { if b.2 && !a.2 { *a = *b; } true } else { false });
    let mut out: Vec<String> = Vec::new(); let mut start = 0; let mut law = false;
    for (at, skip, is_law) in cuts {
        if !clean.is_char_boundary(at) || !clean.is_char_boundary(at + skip) { continue; }
        let s = clean[start..at].trim().trim_end_matches([',', '.', ';']).trim();
        if !s.is_empty() { out.push(if law { format!("law:{s}") } else { s.to_string() }); }
        start = at + skip; law = is_law;
    }
    let s = clean[start..].trim().trim_end_matches([',', '.', ';']).trim();
    if !s.is_empty() { out.push(if law { format!("law:{s}") } else { s.to_string() }); }
    if out.first().is_some_and(|f| f.starts_with("law:")) && let Some(i) = out.iter().position(|s| !s.starts_with("law:")) { out.swap(0, i); }
    out.truncate(6);
    out
}
