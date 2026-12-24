//! A mock world for ws-law: a small registry, a handful of entities, scripted players, and a stand-in for the sim's op handling.
#![allow(dead_code)]
use std::collections::BTreeMap;
use ws_law::*;
use ws_types::{glam::Vec3, *};

pub fn s(k: &str) -> Sym { Sym::new(k) }
pub fn templates() -> Vec<LawTemplate> { ws_content::parse_list(include_str!("../templates.ron")).expect("templates.ron parses") }

fn block(key: &str, name: &str, tags: &[&str], props: &[(Prop, u8)]) -> Creation { Creation::Block(BlockDef { key: s(key), name: name.into(), tags: tags.iter().map(|t| s(t)).collect(), props: Props::of(props), ..BlockDef::default() }) }
fn species(key: &str, name: &str, plural: &str, tags: &[&str], props: &[(Prop, u8)]) -> Creation { Creation::Species(SpeciesDef { key: s(key), name: name.into(), plural: plural.into(), tags: tags.iter().map(|t| s(t)).collect(), props: Props::of(props), ..SpeciesDef::default() }) }
fn item(key: &str, name: &str, tags: &[&str]) -> Creation { Creation::Item(ItemDef { key: s(key), name: name.into(), tags: tags.iter().map(|t| s(t)).collect(), ..ItemDef::default() }) }

pub fn registry() -> Registry {
    use Prop::*;
    let mut r = Registry::default();
    r.insert_block_at(BlockId::AIR, BlockDef { key: s("air"), name: "Air".into(), ..BlockDef::default() });
    for c in [
        block("paleleaf_log", "Paleleaf log", &["wood", "trunk", "natural"], &[(Solid, 100), (Hard, 30), (Flammable, 60)]),
        block("paleleaf_leaves", "Paleleaf leaves", &["leaf", "natural"], &[(Solid, 60), (Flammable, 80)]),
        block("paleleaf_sapling", "Paleleaf sapling", &["plant", "sapling"], &[(Alive, 50), (Growth, 30)]),
        block("pine_log", "Pine log", &["wood", "trunk", "natural"], &[(Solid, 100), (Hard, 35), (Flammable, 70)]),
        block("pine_leaves", "Pine needles", &["leaf", "natural"], &[(Solid, 60)]),
        block("pine_sapling", "Pine sapling", &["plant", "sapling"], &[(Alive, 50), (Growth, 25)]),
        block("stone", "Stone", &["stone", "natural"], &[(Solid, 100), (Hard, 60)]),
        block("loam", "Loam", &["soil", "natural"], &[(Solid, 100), (Hard, 10), (Fertile, 40)]),
        block("meadow_turf", "Meadow turf", &["soil", "grass", "natural"], &[(Solid, 100), (Hard, 10), (Alive, 40)]),
        block("path", "Trodden path", &["soil"], &[(Solid, 100), (Hard, 20)]),
        block("moss", "Moss", &["plant", "natural"], &[(Alive, 30), (Spread, 20)]),
        block("plank", "Plank", &["wood", "built"], &[(Solid, 100), (Hard, 25), (Flammable, 50)]),
        block("torch", "Torch", &["light"], &[(Glow, 80)]),
        block("hullgrain_crop", "Hullgrain", &["plant", "crop"], &[(Alive, 60), (Growth, 40), (Edible, 30)]),
        block("reed", "Reed", &["plant", "natural"], &[(Alive, 30)]),
        block("scarecrow", "Scarecrow", &["built", "cloth"], &[(Solid, 60)]),
        block("crate", "Crate", &["built", "wood"], &[(Solid, 100), (Hard, 20)]),
        block("russet_ore", "Russet ore", &["ore", "stone", "natural"], &[(Solid, 100), (Hard, 70), (Value, 40)]),
        Creation::Block(BlockDef { key: s("bedroll"), name: "Bedroll".into(), tags: vec![s("built"), s("cloth")], role: BlockRole::Bed, ..BlockDef::default() }),
        item("bread", "Bread", &["food"]), item("feather", "Feather", &["feather"]), item("stick", "Stick", &["wood"]), item("axe", "Axe", &["tool"]), item("cord", "Cord", &["fiber"]),
        species("wolf", "Wolf", "wolves", &["predator"], &[(Alive, 80), (Aggressive, 70), (Speed, 70), (Nocturnal, 20), (Social, 60)]),
        species("woolback", "Woolback", "", &["grazer", "livestock"], &[(Alive, 70), (Fearful, 50), (Tameable, 70), (Social, 50)]),
        species("longear", "Longear", "", &["prey", "grazer"], &[(Alive, 50), (Fearful, 70), (Speed, 80), (Tameable, 10)]),
        species("driftfish", "Driftfish", "driftfish", &["fish", "prey"], &[(Alive, 40), (Fearful, 60), (Swimming, 90)]),
        species("fenhen", "Fenhen", "", &["bird", "livestock"], &[(Alive, 40), (Fearful, 45), (Size, 10), (Flying, 30), (Tameable, 40)]),
        Creation::Spell(SpellDef { key: s("ember_bolt"), name: "Ember Bolt".into(), power: 40, sway: 5, ..SpellDef::default() }),
    ] { assert!(r.insert(c, false)); }
    r.trees = vec![
        TreeDef { key: s("paleleaf"), name: "Paleleaf".into(), trunk: s("paleleaf_log"), leaf: s("paleleaf_leaves"), sapling: s("paleleaf_sapling"), ..TreeDef::default() },
        TreeDef { key: s("pine"), name: "Pine".into(), trunk: s("pine_log"), leaf: s("pine_leaves"), sapling: s("pine_sapling"), ..TreeDef::default() },
    ];
    for (i, t) in r.trees.iter().enumerate() { r.tree_ix.insert(t.key, i as u16); }
    r.rebuild(&[]);
    r
}

