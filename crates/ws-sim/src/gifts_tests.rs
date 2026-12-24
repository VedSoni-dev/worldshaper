//! Gift tests, and the eight playstyles played for thirty hours each (`playstyles_reach_gifts_on_time`; run it
//! with `--nocapture` to print the table that docs/build/gifts.md quotes).
use super::state::{data, Fact, GiftState, Need, HOUR, MINUTE};
use super::*;
use crate::world::World;
use glam::Vec3;

fn k(s: &str) -> Sym { Sym::new(s) }
fn reg() -> &'static Registry { &ws_content::content().registry }
fn at(x: i32, z: i32) -> BlockPos { BlockPos::new(x, 120, z) }
const STONES: (i32, i32) = (70, -110);
const OAK: (i32, i32) = (16, -114);
const VILLAGE: (i32, i32) = (0, -78);

/// The least a thinking crate can see of a world.
struct Mock { tick: u64, set: WorldSettings, laws: Vec<Law>, ents: Vec<EntityInfo>, weather: WeatherKind }
impl Mock { fn new() -> Mock { Mock { tick: 1, set: WorldSettings::default(), laws: vec![], ents: vec![], weather: WeatherKind::Clear } } }
impl WorldRead for Mock {
    fn tick(&self) -> u64 { self.tick } fn seed(&self) -> u64 { 1 } fn settings(&self) -> &WorldSettings { &self.set } fn registry(&self) -> &Registry { reg() }
    fn cell(&self, _: BlockPos) -> Cell { Cell::AIR } fn loaded(&self, _: BlockPos) -> bool { true } fn light(&self, _: BlockPos) -> u8 { 15 }
    fn surface_y(&self, _: i32, _: i32) -> Option<i32> { Some(120) } fn biome(&self, _: i32, _: i32) -> Sym { k("home_valley") }
    fn near(&self, p: Vec3, r: f32, max: usize, out: &mut Vec<EntityInfo>) { out.clear(); out.extend(self.ents.iter().filter(|e| e.pos.distance(p) <= r).take(max).copied()); }
    fn entity(&self, id: EntityId) -> Option<EntityInfo> { self.ents.iter().find(|e| e.id == id).copied() }
    fn time_of_day(&self) -> f32 { 0.1 } fn weather(&self) -> WeatherKind { self.weather } fn laws(&self) -> &[Law] { &self.laws } fn dial(&self, _: Dial) -> u32 { 100 }
    fn bases(&self) -> &[(BlockPos, u16, u32)] { &[] } fn count_species(&self, _: Sym) -> u32 { 0 }
}
fn ev(pos: BlockPos, actor: EntityId, kind: EventKind) -> Event { Event { tick: 1, pos, actor, kind } }
fn ent(id: u32, kind: Kinds, species: &str, pos: Vec3, hp: u8) -> EntityInfo { EntityInfo { id: EntityId(id), kind, species: k(species), pos, hp_pct: hp, hunger_pct: 100, goal: GoalKind::Idle, target: EntityId::NONE, props: Props::EMPTY, flags: 0, owner: EntityId::NONE } }

#[test]
fn the_data_is_whole() {
    let d = data(); assert!(d.errors.is_empty(), "{}", d.errors.join("\n"));
    assert!(d.paths.len() >= 54 && d.counters.len() >= 30 && d.wonders.len() >= 20 && d.behaviours.len() >= 10);
    // every fact a counter or a Wonder line listens for is one the code can raise
    let facts = ["met", "got", "broke", "placed", "felled", "ignited", "exploded", "hurt_by", "struck", "killed", "tamed", "fed", "spared", "died", "came_back", "slept", "ate", "crafted", "harvested", "planted", "moved", "found", "found_built", "entered", "said", "claimed", "spread", "crowd_believes", "village_believes", "gave", "helped", "gave_magic", "traded", "got_magic", "stole", "rang", "created", "fused", "imagined", "cast", "cast_clean", "saw_cast", "miscast", "survived_miscast", "omen", "law_born", "law_mine", "belief_law", "law_changed", "phase", "dawn_high", "storm_out", "weather", "season", "base", "recorded"];
    for c in &d.counters { assert!(facts.contains(&c.fact.as_str()), "counter {} listens for unknown fact {}", c.key, c.fact); }
    for w in &d.wonders { assert!(facts.contains(&w.fact.as_str()), "Wonder line listens for unknown fact {}", w.fact); }
    // every cousin word is a verb the lexicon knows, and every list ends in something always known
    let lx = ws_create::lexicon::lexicon();
    for b in &d.behaviours { assert!(!b.cousins.is_empty());
        for c in &b.cousins { assert!(lx.exact(c).or_else(|| lx.find(c).map(|h| lx.get(h.ix))).is_some_and(|e| e.act.is_some()), "behaviour {:?}: \"{c}\" is not a doing word", b.act); }
        let last = lx.exact(b.cousins.last().unwrap()).or_else(|| lx.find(b.cousins.last().unwrap()).map(|h| lx.get(h.ix))).and_then(|e| e.act).unwrap();
        assert!(d.behaviour(last).is_none(), "behaviour {:?} has no cousin that is always known", b.act); }
    // every place and thing a counter names exists
    for c in &d.counters { if c.subject.is_some() && matches!(c.fact.as_str(), "got" | "fed" | "tamed") { assert!(reg().exists(Thing::item(c.subject)) || reg().exists(Thing::creature(c.subject)), "counter {} names unknown {}", c.key, c.subject); } }
}

