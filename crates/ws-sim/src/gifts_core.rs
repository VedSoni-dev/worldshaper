//! Gifts without the World: saved state, facts, counters, Wonder from firsts, paths and grants. Everything here
//! reads only `WorldRead`, events and data (ws-content/content/gifts/*.ron), so it runs headless at any speed.
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, BTreeSet}, sync::OnceLock};
use ws_create::acts::Act;
use ws_types::*;

pub const HOUR: u64 = 3600 * TPS as u64;
pub const MINUTE: u64 = 60 * TPS as u64;
/// How often the surroundings are looked at.
pub const SAMPLE: u64 = 20;
const FIRSTS_CAP: usize = 12_000;

// ---------------------------------------------------------------- data

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum Need { /** a counter has reached n */ Count(Sym, u32), /** another gift at a level */ Has(Gift, u8), /** this many other gifts at a level or more */ Others(u8, u8), /** every gift you hold is at this level, and you hold at least four */ AllHeld(u8), /** hours played */ Hours(u16) }
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum Seen { /** a fact with this key happened */ Fact(Sym), /** something met has this property at least this strong */ Prop(Prop, u8) }
fn r16() -> u16 { 16 }
/// One record of content/gifts/*.ron.
#[derive(Clone, Debug, Deserialize)]
pub enum GiftData {
    /// Counts facts. Several records may feed one key. `distinct`: each subject counts once. `sum`: add the fact's size.
    Counter { key: Sym, fact: Sym, #[serde(default)] subject: Sym, #[serde(default)] tag: Sym, #[serde(default)] distinct: bool, #[serde(default)] sum: bool, #[serde(default)] min: u32,
        /** only within `r` of this found landmark */ #[serde(default)] at: Sym, /** or of any found structure with this tag */ #[serde(default)] at_tag: Sym, #[serde(default = "r16")] r: u16, #[serde(default)] during: Option<WeatherKind> },
    /// Wonder for the first time a fact is true of a subject, in tenths. The best matching record counts.
    Wonder { fact: Sym, #[serde(default)] kind: Option<ThingKind>, #[serde(default)] tag: Sym, tenths: u16 },
    /// One way to a level of a gift. The level below must be held.
    Path { gift: Gift, level: u8, key: Sym, #[serde(default)] style: String, needs: Vec<Need>, hint: String, title: String, text: String, #[serde(default)] says: Vec<String>, #[serde(default)] fx: Sym, #[serde(default)] sound: Sym, #[serde(default)] color: u32, #[serde(default)] wonder: u8 },
    /// A behaviour that must be witnessed before it can be imagined, the word for it, and what it is heard as until then.
    Behaviour { act: Act, word: String, seen: Vec<Seen>, cousins: Vec<String> },
    /// What each level lets you do, and what villagers say for a while after it arrives.
    Gift { gift: Gift, /** one line per level, three of them */ can: Vec<String>, #[serde(default)] gossip: Vec<String> },
    /// No gift before `first` minutes, then at least `gap` minutes between two.
    Pace { first: u16, gap: u16 },
}
#[derive(Clone, Debug)]
pub struct CounterDef { pub key: Sym, pub fact: Sym, pub subject: Sym, pub tag: Sym, pub distinct: bool, pub sum: bool, pub min: u32, pub at: Sym, pub at_tag: Sym, pub r: u16, pub during: Option<WeatherKind> }
#[derive(Clone, Debug)]
pub struct WonderDef { pub fact: Sym, pub kind: Option<ThingKind>, pub tag: Sym, pub tenths: u16 }
#[derive(Clone, Debug)]
pub struct PathDef { pub gift: Gift, pub level: u8, pub key: Sym, pub style: String, pub needs: Vec<Need>, pub hint: String, pub title: String, pub text: String, pub says: Vec<String>, pub fx: Sym, pub sound: Sym, pub color: u32, pub wonder: u8 }
#[derive(Clone, Debug)]
pub struct BehaviourDef { pub act: Act, pub key: Sym, pub word: String, pub seen: Vec<Seen>, pub cousins: Vec<String> }

pub struct Data {
    pub counters: Vec<CounterDef>, pub wonders: Vec<WonderDef>, pub paths: Vec<PathDef>, pub behaviours: Vec<BehaviourDef>,
    pub can: [[String; 3]; 9], pub gossip: [Vec<String>; 9], pub first: u16, pub gap: u16, pub errors: Vec<String>,
    by_fact: FxHashMap<Sym, Vec<u16>>, wonder_by_fact: FxHashMap<Sym, Vec<u16>>,
}
pub fn act_key(a: Act) -> Sym { Sym::slug(&format!("{a:?}")) }
pub fn data() -> &'static Data { static D: OnceLock<Data> = OnceLock::new(); D.get_or_init(|| { let mut e = Vec::new(); let v = ws_content::load_folder::<GiftData>("gifts", &mut e); Data::build(v, e) }) }
impl Data {
    pub fn build(records: Vec<GiftData>, mut errors: Vec<String>) -> Data {
        let mut d = Data { counters: vec![], wonders: vec![], paths: vec![], behaviours: vec![], can: Default::default(), gossip: Default::default(), first: 18, gap: 12, errors: vec![], by_fact: FxHashMap::default(), wonder_by_fact: FxHashMap::default() };
        for r in records {
            match r {
                GiftData::Counter { key, fact, subject, tag, distinct, sum, min, at, at_tag, r, during } => d.counters.push(CounterDef { key, fact, subject, tag, distinct, sum, min, at, at_tag, r, during }),
                GiftData::Wonder { fact, kind, tag, tenths } => d.wonders.push(WonderDef { fact, kind, tag, tenths }),
                GiftData::Path { gift, level, key, style, needs, hint, title, text, says, fx, sound, color, wonder } => d.paths.push(PathDef { gift, level, key, style, needs, hint, title, text, says, fx, sound, color, wonder }),
                GiftData::Behaviour { act, word, seen, cousins } => d.behaviours.push(BehaviourDef { act, key: act_key(act), word, seen, cousins }),
                GiftData::Gift { gift, can, gossip } => { for (i, line) in can.into_iter().take(3).enumerate() { d.can[gift as usize][i] = line; } d.gossip[gift as usize] = gossip; }
                GiftData::Pace { first, gap } => { d.first = first; d.gap = gap; }
            }
        }
        for (i, c) in d.counters.iter().enumerate() { d.by_fact.entry(c.fact).or_default().push(i as u16); if c.key.is_none() || c.fact.is_none() { errors.push("gifts: a counter needs a key and a fact".into()); } }
        for (i, w) in d.wonders.iter().enumerate() { d.wonder_by_fact.entry(w.fact).or_default().push(i as u16); }
        let mut keys = BTreeSet::new();
        for p in &d.paths {
            let w = format!("gifts: path {}", p.key);
            if p.key.is_none() || !keys.insert(p.key) { errors.push(format!("{w}: missing or duplicate key")); }
            if !(1..=3).contains(&p.level) || p.needs.is_empty() || p.hint.is_empty() || p.title.is_empty() || p.text.is_empty() || p.says.is_empty() { errors.push(format!("{w}: needs a level 1-3, needs, a hint, a title, a text and something for villagers to say")); }
            for n in &p.needs { if let Need::Count(c, k) = n && (*k == 0 || !d.counters.iter().any(|x| x.key == *c)) { errors.push(format!("{w}: nothing counts {c}")); } }
        }
        for &g in Gift::ALL {
            for lv in 1..=3u8 { let n = d.paths.iter().filter(|p| p.gift == g && p.level == lv).count(); if n < 2 { errors.push(format!("gifts: {} level {lv} has {n} ways, needs at least two", g.label())); } }
            if d.can[g as usize].iter().any(|s| s.is_empty()) { errors.push(format!("gifts: {} does not say what it gives", g.label())); }
        }
        d.errors = errors; d
    }
    pub fn behaviour(&self, act: Act) -> Option<&BehaviourDef> { self.behaviours.iter().find(|b| b.act == act) }
}

// ---------------------------------------------------------------- state

/// Something that happened, in the shape counters and Wonder understand.
#[derive(Clone, Copy, Debug)]
pub struct Fact { pub key: Sym, pub subject: Sym, pub kind: Option<ThingKind>, pub n: u32, pub pos: BlockPos }
impl Fact {
    pub fn new(key: Sym, pos: BlockPos) -> Fact { Fact { key, subject: Sym::NONE, kind: None, n: 1, pos } }
    pub fn about(mut self, subject: Sym) -> Fact { self.subject = subject; self }
    pub fn thing(mut self, t: Thing) -> Fact { self.subject = t.key; self.kind = Some(t.kind); self }
    pub fn size(mut self, n: u32) -> Fact { self.n = n; self }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Earned { pub gift: Gift, pub level: u8, pub path: Sym, pub tick: u64 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grant { pub gift: Gift, pub level: u8, /** index into `Data::paths` */ pub path: usize }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Mercy { who: EntityId, species: Sym, since: u64, low: bool }

/// Saved with the world; the bytes feed `state_hash`, so only ordered collections.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct GiftState {
    /// Level 0..=3 per `Gift::ALL` index.
    pub levels: [u8; 9],
    pub wonder: u16, tenths: u8,
    /// Tenths of Wonder ever earned, and whole Wonder ever spent.
    pub earned_tenths: u32, pub spent: u32,
    /// Everything met: the words the player may imagine with.
    pub met: BTreeSet<Thing>,
    /// Behaviours witnessed (`act_key`).
    pub acts: BTreeSet<Sym>,
    firsts: BTreeSet<(Sym, u8, Sym)>,
    pub counts: BTreeMap<Sym, u32>,
    /// Landmarks found and where they are.
    pub places: BTreeMap<Sym, BlockPos>,
    pub earned: Vec<Earned>,
    /// Ticks played in this world.
    pub played: u64, last_grant: u64,
    weather: WeatherKind, storm_ticks: u32, storm_out: u32, mercy: Vec<Mercy>, miscast_at: u64, died: Sym,
    /// Topics of claims the player made.
    claims: Vec<Sym>,
    /// (gift, level, talk about it until this tick)
    gossip: Vec<(Gift, u8, u64)>, spoke_at: u64,
    /// Tick a law was last written by word.
    pub law_written: u64,
    /// Levels taken or added by laws in force (refreshed once a second).
    pub law_adj: [i8; 9],
    #[serde(skip)] pub(crate) scratch: Vec<EntityInfo>,
    #[serde(skip)] pub(crate) seen: Vec<(Thing, bool)>,
}

fn kind_ix(k: Option<ThingKind>) -> u8 { k.map_or(0, |k| k as u8 + 1) }
fn wild(t: Thing, reg: &Registry) -> bool {
    let o = match t.kind { ThingKind::Block => reg.block_by_key(t.key).map(|d| &d.origin), ThingKind::Item => reg.item(t.key).map(|d| &d.origin), ThingKind::Creature => reg.species(t.key).map(|d| &d.origin), ThingKind::Spell => reg.spell(t.key).map(|d| &d.origin), ThingKind::Building => reg.structure(t.key).map(|d| &d.origin) };
    !matches!(o, None | Some(Origin::Player { .. } | Origin::Imported))
}
fn phase_name(p: Phase) -> &'static str { match p { Phase::Dawn => "dawn", Phase::Day => "day", Phase::Dusk => "dusk", Phase::Night => "night", Phase::Noon => "noon", Phase::Midnight => "midnight", Phase::Moonrise => "moonrise" } }
fn weather_name(k: WeatherKind) -> &'static str { match k { WeatherKind::Clear => "clear", WeatherKind::Cloudy => "cloudy", WeatherKind::Rain => "rain", WeatherKind::Storm => "storm", WeatherKind::Snow => "snow", WeatherKind::Fog => "fog", WeatherKind::Ash => "ash" } }
fn damage_name(k: DamageKind) -> &'static str { match k { DamageKind::Blunt => "blunt", DamageKind::Pierce => "pierce", DamageKind::Fire => "fire", DamageKind::Cold => "cold", DamageKind::Shock => "shock", DamageKind::Poison => "poison", DamageKind::Fall => "fall", DamageKind::Drown => "drown", DamageKind::Hunger => "hunger", DamageKind::Magic => "magic" } }
fn k(s: &str) -> Sym { Sym::new(s) }

impl GiftState {
    pub fn level(&self, g: Gift) -> u8 { (self.levels[g as usize] as i8 + if self.levels[g as usize] > 0 { self.law_adj[g as usize] } else { 0 }).clamp(0, 3) as u8 }
    pub fn count(&self, key: Sym) -> u32 { self.counts.get(&key).copied().unwrap_or(0) }
    pub fn hours(&self) -> u64 { self.played / HOUR }
    /// Changes when anything the HUD shows may have changed.
    pub fn sig(&self) -> u64 { let mut h = self.wonder as u64 ^ (self.earned.len() as u64) << 20; for (i, l) in self.levels.iter().enumerate() { h ^= ((*l as i8 + self.law_adj[i]) as u64 & 7) << (24 + i * 3); } h ^ self.counts.values().fold(0u64, |a, v| a.wrapping_mul(31).wrapping_add(*v as u64)) << 1 }

    // ------------------------------------------------------------ Wonder
    fn gain(&mut self, tenths: u32) { let t = self.tenths as u32 + tenths; self.earned_tenths = self.earned_tenths.saturating_add(tenths); self.wonder = (self.wonder as u32 + t / 10).min(9999) as u16; self.tenths = (t % 10) as u8; }
    /// Take Wonder. False (and nothing taken) when the jar holds less.
    pub fn spend(&mut self, n: u16) -> bool { if self.wonder < n { return false; } self.wonder -= n; self.spent += n as u32; true }
    /// Give back Wonder that was taken for something that did not happen.
    pub fn refund(&mut self, n: u16) { let n = (n as u32).min(self.spent); self.spent -= n; self.wonder = (self.wonder as u32 + n).min(9999) as u16; }

    // ------------------------------------------------------------ facts
    fn near_place(&self, c: &CounterDef, pos: BlockPos, reg: &Registry) -> bool {
        let r2 = c.r as i64 * c.r as i64;
        if c.at.is_some() { return self.places.get(&c.at).is_some_and(|p| p.dist2(pos) <= r2); }
        self.places.iter().any(|(key, p)| p.dist2(pos) <= r2 && reg.structure(*key).is_some_and(|s| s.tags.contains(&c.at_tag)))
    }
    /// Count a fact and pay Wonder if it is a first. `wonder_pct`: the XpWonder dial, 100 = unchanged.
    pub fn fact(&mut self, f: Fact, reg: &Registry, d: &Data, wonder_pct: u32) {
        let tags = f.kind.map_or(&[][..], |kd| reg.tags(Thing { kind: kd, key: f.subject })); let kx = kind_ix(f.kind);
        if let Some(list) = d.by_fact.get(&f.key) {
            for &i in list {
                let c = &d.counters[i as usize];
                if (c.subject.is_some() && c.subject != f.subject) || (c.tag.is_some() && !tags.contains(&c.tag)) || f.n < c.min || c.during.is_some_and(|w| w != self.weather) { continue; }
                if (c.at.is_some() || c.at_tag.is_some()) && !self.near_place(c, f.pos, reg) { continue; }
                if c.distinct && (self.firsts.len() >= FIRSTS_CAP || !self.firsts.insert((c.key, kx, f.subject))) { continue; }
                let e = self.counts.entry(c.key).or_insert(0); *e = e.saturating_add(if c.sum { f.n.max(1) } else { 1 });
            }
        }
        if let Some(list) = d.wonder_by_fact.get(&f.key) {
            let best = list.iter().map(|i| &d.wonders[*i as usize]).filter(|w| (w.kind.is_none() || w.kind == f.kind) && (w.tag.is_none() || tags.contains(&w.tag))).map(|w| w.tenths).max();
            if let Some(t) = best && self.firsts.len() < FIRSTS_CAP && self.firsts.insert((f.key, kx, f.subject)) { self.gain(t as u32 * wonder_pct.clamp(10, 400) / 100); }
        }
        for b in &d.behaviours { if !self.acts.contains(&b.key) && b.seen.iter().any(|s| matches!(s, Seen::Fact(x) if *x == f.key)) { self.acts.insert(b.key); } }
    }
    /// The player has now seen, touched or carried this.
    pub fn meet(&mut self, t: Thing, pos: BlockPos, reg: &Registry, d: &Data, wonder_pct: u32) -> bool {
        if t.key.is_none() || self.met.len() >= FIRSTS_CAP || !self.met.insert(t) { return false; }
        let p = reg.props(t);
        for b in &d.behaviours { if !self.acts.contains(&b.key) && b.seen.iter().any(|s| matches!(s, Seen::Prop(q, min) if p.get(*q) >= *min)) { self.acts.insert(b.key); } }
        if wild(t, reg) { self.fact(Fact::new(k("met"), pos).thing(t), reg, d, wonder_pct); }
        true
    }

    /// Turn one event into facts. `me` is where the player stands.
    pub fn observe(&mut self, ev: &Event, w: &dyn WorldRead, me: BlockPos, d: &Data) {
        let reg = w.registry(); let pct = w.dial(Dial::XpWonder); let mine = ev.actor == EntityId::PLAYER; let near = ev.pos.dist2(me) <= 32 * 32;
        let f = |s: &mut Self, key: &str, x: Fact| s.fact(Fact { key: k(key), ..x }, reg, d, pct);
        let at = Fact::new(Sym::NONE, ev.pos); let here = Fact::new(Sym::NONE, me);
        match &ev.kind {
            EventKind::BlockBroken { block } if mine => { self.meet(Thing::block(*block), ev.pos, reg, d, pct); f(self, "broke", at.thing(Thing::block(*block))); }
            EventKind::BlockPlaced { block } if mine => { self.meet(Thing::block(*block), ev.pos, reg, d, pct); f(self, "placed", at.thing(Thing::block(*block))); }
            EventKind::TreeFelled { tree, logs } if mine => f(self, "felled", at.about(*tree).size(*logs as u32)),
            EventKind::Ignited { .. } if near => f(self, "ignited", at),
            EventKind::Exploded { .. } if near => f(self, "exploded", at),
            EventKind::Hurt { who, species, kind, .. } => {
                if *who == EntityId::PLAYER { f(self, "hurt_by", here.about(k(damage_name(*kind)))); if *kind == DamageKind::Shock && self.weather == WeatherKind::Storm { f(self, "struck", here); } }
                else if mine && { let t = reg.tags(Thing::creature(*species)); t.contains(&k("giant")) || t.contains(&k("predator")) } && !self.mercy.iter().any(|m| m.who == *who) && self.mercy.len() < 4 { self.mercy.push(Mercy { who: *who, species: *species, since: ev.tick, low: false }); }
            }
            EventKind::Killed { who, species } => { self.mercy.retain(|m| m.who != *who); if mine { f(self, "killed", at.thing(Thing::creature(*species))); } }
            EventKind::Tamed { species, .. } if mine => { self.meet(Thing::creature(*species), ev.pos, reg, d, pct); f(self, "tamed", at.thing(Thing::creature(*species))); }
            EventKind::Fed { who, species, .. } if mine => {
                f(self, "fed", at.thing(Thing::creature(*species)));
                if let Some(i) = self.mercy.iter().position(|m| m.who == *who && m.low) { let m = self.mercy.remove(i); f(self, "spared", at.thing(Thing::creature(m.species))); }
            }
            EventKind::PlayerDied { kind } => { let how = k(damage_name(*kind)); self.died = how; f(self, "died", here.about(how)); }
            EventKind::Respawned => { let how = self.died; f(self, "came_back", here.about(how)); }
            EventKind::Slept => { f(self, "slept", here); }
            EventKind::Ate { item } => f(self, "ate", here.thing(Thing::item(*item))),
            EventKind::Crafted { thing, count } if mine => { self.meet(*thing, me, reg, d, pct); f(self, "crafted", here.thing(*thing).size(*count as u32)); }
            EventKind::Harvested { crop } if mine => f(self, "harvested", at.thing(Thing::block(*crop))),
            EventKind::Planted { crop } if mine => f(self, "planted", at.thing(Thing::block(*crop))),
            EventKind::Moved { meters } => f(self, "moved", here.size(*meters as u32)),
            EventKind::Landmark { key } => { if self.places.len() < 2048 { self.places.insert(*key, ev.pos); } f(self, "found", at.about(*key)); if reg.structure(*key).is_some() { f(self, "found_built", at.thing(Thing { kind: ThingKind::Building, key: *key })); } }
            EventKind::BiomeEntered { biome } => f(self, "entered", here.about(*biome)),
            EventKind::Said { .. } if mine => f(self, "said", here),
            EventKind::ClaimMade { topic, believed, .. } if mine => { if !self.claims.contains(topic) && self.claims.len() < 256 { self.claims.push(*topic); } f(self, "claimed", here.about(*topic).size(*believed as u32)); }
            EventKind::ConvictionSpread { topic, holders, of, .. } if self.claims.contains(topic) => {
                f(self, "spread", at.about(*topic).size(*holders as u32));
                if *holders as u32 * 2 >= (*of).max(1) as u32 && *of >= 4 { f(self, "crowd_believes", at.about(*topic)); }
                if holders >= of && *of >= 6 { f(self, "village_believes", at.about(*topic)); }
            }
            EventKind::Gave { to, thing, count } if mine => {
                f(self, "gave", at.thing(*thing).size(*count as u32)); f(self, "helped", at.about(Sym::new(&format!("v{}", to.0))));
                let p = reg.props(*thing); if p.get(Prop::Magic) >= 30 || reg.tags(*thing).contains(&k("reagent")) { f(self, "gave_magic", at.thing(*thing)); }
            }
            EventKind::Traded { thing, .. } if mine => { f(self, "traded", at.thing(*thing)); if reg.props(*thing).get(Prop::Magic) >= 30 { f(self, "got_magic", at.thing(*thing)); } }
            EventKind::Stole { thing, .. } if mine => { f(self, "stole", at.thing(*thing)); if reg.props(*thing).get(Prop::Magic) >= 30 { f(self, "got_magic", at.thing(*thing)); } }
            EventKind::BellRung if mine => f(self, "rang", at),
            EventKind::Created { thing, how, .. } if mine => { self.met.insert(*thing); f(self, "created", here.thing(*thing)); f(self, if *how == Verb::Fuse { "fused" } else { "imagined" }, here.thing(*thing)); }
            EventKind::Cast { spell, clean } => { if mine { f(self, "cast", here.about(*spell)); if *clean { f(self, "cast_clean", here.about(*spell)); } } else if ev.pos.dist2(me) <= 24 * 24 { f(self, "saw_cast", at.about(*spell)); } }
            EventKind::Miscast { spell, .. } if mine => { self.miscast_at = ev.tick.max(1); f(self, "miscast", here.about(*spell)); }
            EventKind::Omen { .. } => f(self, "omen", here),
            EventKind::LawBorn { law, key } => {
                f(self, "law_born", here.about(*key));
                if let Some(l) = w.laws().iter().find(|l| l.id == *law) {
                    if l.cause.actor_id == EntityId::PLAYER { f(self, "law_mine", here.about(*key)); }
                    if l.cause.kind == CauseKind::Belief && !self.claims.is_empty() { f(self, "belief_law", here.about(*key)); }
                }
            }
            EventKind::LawChanged { .. } if mine => f(self, "law_changed", here),
            EventKind::DayPhase(p) => {
                f(self, "phase", here.about(k(phase_name(*p))));
                if *p == Phase::Dawn && w.surface_y(me.x, me.z).is_some_and(|y| me.y + 2 >= y) { f(self, "dawn_high", here.size(me.y.max(0) as u32)); }
            }
            EventKind::WeatherStarted(kind) => {
                if self.weather == WeatherKind::Storm && *kind != WeatherKind::Storm { if self.storm_ticks >= 600 && self.storm_out * 10 >= self.storm_ticks * 6 { f(self, "storm_out", here); } self.storm_ticks = 0; self.storm_out = 0; }
                self.weather = *kind; f(self, "weather", here.about(k(weather_name(*kind))));
            }
            EventKind::SeasonStarted(n) => f(self, "season", here.about(Sym::new(&format!("s{}", n % 4)))),
            EventKind::BaseFound { blocks } => f(self, "base", at.size(*blocks as u32)),
            EventKind::Recorded { kind } => {
                // "gift.lose.voice", "gift.raise.joining": how laws, bargains and other crates touch gifts
                let s = kind.as_str();
                if let Some(rest) = s.strip_prefix("gift.") { if let Some((verb, g)) = rest.split_once('.') && let Some(g) = Gift::ALL.iter().copied().find(|x| x.label().eq_ignore_ascii_case(g)) { match verb { "lose" | "give" => { self.lose(g, 1); } "raise" => { self.levels[g as usize] = (self.levels[g as usize] + 1).min(3); } _ => {} } } }
                else { f(self, "recorded", at.about(*kind)); }
            }
            _ => {}
        }
    }

    /// Look around: what is near, what the weather does, who was spared. Call every `SAMPLE` ticks.
    /// `seen`: blocks around the player and things in the pack; pack things are marked `true`.
    pub fn sample(&mut self, w: &dyn WorldRead, me: glam::Vec3, seen: &[(Thing, bool)], d: &Data) {
        let reg = w.registry(); let pct = w.dial(Dial::XpWonder); let at = BlockPos::from_vec(me); let tick = w.tick();
        for &(t, held) in seen { if self.meet(t, at, reg, d, pct) && held { self.fact(Fact::new(k("got"), at).thing(t), reg, d, pct); } }
        let mut near = std::mem::take(&mut self.scratch);
        w.near(me, 14.0, 12, &mut near);
        for e in &near { if e.kind == Kinds::CREATURE && e.species.is_some() { self.meet(Thing::creature(e.species), at, reg, d, pct); } }
        self.scratch = near;
        self.weather = w.weather();
        if self.weather == WeatherKind::Storm { self.storm_ticks += SAMPLE as u32; if w.surface_y(at.x, at.z).is_some_and(|y| at.y + 2 >= y) { self.storm_out += SAMPLE as u32; } }
        if self.miscast_at > 0 && tick >= self.miscast_at + 200 { self.miscast_at = 0; if w.entity(EntityId::PLAYER).is_some_and(|p| p.hp_pct > 0) { self.fact(Fact::new(k("survived_miscast"), at), reg, d, pct); } }
        let mut i = 0;
        while i < self.mercy.len() {
            let m = self.mercy[i];
            match w.entity(m.who) {
                Some(e) => {
                    if e.hp_pct <= 35 { self.mercy[i].low = true; }
                    let walked_away = e.pos.distance(me) > 30.0 || tick > m.since + 1200;
                    if self.mercy[i].low && walked_away { self.mercy.remove(i); self.fact(Fact::new(k("spared"), at).thing(Thing::creature(m.species)), reg, d, pct); continue; }
                    if tick > m.since + 2400 { self.mercy.remove(i); continue; }
                }
                // gone from sight while beaten and alive: mercy; never brought low: nothing
                None => { self.mercy.remove(i); if m.low { self.fact(Fact::new(k("spared"), at).thing(Thing::creature(m.species)), reg, d, pct); } continue; }
            }
            i += 1;
        }
        // laws that touch gifts: tag `dim_<gift>` takes a level while it holds, `lift_<gift>` adds one
        self.law_adj = [0; 9];
        for l in w.laws() { if !matches!(l.status, LawStatus::Active | LawStatus::Locked) { continue; } for t in &l.tags { let s = t.as_str(); let (dv, name) = if let Some(n) = s.strip_prefix("dim_") { (-1, n) } else if let Some(n) = s.strip_prefix("lift_") { (1, n) } else { continue };
            if let Some(g) = Gift::ALL.iter().find(|g| g.label().eq_ignore_ascii_case(name)) { self.law_adj[*g as usize] = (self.law_adj[*g as usize] + dv).clamp(-1, 1); } } }
    }

    // ------------------------------------------------------------ paths
    fn need_pct(&self, n: &Need, g: Gift) -> u32 {
        match n {
            Need::Count(c, want) => (self.count(*c) * 100 / (*want).max(1)).min(100),
            Need::Has(o, lv) => if self.levels[*o as usize] >= *lv { 100 } else { self.levels[*o as usize] as u32 * 100 / (*lv).max(1) as u32 },
            Need::Others(many, lv) => (Gift::ALL.iter().filter(|o| **o != g && self.levels[**o as usize] >= *lv).count() as u32 * 100 / (*many).max(1) as u32).min(100),
            Need::AllHeld(lv) => { let held: Vec<u8> = Gift::ALL.iter().filter(|o| **o != g).map(|o| self.levels[*o as usize]).filter(|l| *l > 0).collect(); let ok = held.iter().filter(|l| **l >= *lv).count() as u32; if held.len() >= 4 && ok as usize == held.len() { 100 } else { (ok * 100 / (held.len().max(4) as u32)).min(99) } }
            Need::Hours(h) => (self.played * 100 / ((*h).max(1) as u64 * HOUR)).min(100) as u32,
        }
    }
    /// 0..=100 toward one path.
    pub fn progress(&self, p: &PathDef) -> u8 { if p.needs.is_empty() { return 0; } (p.needs.iter().map(|n| self.need_pct(n, p.gift)).sum::<u32>() / p.needs.len() as u32) as u8 }
    fn open(&self, p: &PathDef) -> bool { self.levels[p.gift as usize] + 1 == p.level && !self.earned.iter().any(|e| e.path == p.key) }
    fn ready(&self, p: &PathDef) -> bool { self.open(p) && p.needs.iter().all(|n| self.need_pct(n, p.gift) >= 100) }
    /// The path closest to the next level of a gift, with its progress.
    pub fn next(&self, g: Gift, d: &'static Data) -> Option<(&'static PathDef, u8)> { d.paths.iter().filter(|p| p.gift == g && self.open(p)).map(|p| (p, self.progress(p))).max_by_key(|x| (x.1, std::cmp::Reverse(x.0.key))) }
    /// Grant at most one level, when the pacing allows. The caller plays the scene.
    pub fn advance(&mut self, tick: u64, d: &Data) -> Option<Grant> {
        if self.played < d.first as u64 * MINUTE || (!self.earned.is_empty() && self.played < self.last_grant + d.gap as u64 * MINUTE) { return None; }
        let i = d.paths.iter().position(|p| self.ready(p))?; let p = &d.paths[i];
        self.levels[p.gift as usize] = p.level; self.earned.push(Earned { gift: p.gift, level: p.level, path: p.key, tick }); self.last_grant = self.played;
        self.gain(p.wonder as u32 * 10);
        if self.gossip.len() < 8 { self.gossip.push((p.gift, p.level, tick + 20 * MINUTE)); }
        Some(Grant { gift: p.gift, level: p.level, path: i })
    }
    /// A gift given up, bargained away or taken by a law. It can be earned again only by a way not walked before.
    pub fn lose(&mut self, g: Gift, levels: u8) -> u8 { let had = self.levels[g as usize]; self.levels[g as usize] = had.saturating_sub(levels); had - self.levels[g as usize] }
    /// A line for a villager to say about a recent gift, at most one a minute.
    pub fn gossip_line(&mut self, tick: u64, d: &'static Data) -> Option<&'static str> {
        self.gossip.retain(|g| g.2 > tick);
        if self.gossip.is_empty() || tick < self.spoke_at + MINUTE { return None; }
        let (g, lv, _) = self.gossip[(tick / MINUTE) as usize % self.gossip.len()]; let lines = &d.gossip[g as usize]; if lines.is_empty() { return None; }
        self.spoke_at = tick; Some(lines[(tick / MINUTE + lv as u64) as usize % lines.len()].as_str())
    }
}