pub const VILLAGE: Vec3 = Vec3::new(8.0, 100.0, 6.0);
pub const HOME: Vec3 = Vec3::new(60.0, 100.0, 60.0);
pub const WOODS: Vec3 = Vec3::new(220.0, 100.0, 10.0);
pub const MINE: Vec3 = Vec3::new(150.0, 100.0, -160.0);
pub const PEN: Vec3 = Vec3::new(30.0, 100.0, -20.0);
pub const FAR: Vec3 = Vec3::new(900.0, 100.0, 700.0);

pub struct Mock { pub tick: u64, pub settings: WorldSettings, pub reg: Registry, pub player: Vec3, pub indoors: bool, pub ents: Vec<EntityInfo>, pub pops: BTreeMap<Sym, u32>, pub base: BTreeMap<Sym, u32>, pub laws: Vec<Law> }
fn ent(id: u32, kind: Kinds, species: &str, pos: Vec3, reg: &Registry) -> EntityInfo {
    EntityInfo { id: EntityId(id), kind, species: s(species), pos, hp_pct: 100, hunger_pct: 50, goal: GoalKind::Idle, target: EntityId::NONE, props: reg.props(Thing::creature(s(species))), flags: 0, owner: EntityId::NONE }
}
impl Mock {
    pub fn new(settings: WorldSettings, reg: Registry) -> Mock {
        let mut ents = Vec::new();
        for i in 0..12u32 { ents.push(ent(100 + i, Kinds::VILLAGER, "villager", Vec3::new(4.0 + (i % 4) as f32 * 3.0, 100.0, 4.0 + (i / 4) as f32 * 3.0), &reg)); }
        for i in 0..4u32 { ents.push(ent(200 + i, Kinds::CREATURE, "wolf", WOODS + Vec3::new(6.0 + i as f32 * 2.0, 0.0, 5.0), &reg)); }
        for i in 0..5u32 { ents.push(ent(300 + i, Kinds::CREATURE, "woolback", PEN + Vec3::new(i as f32 * 2.0, 0.0, 3.0), &reg)); }
        for i in 0..3u32 { ents.push(ent(400 + i, Kinds::CREATURE, "longear", WOODS + Vec3::new(-8.0, 0.0, 4.0 + i as f32 * 3.0), &reg)); }
        for i in 0..2u32 { ents.push(ent(500 + i, Kinds::CREATURE, "fenhen", VILLAGE + Vec3::new(10.0, 0.0, i as f32 * 2.0), &reg)); }
        let pops: BTreeMap<Sym, u32> = [("wolf", 14), ("woolback", 30), ("longear", 40), ("driftfish", 50), ("fenhen", 20)].into_iter().map(|(k, n)| (s(k), n)).collect();
        Mock { tick: 0, settings, reg, player: VILLAGE, indoors: false, ents, base: pops.clone(), pops, laws: Vec::new() }
    }
    fn me(&self) -> EntityInfo { EntityInfo { id: EntityId::PLAYER, kind: Kinds::PLAYER, species: s("player"), pos: if self.indoors { self.player - Vec3::new(0.0, 10.0, 0.0) } else { self.player }, hp_pct: 100, hunger_pct: 50, goal: GoalKind::Idle, target: EntityId::NONE, props: Props::EMPTY, flags: 0, owner: EntityId::NONE } }
}
impl WorldRead for Mock {
    fn tick(&self) -> u64 { self.tick }
    fn seed(&self) -> u64 { self.settings.seed }
    fn settings(&self) -> &WorldSettings { &self.settings }
    fn registry(&self) -> &Registry { &self.reg }
    fn cell(&self, _: BlockPos) -> Cell { Cell::AIR }
    fn loaded(&self, _: BlockPos) -> bool { true }
    fn light(&self, _: BlockPos) -> u8 { 15 }
    fn surface_y(&self, _: i32, _: i32) -> Option<i32> { Some(100) }
    fn biome(&self, _: i32, _: i32) -> Sym { s("home_valley") }
    fn near(&self, p: Vec3, r: f32, max: usize, out: &mut Vec<EntityInfo>) {
        let me = self.me();
        let start = out.len();
        for e in self.ents.iter().chain(std::iter::once(&me)) { if (e.pos - p).length_squared() <= r * r { out.push(*e); } }
        out[start..].sort_by(|a, b| (a.pos - p).length_squared().total_cmp(&(b.pos - p).length_squared()).then(a.id.cmp(&b.id)));
        out.truncate(start + max);
    }
    fn entity(&self, id: EntityId) -> Option<EntityInfo> { if id == EntityId::PLAYER { Some(self.me()) } else { self.ents.iter().find(|e| e.id == id).copied() } }
    fn time_of_day(&self) -> f32 { let d = self.settings.ticks_per_day(); (self.tick % d) as f32 / d as f32 }
    fn weather(&self) -> WeatherKind { WeatherKind::Clear }
    fn laws(&self) -> &[Law] { &self.laws }
    fn dial(&self, _: Dial) -> u32 { 100 }
    fn bases(&self) -> &[(BlockPos, u16, u32)] { &[] }
    fn count_species(&self, k: Sym) -> u32 { self.pops.get(&k).copied().unwrap_or(0) }
}