#[test]
fn events_become_facts_and_a_gift_arrives_as_a_scene() {
    let d = data(); let mut w = Mock::new(); let mut g = GiftState::default(); let stones = at(STONES.0, STONES.1);
    w.ents.push(ent(7, Kinds::VILLAGER, "", Vec3::new(72.0, 120.0, -108.0), 100));
    g.observe(&ev(stones, EntityId::PLAYER, EventKind::Landmark { key: k("stones") }), &w, stones, d);
    g.observe(&ev(stones, EntityId::NONE, EventKind::DayPhase(Phase::Midnight)), &w, stones, d);
    g.observe(&ev(at(0, 0), EntityId::NONE, EventKind::DayPhase(Phase::Midnight)), &w, at(0, 0), d);
    assert_eq!(g.count(k("midnights_at_count")), 1, "only the midnight kept among the stones counts");
    assert!(g.wonder >= 1, "finding a place is a first");
    // too early: the first gift never comes before the pace allows
    g.played = 10 * MINUTE; assert!(g.advance(1, d).is_none());
    g.played = 19 * MINUTE; let grant = g.advance(2, d).expect("Joining arrives");
    assert_eq!((grant.gift, grant.level, g.level(Gift::Joining)), (Gift::Joining, 1, 1));
    let mut near = Vec::new(); w.near(stones.center(), 14.0, 12, &mut near); let mut ops = Vec::new();
    scene(grant, &w, stones.center(), &near, &mut ops);
    assert!(ops.iter().any(|o| matches!(o, Op::Record(h) if h.title == "The Count woke" && h.kind == EntryKind::Miracle)), "enters the history book");
    assert!(ops.iter().any(|o| matches!(o, Op::Emit(e) if matches!(e.kind, EventKind::GiftEarned { gift: Gift::Joining, level: 1, .. }))));
    assert!(ops.iter().any(|o| matches!(o, Op::Speech { who, .. } if who.0 == 7)), "a villager who is near says something");
    assert!(ops.iter().any(|o| matches!(o, Op::Toast { .. })) && ops.iter().any(|o| matches!(o, Op::Ripple { .. })));
    // the next one has to wait for the gap, however ready it is
    for i in 0..3 { g.observe(&ev(stones, EntityId(50 + i), EventKind::Cast { spell: k("spark"), clean: true }), &w, stones, d); }
    assert_eq!(g.count(k("casts_seen")), 3);
    g.played = 25 * MINUTE; assert!(g.advance(3, d).is_none(), "two scenes never stack");
    g.played = 32 * MINUTE; assert_eq!(g.advance(4, d).map(|x| x.gift), Some(Gift::Spellcraft));
    for _ in 0..40 { let line = g.gossip_line(5 * MINUTE, d); if let Some(l) = line { assert!(!l.is_empty()); } }
}

#[test]
fn mercy_storms_and_beliefs_are_noticed() {
    let d = data(); let mut w = Mock::new(); let mut g = GiftState::default(); let here = at(0, 0);
    // a giant brought low and then left alone
    let giant = reg().species.iter().find(|s| s.tags.contains(&k("giant"))).expect("a giant exists").key;
    w.ents.push(ent(9, Kinds::CREATURE, giant.as_str(), Vec3::new(3.0, 120.0, 0.0), 30));
    g.observe(&ev(here, EntityId::PLAYER, EventKind::Hurt { who: EntityId(9), species: giant, amount: 50, kind: DamageKind::Pierce }), &w, here, d);
    g.sample(&w, here.center(), &[], d); assert_eq!(g.count(k("giants_spared")), 0, "not yet: it is still in front of you");
    w.tick = 2000; g.sample(&w, here.center(), &[], d);
    assert_eq!(g.count(k("giants_spared")), 1); assert!(g.met.contains(&Thing::creature(giant)));
    // killing one is not mercy
    g.observe(&ev(here, EntityId::PLAYER, EventKind::Hurt { who: EntityId(9), species: giant, amount: 50, kind: DamageKind::Pierce }), &w, here, d);
    g.observe(&ev(here, EntityId::PLAYER, EventKind::Killed { who: EntityId(9), species: giant }), &w, here, d);
    w.tick = 5000; g.sample(&w, here.center(), &[], d); assert_eq!(g.count(k("giants_spared")), 1);
    // a storm stood through outdoors
    g.observe(&ev(here, EntityId::NONE, EventKind::WeatherStarted(WeatherKind::Storm)), &w, here, d); w.weather = WeatherKind::Storm;
    for _ in 0..40 { g.sample(&w, here.center(), &[], d); }
    g.observe(&ev(here, EntityId::NONE, EventKind::WeatherStarted(WeatherKind::Clear)), &w, here, d);
    assert_eq!(g.count(k("storms_out")), 1);
    // ...and one sat out in a cellar
    w.weather = WeatherKind::Storm; g.observe(&ev(here, EntityId::NONE, EventKind::WeatherStarted(WeatherKind::Storm)), &w, here, d);
    for _ in 0..40 { g.sample(&w, Vec3::new(0.5, 60.0, 0.5), &[], d); }
    g.observe(&ev(here, EntityId::NONE, EventKind::WeatherStarted(WeatherKind::Rain)), &w, here, d);
    assert_eq!(g.count(k("storms_out")), 1);
    // a belief the player started, spreading and becoming law
    g.observe(&ev(here, EntityId::PLAYER, EventKind::ClaimMade { topic: k("wolf"), text: "wolves are sacred".into(), believed: 60 }), &w, here, d);
    g.observe(&ev(here, EntityId(7), EventKind::ConvictionSpread { topic: k("wolf"), text: String::new(), holders: 7, of: 12 }), &w, here, d);
    g.observe(&ev(here, EntityId(7), EventKind::ConvictionSpread { topic: k("fenhen"), text: String::new(), holders: 12, of: 12 }), &w, here, d);
    assert_eq!((g.count(k("beliefs_spread")), g.count(k("crowd_believes")), g.count(k("village_believes"))), (1, 1, 0), "someone else's belief is not yours");
    w.laws.push(Law { id: LawId(4), key: k("wolf_sacred"), cause: Cause { kind: CauseKind::Belief, ..Default::default() }, ..Default::default() });
    g.observe(&ev(here, EntityId::NONE, EventKind::LawBorn { law: LawId(4), key: k("wolf_sacred") }), &w, here, d);
    assert_eq!((g.count(k("belief_laws")), g.count(k("laws_seen"))), (1, 1));
}

#[test]
fn wonder_comes_from_firsts_and_cannot_be_farmed() {
    let d = data(); let w = Mock::new(); let mut g = GiftState::default(); let here = at(0, 0);
    let deeds = |g: &mut GiftState| {
        for b in ["stone", "loam", "sand", "paleleaf_log"] { g.observe(&ev(here, EntityId::PLAYER, EventKind::BlockBroken { block: k(b) }), &w, here, d); }
        g.observe(&ev(here, EntityId::PLAYER, EventKind::BiomeEntered { biome: k("fen") }), &w, here, d);
        g.observe(&ev(here, EntityId::PLAYER, EventKind::Tamed { who: EntityId(5), species: k("fenhen") }), &w, here, d);
        g.observe(&ev(here, EntityId::PLAYER, EventKind::Crafted { thing: Thing::item(k("stick")), count: 4 }), &w, here, d);
        g.observe(&ev(here, EntityId::PLAYER, EventKind::Slept), &w, here, d);
        g.observe(&ev(here, EntityId::PLAYER, EventKind::Respawned), &w, here, d);
    };
    deeds(&mut g); let once = g.earned_tenths; assert!(once >= 60, "firsts pay: {once} tenths");
    for _ in 0..1000 { deeds(&mut g); }
    assert_eq!(g.earned_tenths, once, "the thousandth time pays nothing");
    // making new things is a first too, but always costs more Wonder than it gives back
    let per_new = d.wonders.iter().filter(|x| matches!(x.fact.as_str(), "created" | "fused" | "imagined")).map(|x| x.tenths as u32).sum::<u32>();
    assert!(per_new < worth::FEE_FUSE as u32 * 10, "a new creation pays {per_new} tenths and costs at least {} Wonder", worth::FEE_FUSE);
    // nothing the player made themselves counts as met for Wonder or for the count of kinds
    let mut r = reg().clone(); r.insert(Creation::Item(ItemDef { key: k("my_thing"), name: "My thing".into(), origin: Origin::Player { parents: vec![], words: String::new() }, ..Default::default() }), true); r.rebuild(&[]);
    let (before, kinds) = (g.earned_tenths, g.count(k("kinds_seen")));
    assert!(g.meet(Thing::item(k("my_thing")), here, &r, d, 100)); assert_eq!((g.earned_tenths, g.count(k("kinds_seen"))), (before, kinds));
    // spending and refunds
    let have = g.wonder; assert!(!g.spend(have + 1) && g.wonder == have && g.spend(2) && g.wonder == have - 2); g.refund(2); assert_eq!(g.wonder, have);
    // the state survives a save
    let bytes = postcard::to_allocvec(&g).unwrap(); let back: GiftState = postcard::from_bytes(&bytes).unwrap();
    assert_eq!(postcard::to_allocvec(&back).unwrap(), bytes);
}

#[test]
fn unmet_words_are_heard_as_their_closest_known_cousin() {
    let d = data(); let r = reg(); let mut g = GiftState::default(); let here = at(0, 0);
    for b in ["stone", "loam", "sand", "paleleaf_log", "clearpane", "meadow_turf", "water"] { g.meet(Thing::block(k(b)), here, r, d, 100); }
    for c in ["fenhen", "woolback"] { g.meet(Thing::creature(k(c)), here, r, d, 100); }
    let (heard, notes) = words::hear("a keening sword", &g, r, d);
    println!("{heard:?} {notes:?}");
    assert!(notes.len() == 1 && notes[0].starts_with("You have never seen keening. The world guesses: "), "{notes:?}");
    assert!(!heard.contains("keening") && heard.contains("sword"), "shapes are always understood: {heard}");
    let (heard, notes) = words::hear("a wolf that explodes", &g, r, d);
    println!("{heard:?} {notes:?}");
    assert!(notes.iter().any(|n| n.starts_with("You have never seen wolf.")) && notes.iter().any(|n| n.contains("anything explode")) && !heard.contains("explod") && !heard.contains("wolf"), "{heard} {notes:?}");
    // what is known is heard as typed, capitals and all
    assert_eq!(words::hear("A Stone called Bob", &g, r, d), ("A Stone called Bob".to_string(), vec![]));
    // exploring grows the vocabulary
    g.meet(Thing::item(k("keening")), here, r, d, 100); g.meet(Thing::creature(k("wolf")), here, r, d, 100);
    g.fact(Fact::new(k("exploded"), here), r, d, 100);
    assert!(words::hear("a keening sword", &g, r, d).1.is_empty());
    assert!(words::hear("a wolf that explodes", &g, r, d).1.is_empty());
    // what was heard still makes something
    let mut fresh = GiftState::default(); fresh.met = g.met.iter().copied().filter(|t| t.key != k("wolf")).collect();
    let (heard, _) = words::hear("a diamond wolf that freezes water", &fresh, r, d);
    assert!(ws_create::describe(&heard, r).is_ok(), "{heard}");
}

#[test]
fn a_lost_gift_returns_only_by_another_way() {
    let d = data(); let w = Mock::new(); let mut g = GiftState::default(); let stones = at(STONES.0, STONES.1);
    g.observe(&ev(stones, EntityId::PLAYER, EventKind::Landmark { key: k("stones") }), &w, stones, d);
    g.observe(&ev(stones, EntityId::NONE, EventKind::DayPhase(Phase::Midnight)), &w, stones, d);
    g.played = HOUR; assert!(g.advance(1, d).is_some());
    // a bargain, a law or a villager takes it through the Recorded channel
    g.observe(&ev(stones, EntityId::NONE, EventKind::Recorded { kind: k("gift.lose.joining") }), &w, stones, d);
    assert_eq!(g.level(Gift::Joining), 0);
    g.played = 3 * HOUR; assert!(g.advance(2, d).is_none(), "the same midnight does not buy it twice");
    g.observe(&ev(stones, EntityId::PLAYER, EventKind::Hurt { who: EntityId::PLAYER, species: Sym::NONE, amount: 5, kind: DamageKind::Shock }), &w, stones, d);
    assert_eq!(g.count(k("struck")), 0, "a shock in fair weather is not lightning");
    g.observe(&ev(stones, EntityId::NONE, EventKind::WeatherStarted(WeatherKind::Storm)), &w, stones, d);
    g.observe(&ev(stones, EntityId::PLAYER, EventKind::Hurt { who: EntityId::PLAYER, species: Sym::NONE, amount: 5, kind: DamageKind::Shock }), &w, stones, d);
    assert_eq!(g.advance(3, d).map(|x| (x.gift, d.paths[x.path].key)), Some((Gift::Joining, k("joining_struck"))));
    // a law in force can sit on a gift without taking it
    let mut w = w; w.laws.push(Law { id: LawId(1), key: k("hush"), tags: vec![k("dim_joining")], ..Default::default() });
    g.sample(&w, stones.center(), &[], d); assert_eq!((g.level(Gift::Joining), g.levels[Gift::Joining as usize]), (0, 1));
    w.laws[0].status = LawStatus::Reverted; g.sample(&w, stones.center(), &[], d); assert_eq!(g.level(Gift::Joining), 1);
}