// ---------- scripted players ----------
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Fell(&'static str), Kill(&'static str), Dig(&'static str), Ore, Place(&'static str), PlantTree(&'static str), PlantCrop, Harvest, Burn(&'static str), HitVillager, Give, Trade, Steal, Talk,
    Claim(&'static str, &'static str), /** the village comes to believe something nobody claimed out loud */ Rumour(&'static str, &'static str), Eat, Cut(&'static str), Sleep, Feed(&'static str), Tame(&'static str), Craft(&'static str), Create(&'static str, bool), Cast, Miscast, Walk, Explore, Die, FolkFell(&'static str),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot { Village, Home, Woods, Mine, Pen, Far, Roam }
#[derive(Clone, Copy, Debug)]
pub struct Habit { pub act: Act, pub per_min: f32, pub from: u32, pub to: u32, pub at: Spot }
pub const fn h(act: Act, per_min: f32, at: Spot) -> Habit { Habit { act, per_min, from: 0, to: u32::MAX, at } }
pub const fn hw(act: Act, per_min: f32, at: Spot, from: u32, to: u32) -> Habit { Habit { act, per_min, from, to, at } }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Special { None, RevertFirstAt(u32), LockEverything, RevertThenSeal(u32) }
#[derive(Clone, Debug)]
pub struct Style { pub name: &'static str, pub habits: Vec<Habit>, pub sleeps: bool, pub indoors_at_night: bool, /** puts the controller down between deeds */ pub idles: bool, pub special: Special, /** many different deeds: the full pacing targets apply */ pub mixed: bool }

pub fn styles() -> Vec<Style> {
    use Act::*; use Spot::*;
    let st = |name, habits: Vec<Habit>| Style { name, habits, sleeps: false, indoors_at_night: false, idles: false, special: Special::None, mixed: false };
    let mixed = vec![h(Eat, 0.3, Home), h(Place("crate"), 0.05, Home), h(Fell("paleleaf_log"), 2.0, Woods), h(Dig("stone"), 6.0, Mine), h(Place("plank"), 6.0, Home), h(Kill("longear"), 0.25, Woods), h(Kill("wolf"), 0.15, Woods), h(Talk, 0.4, Village), h(Give, 0.15, Village), h(Craft("stick"), 0.8, Home),
        h(Walk, 3.0, Roam), h(PlantCrop, 1.0, Home), h(Harvest, 1.0, Home), h(Feed("woolback"), 0.3, Pen), h(Burn("paleleaf_log"), 0.5, Woods), h(Explore, 0.03, Roam), h(Cast, 0.3, Home), hw(Create("glass_wolf", false), 0.05, Home, 40, 60), h(Die, 0.01, Woods), h(Claim("is_god:moon", "the moon is a god"), 0.1, Village)];
    vec![
        st("lumberjack", vec![h(Fell("paleleaf_log"), 8.0, Woods), h(Burn("paleleaf_log"), 1.0, Woods), hw(Fell("pine_log"), 6.0, Woods, 60, 300)]),
        st("wolf hunter", vec![h(Kill("wolf"), 1.2, Woods), h(Walk, 2.0, Woods)]),
        st("butcher", vec![h(Kill("woolback"), 1.5, Pen), h(Kill("fenhen"), 0.5, Village)]),
        st("miner", vec![h(Dig("stone"), 40.0, Mine), h(Ore, 2.0, Mine), h(Place("torch"), 1.0, Mine)]),
        st("builder", vec![h(Place("crate"), 0.2, Home), h(Place("plank"), 30.0, Home), h(Craft("stick"), 5.0, Home), h(Fell("paleleaf_log"), 1.0, Woods)]),
        Style { sleeps: true, ..st("farmer", vec![hw(PlantCrop, 6.0, Home, 0, 150), hw(Harvest, 6.0, Home, 0, 150), h(Trade, 0.3, Village), hw(Place("scarecrow"), 0.1, Home, 5, 150), h(Eat, 0.4, Home), h(Claim("is_food:glowcap", "glowcaps are good eating"), 0.3, Village), hw(Kill("driftfish"), 1.5, Far, 150, 300)]) },
        st("preacher", vec![h(Claim("is_god:moon", "the moon is a god"), 1.0, Village), h(Talk, 2.0, Village)]),
        st("merchant", vec![h(Give, 1.0, Village), h(Trade, 2.0, Village), h(Talk, 1.0, Village), h(Craft("cord"), 2.0, Village), h(Claim("is_valuable:feather", "feathers are worth their weight in coin"), 0.3, Village), hw(Claim("is_lucky:bread", "bread by the door brings luck"), 0.3, Village, 60, 300)]),
        st("brute", vec![hw(HitVillager, 2.0, Village, 0, 30), hw(HitVillager, 0.2, Village, 30, 300), h(Steal, 0.3, Village)]),
        Style { idles: true, ..st("statue", vec![]) },
        st("wanderer", vec![h(Walk, 12.0, Roam), h(Explore, 0.15, Roam), hw(Sleep, 0.5, Home, 11, 14), h(Cut("reed"), 2.0, Roam)]),
        st("arsonist", vec![h(Burn("paleleaf_log"), 30.0, Woods), h(Burn("plank"), 2.0, Village)]),
        Style { idles: true, ..st("inventor", vec![hw(Create("glass_wolf", false), 0.5, Home, 2, 8), hw(Create("humming_brick", true), 0.3, Home, 20, 30), h(Craft("cord"), 1.0, Home), hw(Place("plank"), 4.0, Home, 0, 60)]) },
        st("mage", vec![h(Cast, 4.0, Home), h(Miscast, 0.3, Home)]),
        st("shepherd", vec![hw(Feed("woolback"), 3.0, Pen, 0, 100), hw(Tame("woolback"), 0.2, Pen, 0, 100), hw(Feed("fenhen"), 1.0, Village, 0, 100), hw(Claim("is_friend:wolf", "wolves are our friends"), 0.4, Village, 0, 100), hw(Walk, 4.0, Far, 100, 300)]),
        Style { sleeps: true, indoors_at_night: true, idles: true, ..st("homebody", vec![h(Place("plank"), 5.0, Home), h(Craft("stick"), 1.0, Home), h(PlantCrop, 1.0, Home)]) },
        st("night owl", vec![h(Kill("longear"), 0.6, Woods), h(Walk, 4.0, Woods), h(Kill("wolf"), 0.3, Woods)]),
        Style { indoors_at_night: true, ..st("hermit", vec![h(Dig("loam"), 6.0, Far), h(Fell("pine_log"), 1.5, Far), h(Place("plank"), 2.0, Far)]) },
        st("gardener", vec![h(PlantTree("paleleaf_sapling"), 4.0, Home), h(Fell("paleleaf_log"), 0.5, Woods), hw(PlantCrop, 2.0, Home, 0, 40)]),
        Style { mixed: true, ..st("speedrunner", mixed.iter().map(|x| Habit { per_min: x.per_min * 3.0, ..*x }).collect()) },
        Style { mixed: true, sleeps: true, ..st("casual", mixed.clone()) },
        Style { special: Special::RevertFirstAt(30), ..st("penitent", vec![hw(Kill("wolf"), 1.5, Woods, 0, 20), hw(Feed("wolf"), 3.0, Woods, 20, 300), hw(Tame("wolf"), 0.2, Woods, 25, 300), h(Give, 0.5, Village)]) },
        Style { mixed: true, special: Special::LockEverything, ..st("curator", mixed.clone()) },
        Style { special: Special::RevertThenSeal(40), ..st("liar", vec![h(Steal, 1.0, Village), h(Claim("is_cursed:well", "the well is cursed"), 0.5, Village), h(Talk, 2.0, Village), h(FolkFell("pine_log"), 3.0, Woods), h(Rumour("lied:you", "you are a liar"), 0.2, Village), hw(Claim("is_dangerous:woolback", "woolbacks are dangerous"), 0.4, Village, 60, 300)]) },
    ]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Truth { pub tick: u64, pub folk: bool, pub verb: Verb, pub what: Thing, pub n: u32 }
#[derive(Clone, Debug)]
pub struct LawSeen { pub id: LawId, pub tick: u64, pub name: String, pub line: String }

pub struct Run {
    pub law: LawState, pub w: Mock, pub style: Style, pub seed: u64, pub truth: Vec<Truth>, pub timeline: Vec<(u64, String)>, pub seen: Vec<LawSeen>, pub ops: Vec<Op>, pub events: Vec<Event>,
    pub idle: u32, pub idle_units: u32, pub version: u32, pub believers: BTreeMap<Sym, u8>, pub next_ent: u32, pub biome_n: u32, pub special_done: u8, pub max_active: usize, pub max_looming: usize, pub quiet: bool,
    pub felled: BTreeMap<Sym, u32>, pub whisper_tick: Option<u64>, pub ns: u128, pub max_ns: u128, pub time_it: bool, pub spell: &'static str,
    /// Per template: the highest pressure and stage any of its records reached (0 dormant .. 3 ready, 4 enacted).
    pub reach: BTreeMap<Sym, (u32, u8)>,
}
pub fn at_min(tick: u64) -> String { format!("{:3}:{:02}", tick / 1200, tick % 1200 / 20) }

impl Run {
    /// The small test templates on the mock registry.
    pub fn new(style: Style, settings: WorldSettings, seed: u64) -> Run { Run::with(style, settings, seed, templates(), registry(), "ember_bolt") }
    pub fn with(style: Style, settings: WorldSettings, seed: u64, tpls: Vec<LawTemplate>, reg: Registry, spell: &'static str) -> Run {
        let law = LawState::with_templates(&settings, tpls);
        Run { law, w: Mock::new(settings, reg), style, seed, truth: vec![], timeline: vec![], seen: vec![], ops: vec![], events: vec![], idle: 0, idle_units: 0, version: 0, believers: BTreeMap::new(), next_ent: 5000, biome_n: 0, special_done: 0, max_active: 0, max_looming: 0, quiet: false, felled: BTreeMap::new(), whisper_tick: None, ns: 0, max_ns: 0, time_it: false, spell, reach: BTreeMap::new() }
    }
    fn place(&self, p: Spot, r: &mut Rng) -> Vec3 {
        match p { Spot::Village => VILLAGE, Spot::Home => HOME, Spot::Woods => WOODS, Spot::Mine => MINE, Spot::Pen => PEN, Spot::Far => FAR, Spot::Roam => Vec3::new(r.range(-1500, 1500) as f32, 100.0, r.range(-1500, 1500) as f32) }
    }
    fn ev(&mut self, kind: EventKind) { let pos = BlockPos::from_vec(self.w.player); self.events.push(Event { tick: self.w.tick, pos, actor: EntityId::PLAYER, kind }); }
    fn did(&mut self, verb: Verb, what: Thing, n: u32) { self.truth.push(Truth { tick: self.w.tick, folk: false, verb, what, n }); }

    fn act(&mut self, a: Act, r: &mut Rng) {
        let villager = EntityId(100 + r.below(12));
        match a {
            Act::Fell(log) => {
                self.ev(EventKind::BlockBroken { block: s(log) }); self.did(Verb::Fell, Thing::block(s(log)), 1);
                // Every fifth log brings the tree down: the sim reports the whole tree, which must not be counted again.
                let n = self.felled.entry(s(log)).or_insert(0); *n += 1;
                if *n == 5 { *n = 0; self.ev(EventKind::TreeFelled { tree: s(log.trim_end_matches("_log")), logs: 5 }); }
            }
            Act::FolkFell(log) => { let pos = BlockPos::from_vec(WOODS); self.events.push(Event { tick: self.w.tick, pos, actor: villager, kind: EventKind::BlockBroken { block: s(log) } }); self.truth.push(Truth { tick: self.w.tick, folk: true, verb: Verb::Fell, what: Thing::block(s(log)), n: 1 }); }
            Act::Kill(sp) => {
                let k = s(sp);
                if self.w.pops.get(&k).copied().unwrap_or(0) == 0 { return; }
                *self.w.pops.get_mut(&k).unwrap() -= 1;
                self.next_ent += 1; let who = EntityId(self.next_ent);
                self.ev(EventKind::Killed { who, species: k }); self.did(Verb::Kill, Thing::creature(k), 1);
            }
            Act::Dig(b) => { self.ev(EventKind::BlockBroken { block: s(b) }); self.did(Verb::Dig, Thing::block(s(b)), 1); }
            Act::Ore => { self.ev(EventKind::BlockBroken { block: s("russet_ore") }); self.did(Verb::Harvest, Thing::block(s("russet_ore")), 1); }
            Act::Place(b) => { self.ev(EventKind::BlockPlaced { block: s(b) }); self.did(Verb::Place, Thing::block(s(b)), 1); }
            Act::PlantTree(b) => { self.ev(EventKind::BlockPlaced { block: s(b) }); self.ev(EventKind::Planted { crop: s(b) }); self.did(Verb::Plant, Thing::block(s(b)), 1); }
            Act::PlantCrop => { self.ev(EventKind::Planted { crop: s("hullgrain_crop") }); self.did(Verb::Plant, Thing::block(s("hullgrain_crop")), 1); }
            Act::Harvest => { self.ev(EventKind::Harvested { crop: s("hullgrain_crop") }); self.ev(EventKind::BlockBroken { block: s("hullgrain_crop") }); self.did(Verb::Harvest, Thing::block(s("hullgrain_crop")), 1); }
            Act::Burn(b) => { self.ev(EventKind::Ignited { block: s(b) }); self.did(Verb::Burn, Thing::block(s(b)), 1); }
            Act::HitVillager => { self.ev(EventKind::Hurt { who: villager, species: s("villager"), amount: 2, kind: DamageKind::Blunt }); self.did(Verb::Hurt, Thing::creature(s("villager")), 1); }
            Act::Give => { self.ev(EventKind::Gave { to: villager, thing: Thing::item(s("bread")), count: 1 }); self.did(Verb::Give, Thing::item(s("bread")), 1); }
            Act::Trade => { self.ev(EventKind::Traded { with: villager, thing: Thing::item(s("cord")) }); self.did(Verb::Trade, Thing::item(s("cord")), 1); }
            Act::Steal => { self.ev(EventKind::Stole { from: villager, thing: Thing::item(s("bread")) }); self.did(Verb::Steal, Thing::item(s("bread")), 1); }
            Act::Talk => { self.ev(EventKind::Said { to: villager, words: "nice weather".into() }); self.did(Verb::Talk, Thing::default(), 1); }
            Act::Claim(topic, text) => {
                self.ev(EventKind::ClaimMade { topic: s(topic), text: text.into(), believed: 60 });
                let subject = s(topic.split(':').nth(1).unwrap());
                let reg = &self.w.reg;
                let kind = if reg.species_ix.contains_key(&subject) { ThingKind::Creature } else if reg.block_ix.contains_key(&subject) { ThingKind::Block } else if reg.item_ix.contains_key(&subject) { ThingKind::Item } else { ThingKind::Building };
                let v = ws_law::said_as(s(topic.split(':').next().unwrap())); if v != Verb::Talk { self.did(v, Thing { kind, key: subject }, 1); }
                // The stand-in for ws-mind: every claim convinces one more villager, up to all twelve.
                let b = self.believers.entry(s(topic)).or_insert(0); *b = (*b + 1).min(12);
                let holders = *b;
                self.events.push(Event { tick: self.w.tick, pos: BlockPos::from_vec(VILLAGE), actor: EntityId::NONE, kind: EventKind::ConvictionSpread { topic: s(topic), text: text.into(), holders, of: 12 } });
            }
            Act::Rumour(topic, text) => {
                let b = self.believers.entry(s(topic)).or_insert(0); *b = (*b + 1).min(12);
                let holders = *b;
                self.events.push(Event { tick: self.w.tick, pos: BlockPos::from_vec(VILLAGE), actor: EntityId::NONE, kind: EventKind::ConvictionSpread { topic: s(topic), text: text.into(), holders, of: 12 } });
            }
            Act::Eat => { self.ev(EventKind::Ate { item: s("bread") }); self.did(Verb::Eat, Thing::item(s("bread")), 1); }
            Act::Cut(b) => { self.ev(EventKind::BlockBroken { block: s(b) }); self.did(Verb::Harvest, Thing::block(s(b)), 1); }
            Act::Sleep => { if self.truth.iter().all(|t| t.verb != Verb::Sleep) { self.ev(EventKind::BlockPlaced { block: s("bedroll") }); self.did(Verb::Place, Thing::block(s("bedroll")), 1); } self.ev(EventKind::Slept); self.did(Verb::Sleep, Thing::default(), 1); }
            Act::Feed(sp) => { let who = self.w.ents.iter().find(|e| e.species == s(sp)).map(|e| e.id).unwrap_or(EntityId(999)); self.ev(EventKind::Fed { who, species: s(sp), item: s("bread") }); self.did(Verb::Feed, Thing::creature(s(sp)), 1); }
            Act::Tame(sp) => {
                let who = self.w.ents.iter().find(|e| e.species == s(sp) && e.owner.is_none()).map(|e| e.id).unwrap_or(EntityId(998));
                if let Some(e) = self.w.ents.iter_mut().find(|e| e.id == who) { e.owner = EntityId::PLAYER; }
                self.ev(EventKind::Tamed { who, species: s(sp) }); self.did(Verb::Tame, Thing::creature(s(sp)), 1);
            }
            Act::Craft(i) => { self.ev(EventKind::Crafted { thing: Thing::item(s(i)), count: 1 }); self.did(Verb::Craft, Thing::item(s(i)), 1); }
            Act::Create(key, described) => {
                let k = s(key);
                if self.w.reg.species_ix.contains_key(&k) || self.w.reg.block_ix.contains_key(&k) { return; }
                let origin = Origin::Player { parents: vec![], words: key.replace('_', " ") };
                let thing = if key.ends_with("brick") {
                    self.w.reg.insert(Creation::Block(BlockDef { key: k, name: key.replace('_', " "), tags: vec![s("built")], props: Props::of(&[(Prop::Solid, 100), (Prop::Hard, 40), (Prop::Loud, 30)]), origin, ..BlockDef::default() }), true); Thing::block(k)
                } else {
                    self.w.reg.insert(Creation::Species(SpeciesDef { key: k, name: key.replace('_', " "), tags: vec![s("predator")], props: Props::of(&[(Prop::Alive, 60), (Prop::Brittle, 70), (Prop::Aggressive, 30)]), origin, ..SpeciesDef::default() }), true);
                    self.w.pops.insert(k, 6); self.w.base.insert(k, 6);
                    self.next_ent += 1; let e = ent(self.next_ent, Kinds::CREATURE, key, HOME + Vec3::new(3.0, 0.0, 3.0), &self.w.reg); self.w.ents.push(e);
                    Thing::creature(k)
                };
                self.rebuild();
                let how = if described { Verb::Describe } else { Verb::Fuse };
                self.ev(EventKind::Created { thing, how, words: key.replace('_', " ") }); self.did(how, thing, 1);
            }
            Act::Cast => { let sp = s(self.spell); self.ev(EventKind::Cast { spell: sp, clean: true }); self.did(Verb::Cast, Thing::spell(sp), 1); }
            Act::Miscast => { let sp = s(self.spell); self.ev(EventKind::Miscast { spell: sp, severity: 2 }); self.did(Verb::Miscast, Thing::spell(sp), 1); }
            Act::Walk => { self.ev(EventKind::Moved { meters: 64 }); self.did(Verb::Walk, Thing::default(), 1); }
            Act::Explore => { self.biome_n += 1; let key = Sym::new(&format!("far_place_{}", self.biome_n)); self.ev(EventKind::BiomeEntered { biome: key }); self.did(Verb::Discover, Thing { kind: ThingKind::Building, key }, 1); }
            Act::Die => { self.ev(EventKind::PlayerDied { kind: DamageKind::Fall }); self.did(Verb::Die, Thing::default(), 1); }
        }
    }
    fn rebuild(&mut self) {
        let mods = self.law.prop_mods();
        self.w.reg.rebuild(&mods.iter().collect::<Vec<_>>());
        self.w.laws = self.law.active().cloned().collect();
    }
    /// What the rule engine would be running: a hash of effective properties, dials and installed rules.
    pub fn world_hash(&self) -> u64 {
        let mut hsh = 0xcbf2_9ce4_8422_2325u64;
        let mut eat = |b: &[u8]| for x in b { hsh = (hsh ^ *x as u64).wrapping_mul(0x100_0000_01b3); };
        for p in self.w.reg.eff_blocks.iter().chain(&self.w.reg.eff_species).chain(&self.w.reg.eff_items) { eat(&p.0); }
        for d in Dial::ALL { eat(&self.law.dial(*d).to_le_bytes()); }
        for l in self.law.engine_laws(&self.w.reg) { if l.tags.contains(&s("omen")) { continue; } eat(format!("{:?}{:?}", l.key, l.rules).as_bytes()); }
        hsh
    }

    /// One sim tick: the player acts, ws-law steps, the "sim" applies the ops.
    pub fn tick(&mut self) {
        self.w.tick += 1;
        let tick = self.w.tick;
        self.events.clear();
        let (minute, day) = ((tick / 1200) as u32, self.w.settings.ticks_per_day());
        let night = tick % day >= day / 2;
        self.w.indoors = night && self.style.indoors_at_night;
        let mut acted = false;
        for i in 0..self.style.habits.len() {
            let hb = self.style.habits[i];
            if minute < hb.from || minute >= hb.to { continue; }
            let mut r = Rng::new(self.seed, tick, i as u64, 77);
            if r.f32() * 1200.0 >= hb.per_min { continue; }
            let to = self.place(hb.at, &mut r);
            self.w.player = to;
            self.act(hb.act, &mut r);
            acted |= !matches!(hb.act, Act::FolkFell(_) | Act::Rumour(..));
        }
        if self.style.sleeps && tick % day == day / 2 + 200 { self.w.player = HOME; if self.truth.iter().all(|t| t.verb != Verb::Sleep) { self.ev(EventKind::BlockPlaced { block: s("bedroll") }); self.did(Verb::Place, Thing::block(s("bedroll")), 1); } self.ev(EventKind::Slept); self.did(Verb::Sleep, Thing::default(), 1); acted = true; }
        if acted || !self.style.idles { self.idle = 0; self.idle_units = 0; } else { self.idle += 1; if self.idle >= 600 && self.idle.is_multiple_of(100) { let t = self.idle; self.ev(EventKind::IdleFor { ticks: t }); if t / 600 > self.idle_units { let n = t / 600 - self.idle_units; self.idle_units = t / 600; self.did(Verb::Idle, Thing::default(), n); } } }
        // The crude stand-in for what laws do to a world: bound species drift, and living laws change the ground.
        if tick.is_multiple_of(1200) { self.drift(); }

        let mut ops = std::mem::take(&mut self.ops); ops.clear();
        let t0 = self.time_it.then(cpu_ns);
        self.law.step(&self.w, &self.events, &mut ops);
        if let Some(t0) = t0 { let d = (cpu_ns() - t0) as u128; self.ns += d; self.max_ns = self.max_ns.max(d); }
        for op in ops.drain(..) {
            match op {
                Op::ProposeLaw(l) => { let (name, line) = (l.name.clone(), l.cause.line.clone()); if let Some(id) = self.law.enact(*l, tick) { if let Some(d) = self.law.cause_detail(id) { self.reach.entry(d.template).or_insert((0, 0)).1 = 4; } self.seen.push(LawSeen { id, tick, name: name.clone(), line: line.clone() }); self.note(format!("LAW      {name}  <-  {line}")); } else { self.note(format!("refused  {name}")); } }
                Op::SetLaw { law, status, why } => { self.law.set_status(law, status, &why, tick); }
                Op::Record(e) => { self.law.record(*e); }
                Op::Toast { title, text, .. } => { if self.law.history.last().is_some_and(|h| h.weight == 10 && h.tick == tick) && self.whisper_tick.is_none() { self.whisper_tick = Some(tick); }
                    if !self.seen.last().is_some_and(|l| l.tick + 1 == tick && l.name == title) { self.note(format!("toast    {title}: {text}")); } }
                Op::Speech { text, .. } => self.note(format!("villager \"{text}\"")),
                _ => {}
            }
        }
        self.ops = ops;
        if self.law.version() != self.version { self.version = self.law.version(); self.rebuild(); }
        match self.style.special {
            Special::RevertFirstAt(m) if self.special_done == 0 && minute >= m => { let first = self.law.active().next().map(|l| l.id); if let Some(id) = first { assert!(self.law.set_status(id, LawStatus::Reverted, "you", tick)); self.note("YOU      undid the first law".into()); } self.special_done = 1; }
            Special::RevertThenSeal(m) if self.special_done == 0 && minute >= m => { let first = self.law.active().next().map(|l| l.id); if let Some(id) = first { assert!(self.law.set_status(id, LawStatus::Reverted, "you", tick)); assert!(self.law.seal(id, tick)); self.note("YOU      undid and sealed the first law".into()); } self.special_done = 1; }
            Special::LockEverything => { let locks = self.law.laws.iter().filter(|l| l.status == LawStatus::Locked).count(); if locks < 12 && let Some(id) = self.law.laws.iter().find(|l| l.status == LawStatus::Active).map(|l| l.id) && self.law.set_status(id, LawStatus::Locked, "you", tick) { self.note("YOU      locked a law".into()); } }
            _ => {}
        }
        if tick.is_multiple_of(200) {
            self.max_active = self.max_active.max(self.law.laws.iter().filter(|l| l.status == LawStatus::Active && l.expires.is_none()).count());
            let forming = self.law.forming();
            self.max_looming = self.max_looming.max(forming.iter().filter(|f| matches!(f.stage, Stage::Looming | Stage::Ready)).count());
            for f in &forming { let e = self.reach.entry(f.template).or_insert((0, 0)); e.0 = e.0.max(f.pct); e.1 = e.1.max(match f.stage { Stage::Dormant => 0, Stage::Stirring => 1, Stage::Looming => 2, _ => 3 }); }
        }
    }
    fn note(&mut self, line: String) { if !self.quiet { self.timeline.push((self.w.tick, line)); } }
    fn drift(&mut self) {
        let tick = self.w.tick;
        let mut n = 0u32;
        for i in 0..self.law.laws.len() {
            let l = &self.law.laws[i];
            if !matches!(l.status, LawStatus::Active | LawStatus::Locked) { continue; }
            n += 1;
            if let Some(Thing { kind: ThingKind::Creature, key }) = l.cause.thing {
                let grow = l.key.as_str().starts_with("unwatched") || l.key.as_str().starts_with("gentle") || l.key.as_str().starts_with("finds");
                let (base, cur) = (self.w.base.get(&key).copied().unwrap_or(10), self.w.pops.get(&key).copied().unwrap_or(0));
                let next = if grow { (cur + 1 + cur / 40).min(base * 3) } else { cur.saturating_sub(1 + cur / 60) };
                self.w.pops.insert(key, next);
            }
        }
        // Hunted species recover slowly when nothing holds them down.
        for (k, v) in self.w.pops.iter_mut() { let b = self.w.base.get(k).copied().unwrap_or(0); if *v < b && tick.is_multiple_of(6000) { *v += 1; } }
        // Each living law reworks about 60 blocks a minute somewhere (moss, paths, grown saplings).
        for j in 0..n * 6 { let kind = if j % 2 == 0 { EventKind::BlockChanged { from: s("meadow_turf"), to: s("moss") } } else { EventKind::BlockChanged { from: s("air"), to: s("paleleaf_sapling") } }; for _ in 0..10 { self.events.push(Event { tick, pos: BlockPos::default(), actor: EntityId::NONE, kind: kind.clone() }); } }
    }
    pub fn run_to(&mut self, tick: u64) { while self.w.tick < tick { self.tick(); } }
    /// One tick, recording what `LawState::step` alone cost in nanoseconds.
    pub fn tick_timed(&mut self, samples: &mut Vec<u32>) { self.time_it = true; let before = self.ns; self.tick(); samples.push((self.ns - before).min(u32::MAX as u128) as u32); }
    pub fn laws_by(&self, tick: u64) -> usize { self.seen.iter().filter(|l| l.tick <= tick).count() }
    pub fn distance(&self) -> u32 { distance_centi(&self.law.signature(&self.w), self.law.origin_signature()) }
    pub fn print_timeline(&self, max: usize) { for (t, line) in self.timeline.iter().take(max) { println!("  {}  {line}", at_min(*t)); } if self.timeline.len() > max { println!("  ... {} more lines", self.timeline.len() - max); } }
}

/// Count, from the script's own record, the deeds one cause line claims. Independent of the ledger.
pub fn truth_count(run: &Run, tpls: &[&LawTemplate], line: &CauseLine, from: u64, to: u64) -> u32 {
    let reg = &run.w.reg;
    let villager = s("villager");
    run.truth.iter().filter(|t| t.tick >= from && t.tick <= to && t.verb == line.verb && t.folk == (line.actor == Actor::Folk)).filter(|t| {
        if line.what.key.is_some() { return t.what == line.what; }
        // An unbound template counts every deed its feed selector accepts.
        let kind = match t.what.kind { ThingKind::Block => Kinds::BLOCK, ThingKind::Item => Kinds::ITEM, ThingKind::Creature => if t.what.key == villager { Kinds::VILLAGER } else { Kinds::CREATURE }, ThingKind::Spell => Kinds::SPELL, ThingKind::Building => Kinds::ANY };
        let (tags, props): (&[Sym], Props) = if t.what.key.is_some() && reg.exists(t.what) { (reg.tags(t.what), reg.props(t.what)) } else { (&[], Props::EMPTY) };
        tpls.iter().flat_map(|t| t.feeds.iter()).any(|f| matches!(&f.src, FeedSrc::Deed(v) if *v == line.verb) && { let mut sel = f.sel.clone(); if sel.id == s(BIND) { sel.id = Sym::NONE; } sel.matches(kind, t.what.key, tags, &props) })
    }).map(|t| t.n).sum()
}

/// CPU time of this thread in nanoseconds: other programs on the Mac do not count.
pub fn cpu_ns() -> u64 {
    #[repr(C)] struct Ts { sec: i64, nsec: i64 }
    unsafe extern "C" { fn clock_gettime(id: i32, ts: *mut Ts) -> i32; }
    let mut t = Ts { sec: 0, nsec: 0 };
    // CLOCK_THREAD_CPUTIME_ID is 16 on macOS
    unsafe { clock_gettime(16, &mut t) }; t.sec as u64 * 1_000_000_000 + t.nsec as u64
}