// ---------------------------------------------------------------- the real World: modes and the powers option

fn world(mode: GameMode, powers: Powers) -> World { World::new(WorldSettings { mode, powers, villager_count: 0, creature_pct: 0, ai_enabled: false, ..Default::default() }, &PlayerProfile::default()) }
fn power_commands() -> Vec<Command> {
    vec![Command::Fuse { a: 0, b: 1, binder: 255 }, Command::Describe { words: "a glowing stone".into() }, Command::Cast { spell: k("spark") }, Command::LearnSpell { spell: SpellDef::default() },
        Command::PlaceBuilding { key: k("wren_cottage"), at: BlockPos::default(), turn: 0 }, Command::SetFly(true), Command::SetWeather(WeatherKind::Storm), Command::SetWeather(WeatherKind::Cloudy), Command::SetTime(100), Command::WriteLaw { words: "nothing dies here".into() }]
}

#[test]
fn creative_is_free_of_every_limit() {
    let mut w = world(GameMode::Creative, Powers::None);
    for &g in Gift::ALL { assert!(may(&w, g, 3)); }
    for c in power_commands() { assert_eq!(allow(&w, &c), Ok(()), "{c:?}"); }
    assert_eq!(allow(&w, &Command::CreativeGive { thing: Thing::item(k("keening")), count: 64 }), Ok(()));
    assert!(views(&w).is_empty() && wonder(&w) == 0, "no unlock UI at all");
    assert_eq!(hear(&w, "a keening dragon that explodes"), ("a keening dragon that explodes".to_string(), vec![]));
    let reg = w.reg.clone(); let mut made = ws_create::describe("a diamond sword", &reg).unwrap(); let asked = made.creation.clone();
    assert_eq!(settle(&mut w, &mut made, false, &[]), Ok(1)); assert_eq!(made.creation, asked, "exactly what was asked, for nothing");
    assert_eq!(offer(&mut w, &asked, &[]), Ok(())); assert_eq!(price(&w, &asked, false, &[]).unwrap().wonder, 0);
    assert!(spend(&mut w, 500) && write_law(&mut w).is_ok() && raise(&mut w, k("wren_cottage")).is_ok() && cast_price(&w, &SpellDef { power: 100, ..Default::default() }) == Ok(0));
    assert_eq!(transmute(&w, Thing::block(k("loam")), Thing::block(k("harrow_ore"))).0, Thing::block(k("harrow_ore")));
    assert_eq!(w.gifts.wonder, 0, "nothing was taken because nothing is owed");
}

#[test]
fn survival_starts_with_hands_and_the_powers_option_decides_the_rest() {
    // Earned: nothing at first, every power command refused with a way toward it
    let mut w = world(GameMode::Survival, Powers::Earned);
    for &g in Gift::ALL { assert_eq!(level(&w, g), 0); }
    for c in power_commands() { let e = allow(&w, &c).expect_err("refused"); assert!(e.len() > 20, "{c:?}: {e}"); }
    assert!(allow(&w, &Command::CreativeGive { thing: Thing::item(k("keening")), count: 1 }).is_err());
    for c in [Command::Attack, Command::Use, Command::Craft { recipe: k("plank"), count: 1, material: 255 }, Command::Eat { slot: 0 }, Command::Sleep { at: BlockPos::default() }, Command::SetFly(false), Command::Say { to: EntityId::NONE, words: "hello".into() }] { assert_eq!(allow(&w, &c), Ok(()), "hands and crafting are never gated: {c:?}"); }
    println!("{}", hint(&w, Gift::Joining, 1)); assert!(hint(&w, Gift::Joining, 1).contains("standing stones"));
    assert_eq!(views(&w).len(), 9);
    // a gift earned opens exactly its commands, level by level
    w.gifts.levels[Gift::Weathering as usize] = 1;
    assert!(allow(&w, &Command::SetWeather(WeatherKind::Cloudy)).is_ok() && allow(&w, &Command::SetWeather(WeatherKind::Storm)).is_err() && allow(&w, &Command::SetTime(100)).is_err());
    w.gifts.levels[Gift::Weathering as usize] = 3;
    assert!(allow(&w, &Command::SetWeather(WeatherKind::Storm)).is_ok());
    let day = w.settings.ticks_per_day() as u32; let now = w.time.clock;
    assert!(allow(&w, &Command::SetTime((now + day / 10) % day)).is_ok() && allow(&w, &Command::SetTime((now + day / 2) % day)).is_err(), "the sun is hurried a little, not ordered about");
    // writing a law: the gift, then Wonder, then a rest of many days
    w.gifts.levels[Gift::Lawspeaking as usize] = 3;
    assert!(write_law(&mut w).unwrap_err().contains("Wonder"));
    w.gifts.wonder = 40; assert_eq!(write_law(&mut w), Ok(())); assert_eq!(w.gifts.wonder, 40 - LAW_WONDER);
    w.tick += 100; assert!(write_law(&mut w).unwrap_err().contains("day"));
    w.tick += LAW_REST; assert_eq!(allow(&w, &Command::WriteLaw { words: "x".into() }), Ok(()));
    // raising takes the blocks
    w.gifts.levels[Gift::Raising as usize] = 1;
    let e = raise(&mut w, k("wren_well")).unwrap_err(); println!("{e}"); assert!(e.contains("not from nothing"));
    let reg = w.reg.clone(); let bill = worth::bill(reg.structure(k("wren_well")).unwrap(), &reg);
    for (t, n) in &bill { let mut left = *n; while left > 0 { let k = left.min(99) as u16; assert_eq!(w.inv.add(&reg, ItemStack::new(*t, k)), 0, "the pack holds the bill"); left -= k as u32; } }
    assert_eq!(raise(&mut w, k("wren_well")), Ok(())); for (t, _) in &bill { assert_eq!(w.inv.count(*t), 0); }
    // making: the offering decides. A stick and a little Wonder buy a lesser thing, and the page says why
    w.gifts.wonder = 3; w.inv.slots[0] = ItemStack::new(Thing::item(k("stick")), 5); w.player.selected = 0;
    let mut made = ws_create::describe("a diamond sword", &reg).unwrap(); let asked = made.creation.clone();
    assert!(offer(&mut w, &asked, &[]).is_err() && w.gifts.wonder == 3, "all or nothing takes nothing when it refuses");
    let n = settle(&mut w, &mut made, false, &[]).unwrap();
    assert!(n == 1 && made.creation != asked && w.gifts.wonder < 3 && w.inv.slots[0].count < 5 && made.notes.iter().any(|x| x.contains("more Wonder")), "{:?}", made.notes);
    assert!(enrich_cap(&w, &made.creation, &mut asked.clone()), "an AI cannot give back what the offering did not buy");
    // None: no powers, ever, and the line says so. Given: everything from the start, the one rule still holds
    let mut none = world(GameMode::Peaceful, Powers::None); none.gifts.levels = [3; 9];
    assert!(allow(&none, &Command::Cast { spell: k("spark") }).unwrap_err().contains("without gifts") && views(&none).is_empty());
    let mut given = world(GameMode::Survival, Powers::Given);
    for &g in Gift::ALL { assert_eq!(level(&given, g), 3); }
    for c in power_commands() { if !matches!(c, Command::WriteLaw { .. } | Command::SetTime(_)) { assert_eq!(allow(&given, &c), Ok(()), "{c:?}"); } }
    let mut made = ws_create::describe("a diamond sword", &reg).unwrap();
    assert!(settle(&mut given, &mut made, false, &[]).is_err(), "gifts given, Wonder still earned");
}

#[test]
fn the_world_itself_feeds_the_gifts() {
    let mut w = World::new(WorldSettings { ai_enabled: false, ..Default::default() }, &PlayerProfile::default());
    let mut c = Vec::new();
    for _ in 0..1200 { while !w.ready() { w.pump_sync(); } crate::script::scripted(&w, &mut c); w.advance(&c); }
    let g = &w.gifts;
    println!("after a scripted minute: {} things met, {} Wonder ({} tenths), counters {:?}", g.met.len(), g.wonder, g.earned_tenths, g.counts);
    assert_eq!(g.played, 1200); assert!(g.met.len() >= 5 && g.earned_tenths > 0 && g.count(k("kinds_seen")) >= 5, "looking around is enough to start");
    assert!(g.levels.iter().all(|l| *l == 0), "nothing is granted in the first minute");
    assert_eq!(views(&w).len(), 9); assert!(views(&w).iter().all(|v| v.level == 0 && !v.hint.is_empty()));
}

// ---------------------------------------------------------------- eight playstyles, thirty hours

/// What one kind of player does in an hour, as plain rates. A model of play, not a recording of it.
#[derive(Clone, Copy, Default)]
struct Style {
    name: &'static str,
    /// new kinds of block and item met in the first hour (falls off as the world gets familiar), new creature kinds likewise
    kinds: f32, creatures: f32, biomes: f32, places: f32, ruins: f32, recipes: f32,
    village_blocks: f32, ruin_blocks: f32, /** hours to finish a house of 150 blocks; the first of 600 */ house_h: f32, great_h: f32,
    tames: f32, feeds: f32, giants: f32, spares: f32, /** beaten predators let go, per hour */ mercy: f32, sky_kill_h: f32, skyray_feed_h: f32, skyray_tame_h: f32, dawns: f32, falls: f32,
    /** share of storms stood through outdoors */ storms: f32, heart_h: [f32; 2],
    casts_seen: f32, magic_got_h: f32, magic_given: f32, casts: f32, miscasts: f32,
    spread: f32, crowd: f32, village: f32, belief_laws: f32, helped: f32, laws_mine: f32, law_changes: f32,
    fusions: f32, imaginings: f32, /** minute of the first midnight kept at The Count, then one every this many hours */ count_min: f32, count_every_h: f32, oak_min: f32,
}
const STORMS_PER_HOUR: f32 = 0.6;
const LAWS_PER_HOUR: f32 = 1.4;
fn styles() -> [Style; 8] {
    let base = Style { kinds: 40.0, creatures: 5.0, biomes: 0.3, places: 1.0, recipes: 6.0, falls: 0.3, storms: 0.3, helped: 0.3, laws_mine: 0.25, law_changes: 0.15, fusions: 1.5, imaginings: 1.0, ..Default::default() };
    [
        // The valley puts three wonders within two minutes' walk of the waking knoll: the Founder's Oak, The Count and the magician's hut.
        // Whoever reads the hints in the book tries one of them on the first or second night (minute 15 to 50).
        Style { name: "explorer", kinds: 70.0, creatures: 9.0, biomes: 0.9, places: 3.0, ruins: 0.45, ruin_blocks: 14.0, giants: 0.25, dawns: 0.2, falls: 0.8, storms: 0.5, count_min: 35.0, count_every_h: 9.0, oak_min: 55.0, ..base },
        Style { name: "builder", recipes: 12.0, village_blocks: 130.0, house_h: 2.5, great_h: 14.0, helped: 0.8, laws_mine: 0.7, law_changes: 0.25, oak_min: 50.0, ..base },
        Style { name: "farmer", creatures: 7.0, tames: 1.6, feeds: 6.0, skyray_feed_h: 4.0, skyray_tame_h: 9.0, dawns: 0.12, helped: 0.6, village_blocks: 12.0, oak_min: 30.0, ..base },
        Style { name: "fighter", creatures: 9.0, mercy: 6.0, giants: 0.5, spares: 0.22, sky_kill_h: 16.0, heart_h: [5.0, 19.0], falls: 1.2, storms: 0.45, tames: 0.25, biomes: 0.5, places: 1.6, ..base },
        Style { name: "mage", casts_seen: 5.0, magic_got_h: 3.5, magic_given: 0.5, casts: 26.0, miscasts: 0.4, fusions: 3.0, imaginings: 2.5, count_min: 75.0, count_every_h: 6.0, oak_min: 270.0, ..base },
        Style { name: "talker", spread: 0.9, crowd: 0.35, village: 0.12, belief_laws: 0.22, helped: 2.2, magic_given: 0.7, casts_seen: 5.0, laws_mine: 0.6, law_changes: 0.6, village_blocks: 8.0, ..base },
        Style { name: "miner", kinds: 55.0, recipes: 16.0, falls: 3.5, storms: 0.05, house_h: 6.0, fusions: 2.5, imaginings: 1.5, helped: 0.5, magic_got_h: 7.0, oak_min: 32.0, ..base },
        Style { name: "stormwalker", storms: 0.95, biomes: 0.6, places: 2.0, dawns: 0.3, falls: 0.6, creatures: 6.0, spread: 0.2, count_min: 35.0, count_every_h: 12.0, ..base },
    ]
}
struct Run { g: GiftState, acc: [f32; 44], blocks: Vec<Thing>, creatures: Vec<Sym>, giants: Vec<Sym>, sky: Sym, biomes: Vec<Sym>, ruins: Vec<Sym>, recipes: Vec<Thing>, next: [usize; 8], arrived: Vec<(Gift, u8, u32)> }
impl Run {
    fn new() -> Run {
        let r = reg(); let g = k("giant");
        let blocks: Vec<Thing> = r.blocks.iter().skip(1).filter(|d| d.key.is_some()).map(|d| Thing::block(d.key)).chain(r.items.iter().map(|d| Thing::item(d.key))).collect();
        let mut seen = std::collections::BTreeSet::new();
        Run { g: GiftState::default(), acc: [0.0; 44], blocks, creatures: r.species.iter().filter(|s| !s.tags.contains(&g)).map(|s| s.key).collect(), giants: r.species.iter().filter(|s| s.tags.contains(&g)).map(|s| s.key).collect(),
            sky: r.species.iter().find(|s| s.tags.contains(&k("sky")) && s.tags.contains(&g)).map(|s| s.key).unwrap_or(Sym::NONE), biomes: r.biomes.iter().map(|b| b.key).collect(),
            ruins: { let mut v: Vec<&StructureDef> = r.structures.iter().filter(|s| s.tags.contains(&k("ruin")) || s.tags.contains(&k("dungeon"))).collect(); v.sort_by_key(|s| !s.tags.contains(&k("ruin"))); v.iter().map(|s| s.key).collect() }, recipes: r.recipes.iter().map(|x| x.output.0).filter(|t| seen.insert(*t)).collect(), next: [0; 8], arrived: vec![] }
    }
    fn fact(&mut self, key: &str, f: Fact) { self.g.fact(Fact { key: k(key), ..f }, reg(), data(), 100); }
    /// How many whole times something with `per_hour` happens this minute.
    fn times(&mut self, slot: usize, per_hour: f32) -> u32 { self.acc[slot] += per_hour / 60.0; let n = self.acc[slot].floor(); self.acc[slot] -= n; n as u32 }
    fn once(&mut self, slot: usize, due: bool) -> bool { if due && self.acc[slot] == 0.0 { self.acc[slot] = 1.0; true } else { false } }
    fn minute(&mut self, s: &Style, m: u32) {
        let h = m as f32 / 60.0; let here = at(400 + m as i32, 400); let d = data(); let r = reg();
        let (village, stones, oak) = (at(VILLAGE.0, VILLAGE.1), at(STONES.0, STONES.1), at(OAK.0, OAK.1));
        if m == 0 { for (key, p) in [("village", village), ("knoll", at(0, 0))] { self.fact("found", Fact::new(Sym::NONE, p).about(k(key))); self.g.places.insert(k(key), p); } self.fact("entered", Fact::new(Sym::NONE, here).about(k("home_valley"))); }
        for _ in 0..self.times(0, s.kinds / (1.0 + h / 3.0)) { if let Some(t) = self.blocks.get(self.next[0] * 7 % self.blocks.len().max(1)).copied() { self.next[0] += 1; self.g.meet(t, here, r, d, 100); } }
        for _ in 0..self.times(1, s.creatures / (1.0 + h / 5.0)) { if let Some(c) = self.creatures.get(self.next[1]).copied() { self.next[1] += 1; self.g.meet(Thing::creature(c), here, r, d, 100); } }
        for _ in 0..self.times(2, s.biomes) { if let Some(b) = self.biomes.get(self.next[2] + 1).copied() { self.next[2] += 1; self.fact("entered", Fact::new(Sym::NONE, here).about(b)); } }
        for _ in 0..self.times(3, s.places) { if self.next[3] < 60 { self.next[3] += 1; self.fact("found", Fact::new(Sym::NONE, here).about(Sym::new(&format!("place{}", self.next[3])))); } }
        for _ in 0..self.times(4, s.ruins) { if let Some(key) = self.ruins.get(self.next[4]).copied() { let p = at(2000 + 400 * self.next[4] as i32, 0); self.next[4] += 1; self.g.places.insert(key, p); self.fact("found", Fact::new(Sym::NONE, p).about(key)); self.fact("found_built", Fact::new(Sym::NONE, p).thing(Thing { kind: ThingKind::Building, key })); } }
        for _ in 0..self.times(5, s.recipes / (1.0 + h / 8.0)) { if let Some(t) = self.recipes.get(self.next[5]).copied() { self.next[5] += 1; self.g.meet(t, here, r, d, 100); self.fact("crafted", Fact::new(Sym::NONE, here).thing(t)); } }
        for _ in 0..self.times(6, s.village_blocks) { self.fact("placed", Fact::new(Sym::NONE, village).thing(Thing::block(k("plank")))); }
        if self.next[4] > 0 { let p = at(2000, 0); for _ in 0..self.times(7, s.ruin_blocks) { self.fact("placed", Fact::new(Sym::NONE, p).thing(Thing::block(k("stonework")))); } }
        if s.house_h > 0.0 { for _ in 0..self.times(8, 1.0 / s.house_h) { self.fact("base", Fact::new(Sym::NONE, here).size(160)); } }
        if s.great_h > 0.0 && self.once(9, h >= s.great_h) { self.fact("base", Fact::new(Sym::NONE, here).size(640)); }
        for _ in 0..self.times(10, s.tames / (1.0 + h / 10.0)) { if let Some(c) = self.creatures.get(self.next[6]).copied() { self.next[6] += 1; self.g.meet(Thing::creature(c), here, r, d, 100); self.fact("tamed", Fact::new(Sym::NONE, here).thing(Thing::creature(c))); } }
        for _ in 0..self.times(11, s.feeds) { self.fact("fed", Fact::new(Sym::NONE, here).thing(Thing::creature(k("fenhen")))); }
        for _ in 0..self.times(12, s.giants) { if let Some(c) = self.giants.get(self.next[7]).copied() { self.next[7] += 1; self.g.meet(Thing::creature(c), here, r, d, 100); } }
        for _ in 0..self.times(13, s.spares) { if let Some(c) = self.giants.get(self.next[7].saturating_sub(1)).copied() { self.fact("spared", Fact::new(Sym::NONE, here).thing(Thing::creature(c))); } }
        for _ in 0..self.times(40, s.mercy / (1.0 + h)) { self.g.meet(Thing::creature(k("wolf")), here, r, d, 100); self.fact("spared", Fact::new(Sym::NONE, here).thing(Thing::creature(k("wolf")))); }
        if s.sky_kill_h > 0.0 && self.once(14, h >= s.sky_kill_h) { let c = self.sky; self.fact("killed", Fact::new(Sym::NONE, here).thing(Thing::creature(c))); }
        if s.skyray_feed_h > 0.0 && h >= s.skyray_feed_h { for _ in 0..self.times(15, 1.0) { self.g.meet(Thing::creature(k("skyray")), here, r, d, 100); self.fact("fed", Fact::new(Sym::NONE, here).thing(Thing::creature(k("skyray")))); } }
        if s.skyray_tame_h > 0.0 && self.once(16, h >= s.skyray_tame_h) { self.fact("tamed", Fact::new(Sym::NONE, here).thing(Thing::creature(k("skyray")))); }
        if h >= 1.5 { for _ in 0..self.times(17, s.dawns) { self.fact("dawn_high", Fact::new(Sym::NONE, here).size(180)); } }
        for _ in 0..self.times(18, s.falls) { self.fact("hurt_by", Fact::new(Sym::NONE, here).about(k("fall"))); }
        for _ in 0..self.times(19, STORMS_PER_HOUR * s.storms) { self.fact("storm_out", Fact::new(Sym::NONE, here)); self.fact("weather", Fact::new(Sym::NONE, here).about(k("storm"))); }
        for (i, hh) in s.heart_h.iter().enumerate() { if *hh > 0.0 && self.once(20 + i, h >= *hh) { self.fact("got", Fact::new(Sym::NONE, here).thing(Thing::item(k(if i == 0 { "thunderhoof_horn" } else { "storm_pinion" })))); } }
        for _ in 0..self.times(22, s.casts_seen) { self.fact("saw_cast", Fact::new(Sym::NONE, village).about(k("spark"))); }
        if s.magic_got_h > 0.0 { for _ in 0..self.times(23, if h >= s.magic_got_h { 0.5 } else { 0.0 }) { self.fact("got_magic", Fact::new(Sym::NONE, village).thing(Thing::item(k("focus_stone")))); } }
        for _ in 0..self.times(24, s.magic_given) { self.fact("gave_magic", Fact::new(Sym::NONE, village).thing(Thing::item(k("lumen_dust")))); }
        if self.g.level(Gift::Spellcraft) >= 1 { for _ in 0..self.times(25, s.casts) { self.fact("cast", Fact::new(Sym::NONE, here).about(k("spark"))); self.fact("cast_clean", Fact::new(Sym::NONE, here).about(k("spark"))); } for _ in 0..self.times(26, s.miscasts) { self.fact("survived_miscast", Fact::new(Sym::NONE, here)); } }
        for _ in 0..self.times(27, s.spread) { let t = Sym::new(&format!("topic{m}")); self.fact("spread", Fact::new(Sym::NONE, village).about(t)); }
        for _ in 0..self.times(28, s.crowd) { let t = Sym::new(&format!("crowd{m}")); self.fact("crowd_believes", Fact::new(Sym::NONE, village).about(t)); }
        for _ in 0..self.times(29, s.village) { let t = Sym::new(&format!("all{m}")); self.fact("village_believes", Fact::new(Sym::NONE, village).about(t)); }
        for _ in 0..self.times(30, s.belief_laws) { self.fact("belief_law", Fact::new(Sym::NONE, village).about(Sym::new(&format!("blaw{m}")))); }
        for _ in 0..self.times(31, s.helped / (1.0 + h / 12.0)) { let n = self.g.count(k("villagers_helped")); self.fact("helped", Fact::new(Sym::NONE, village).about(Sym::new(&format!("v{n}")))); }
        for _ in 0..self.times(32, LAWS_PER_HOUR) { self.fact("law_born", Fact::new(Sym::NONE, here).about(Sym::new(&format!("law{m}")))); }
        for _ in 0..self.times(33, s.laws_mine) { self.fact("law_mine", Fact::new(Sym::NONE, here).about(Sym::new(&format!("mine{m}")))); }
        for _ in 0..self.times(34, s.law_changes) { self.fact("law_changed", Fact::new(Sym::NONE, here)); }
        if self.g.level(Gift::Joining) >= 1 { for _ in 0..self.times(35, s.fusions) { let t = Thing::item(Sym::new(&format!("fused{m}"))); self.fact("fused", Fact::new(Sym::NONE, here).thing(t)); self.fact("created", Fact::new(Sym::NONE, here).thing(t)); self.g.spend(worth::FEE_FUSE); } }
        if self.g.level(Gift::Imagining) >= 1 { for _ in 0..self.times(36, s.imaginings) { let t = Thing::item(Sym::new(&format!("dreamt{m}"))); self.fact("imagined", Fact::new(Sym::NONE, here).thing(t)); self.fact("created", Fact::new(Sym::NONE, here).thing(t)); self.g.spend(worth::FEE_DESCRIBE + 2); } }
        if s.count_min > 0.0 && (self.once(37, m as f32 >= s.count_min) || (m as f32 > s.count_min && self.times(38, 1.0 / s.count_every_h.max(1.0)) > 0)) { self.g.places.insert(k("stones"), stones); self.fact("found", Fact::new(Sym::NONE, stones).about(k("stones"))); self.fact("phase", Fact::new(Sym::NONE, stones).about(k("midnight"))); }
        if s.oak_min > 0.0 && self.once(39, m as f32 >= s.oak_min) { self.g.places.insert(k("oak"), oak); self.fact("found", Fact::new(Sym::NONE, oak).about(k("oak"))); self.fact("slept", Fact::new(Sym::NONE, oak)); }
        if m % 120 == 60 { self.fact("season", Fact::new(Sym::NONE, here).about(Sym::new(&format!("s{}", m / 120 % 4)))); }
        self.g.played = (m as u64 + 1) * MINUTE;
        if let Some(grant) = self.g.advance(self.g.played, d) { self.arrived.push((grant.gift, grant.level, m + 1)); }
    }
}
fn short(g: Gift) -> &'static str { match g { Gift::Joining => "Jo", Gift::Imagining => "Im", Gift::Kinship => "Ki", Gift::Spellcraft => "Sp", Gift::Raising => "Ra", Gift::Lightness => "Li", Gift::Weathering => "We", Gift::Voice => "Vo", Gift::Lawspeaking => "La" } }
fn held(arrived: &[(Gift, u8, u32)], by_min: u32) -> [u8; 9] { let mut l = [0u8; 9]; for (g, lv, m) in arrived { if *m <= by_min { l[*g as usize] = *lv; } } l }
fn show(l: [u8; 9]) -> String { let s: Vec<String> = Gift::ALL.iter().filter(|g| l[**g as usize] > 0).map(|g| format!("{}{}", short(*g), l[*g as usize])).collect(); if s.is_empty() { "-".into() } else { s.join(" ") } }
fn clock(m: u32) -> String { format!("{}:{:02}", m / 60, m % 60) }

#[test]
fn playstyles_reach_gifts_on_time() {
    let mut rows = Vec::new();
    for s in styles() { let mut r = Run::new(); for m in 0..30 * 60 { r.minute(&s, m); } rows.push((s.name, r)); }
    println!("\n{:<12} {:>6} {:>7}  {:<14} {:<22} {:<30} {:<36} {:>7}", "style", "first", "third", "at 1 h", "at 5 h", "at 15 h", "at 30 h", "Wonder");
    for (name, r) in &rows {
        let first = r.arrived.first().map_or(0, |a| a.2);
        let third = (1..=1800).find(|m| held(&r.arrived, *m).iter().filter(|l| **l > 0).count() >= 3).unwrap_or(0);
        println!("{:<12} {:>6} {:>7}  {:<14} {:<22} {:<30} {:<36} {:>4}/{:<4}", name, clock(first), clock(third), show(held(&r.arrived, 60)), show(held(&r.arrived, 300)), show(held(&r.arrived, 900)), show(held(&r.arrived, 1800)), r.g.wonder, r.g.earned_tenths / 10);
    }
    println!("\nwhen each gift first arrives (h:mm), by style");
    print!("{:<12}", ""); for g in Gift::ALL { print!("{:>20}", g.label()); } println!();
    for (name, r) in &rows { print!("{name:<12}"); for g in Gift::ALL { let t: Vec<String> = (1..=3).map(|lv| r.arrived.iter().find(|a| a.0 == *g && a.1 == lv).map_or("  -  ".to_string(), |a| clock(a.2))).collect(); print!("{:>20}", t.join(" ")); } println!(); }
    for (name, r) in &rows {
        let first = r.arrived.first().expect("everyone earns something").2;
        assert!((18..=40).contains(&first), "{name}: first gift at {first} min, want 20-40");
        let third = (1..=1800).find(|m| held(&r.arrived, *m).iter().filter(|l| **l > 0).count() >= 3).unwrap_or(9999);
        assert!((150..=420).contains(&third), "{name}: third gift at {}, want about five hours", clock(third));
        let end = held(&r.arrived, 1800);
        assert!(end.iter().any(|l| *l < 3), "{name} has everything at thirty hours");
        assert!(end.iter().filter(|l| **l > 0).count() >= 4, "{name} holds only {} after thirty hours", show(end));
        assert!(r.arrived.iter().all(|a| !(a.0 == Gift::Lawspeaking && a.1 == 3 && a.2 < 1800)), "{name} wrote a law before thirty hours");
        assert!((150..=1200).contains(&(r.g.earned_tenths / 10)), "{name} earned {} Wonder in thirty hours", r.g.earned_tenths / 10);
    }
    // the same hours, different gifts
    for (label, at_min, want) in [("two hours", 120, 4), ("five hours", 300, 6), ("thirty hours", 1800, 7)] {
        let sets: std::collections::BTreeSet<[u8; 9]> = rows.iter().map(|r| held(&r.1.arrived, at_min)).collect();
        assert!(sets.len() >= want, "after {label} only {} different sets of gifts among eight players", sets.len());
    }
    // everything takes more than thirty hours even for someone who does it all: the last level needs thirty by itself
    let d = data(); assert!(d.paths.iter().filter(|p| p.gift == Gift::Lawspeaking && p.level == 3).all(|p| p.needs.contains(&Need::Hours(30)) && p.needs.contains(&Need::AllHeld(2))));
}
