//! Tests against a mock world. `session_log` prints a day in a village: run it with `--nocapture` and read it.
use super::{glyphs::{self, Aim, Glyphs}, miscast, tune, BendOrigin, CasterKind, DealState, MagicState, MiscastKind, Outcome, Source};
use glam::Vec3;
use std::collections::BTreeMap;
use ws_types::*;

struct Mock { tick: u64, set: WorldSettings, reg: Registry, ents: Vec<EntityInfo>, laws: Vec<Law>, cells: BTreeMap<BlockPos, Cell>, weather: WeatherKind, next_law: u32, proposed: u32, hurt: Vec<(EntityId, u16)>, speech: u32, /** (given to the player?, item, count) */ items: Vec<(bool, Sym, u16)>, toasts: Vec<String> }
const GROUND: i32 = 64;
/// The world seed of the printed day.
const SEED: u64 = 2;
fn ent(id: u32, kind: Kinds, species: &str, x: f32, z: f32, props: &[(Prop, u8)]) -> EntityInfo { EntityInfo { id: EntityId(id), kind, species: Sym::new(species), pos: Vec3::new(x, GROUND as f32, z), hp_pct: 100, hunger_pct: 100, goal: GoalKind::Idle, target: EntityId::NONE, props: Props::of(props), flags: 0, owner: EntityId::NONE } }
impl Mock {
    fn new() -> Mock {
        let mut reg = Registry::default();
        reg.insert_block_at(BlockId::AIR, BlockDef { key: Sym::new("air"), name: "Air".into(), ..Default::default() });
        let block = |key: &str, name: &str, tags: &[&str], props: &[(Prop, u8)]| Creation::Block(BlockDef { key: Sym::new(key), name: name.into(), tags: tags.iter().map(|t| Sym::new(t)).collect(), props: Props::of(props), ..Default::default() });
        for b in [block("stone", "Stone", &["stone"], &[(Prop::Solid, 100), (Prop::Hard, 60)]), block("paleleaf_sapling", "Paleleaf sapling", &["sapling"], &[(Prop::Growth, 40), (Prop::Alive, 30), (Prop::Flammable, 40)]),
            block("ice", "Ice", &["ice"], &[(Prop::Solid, 100), (Prop::Meltable, 80), (Prop::Cold, 60), (Prop::Freezable, 50)]), block("null_stone", "Null stone", &["stone", "null"], &[(Prop::Solid, 100), (Prop::Hard, 80)]), block("hullgrain_crop", "Hullgrain", &["crop"], &[(Prop::Growth, 30), (Prop::Alive, 20)]), block("bookshelf", "Bookshelf", &["wood"], &[(Prop::Solid, 100), (Prop::Flammable, 35)])] { reg.insert(b, false); }
        for (key, name) in [("essence", "Essence"), ("egg", "Egg")] { reg.insert(Creation::Item(ItemDef { key: Sym::new(key), name: name.into(), ..Default::default() }), false); }
        let species = |key: &str, name: &str, props: &[(Prop, u8)]| Creation::Species(SpeciesDef { key: Sym::new(key), name: name.into(), props: Props::of(props), ..Default::default() });
        for s in [species("wolf", "Wolf", &[(Prop::Aggressive, 75), (Prop::Hunger, 60), (Prop::Speed, 55)]), species("fenhen", "Fenhen", &[(Prop::Fearful, 70), (Prop::Hunger, 45)]), species("ember_fox", "Ember fox", &[(Prop::Magic, 60), (Prop::Heat, 80), (Prop::Speed, 60)])] { reg.insert(s, false); }
        for s in &ws_content::content().registry.spells { reg.insert(Creation::Spell(s.clone()), false); }
        reg.rebuild(&[]);
        let ents = vec![ent(1, Kinds::PLAYER, "", 0.5, 0.5, &[])];
        Mock { tick: 0, set: WorldSettings::default(), reg, ents, laws: vec![], cells: BTreeMap::new(), weather: WeatherKind::Clear, next_law: 1, proposed: 0, hurt: vec![], speech: 0, items: vec![], toasts: vec![] }
    }
    fn put(&mut self, x: i32, y: i32, z: i32, key: &str) -> BlockPos { let p = BlockPos::new(x, y, z); self.cells.insert(p, Cell::new(self.reg.block_id(Sym::new(key)))); p }
    fn ent_mut(&mut self, id: u32) -> &mut EntityInfo { self.ents.iter_mut().find(|e| e.id.0 == id).unwrap() }
    /// What the sim would do with ops, as far as magic can see the result.
    fn apply(&mut self, ops: &[Op]) {
        for op in ops { match op {
            Op::ProposeLaw(l) => { self.proposed += 1; let mut l = (**l).clone(); assert!(validate::law(&mut l, &self.reg).is_ok(), "invalid law {}", l.name); assert_eq!(l.cause.kind, CauseKind::Magic); assert!(!l.cause.line.is_empty() && !l.text.is_empty());
                if self.laws.iter().filter(|x| matches!(x.status, LawStatus::Active | LawStatus::Locked)).count() < limits::ACTIVE_LAWS { l.id = LawId(self.next_law); self.next_law += 1; self.laws.push(l); } }
            Op::SetLaw { law, status, .. } => if let Some(l) = self.laws.iter_mut().find(|l| l.id == *law) && l.status != LawStatus::Locked { l.status = *status; },
            Op::Hurt { who, amount, .. } => self.hurt.push((*who, *amount)), Op::Speech { .. } => self.speech += 1, Op::Toast { title, text, .. } => self.toasts.push(format!("{title}: {text}")),
            Op::GiveItem { to, thing, count } => { assert_eq!(*to, EntityId::PLAYER); self.items.push((true, thing.key, *count)); } Op::TakeItem { from, thing, count } => { assert_eq!(*from, EntityId::PLAYER); self.items.push((false, thing.key, *count)); } _ => {}
        } }
    }
    fn active(&self) -> usize { self.laws.iter().filter(|l| matches!(l.status, LawStatus::Active | LawStatus::Locked)).count() }
    fn run(&mut self, m: &mut MagicState, ticks: u64) { let mut ops = Vec::new(); for _ in 0..ticks { self.tick += 1; ops.clear(); m.step(self, &[], &mut ops); self.apply(&ops); m.take_npc_casts(); } }
    fn cast(&mut self, m: &mut MagicState, key: &str, at: BlockPos, target: u32) -> super::CastPlan {
        let s = self.reg.spell(Sym::new(key)).unwrap_or_else(|| panic!("no spell {key}")).clone(); m.learn(self, EntityId::PLAYER, &s); /* as if from a scroll */ let plan = m.cast(self, EntityId::PLAYER, &s, at, EntityId(target));
        for r in &plan.rules { assert!(validate::rule(&mut r.clone(), ThingKind::Spell, &self.reg).is_ok(), "invalid rule from {key}"); }
        let ops = plan.ops.clone(); self.apply(&ops); plan
    }
}
impl WorldRead for Mock {
    fn tick(&self) -> u64 { self.tick } fn seed(&self) -> u64 { self.set.seed } fn settings(&self) -> &WorldSettings { &self.set } fn registry(&self) -> &Registry { &self.reg }
    fn cell(&self, p: BlockPos) -> Cell { self.cells.get(&p).copied().unwrap_or(if p.y < GROUND { Cell::new(self.reg.block_id(Sym::new("stone"))) } else { Cell::AIR }) }
    fn loaded(&self, _: BlockPos) -> bool { true } fn light(&self, _: BlockPos) -> u8 { if self.time_of_day() < 0.5 { 15 } else { 2 } }
    fn surface_y(&self, _: i32, _: i32) -> Option<i32> { Some(GROUND) } fn biome(&self, _: i32, _: i32) -> Sym { Sym::new("home_valley") }
    fn near(&self, p: Vec3, r: f32, max: usize, out: &mut Vec<EntityInfo>) { let mut v: Vec<_> = self.ents.iter().filter(|e| e.pos.distance(p) <= r).copied().collect(); v.sort_by(|a, b| a.pos.distance(p).total_cmp(&b.pos.distance(p)).then(a.id.cmp(&b.id))); v.truncate(max); out.extend(v); }
    fn entity(&self, id: EntityId) -> Option<EntityInfo> { self.ents.iter().find(|e| e.id == id).copied() }
    fn time_of_day(&self) -> f32 { let d = self.set.ticks_per_day(); (self.tick % d) as f32 / d as f32 } fn weather(&self) -> WeatherKind { self.weather } fn laws(&self) -> &[Law] { &self.laws } fn dial(&self, _: Dial) -> u32 { 100 }
    fn bases(&self) -> &[(BlockPos, u16, u32)] { &[] } fn count_species(&self, _: Sym) -> u32 { 0 }
}
fn here() -> BlockPos { BlockPos::new(0, GROUND, 0) }
/// A player of this rank with full sway who has practised nothing.
fn player(w: &Mock, rank: u8) -> MagicState { let mut m = MagicState::new(&w.set); m.enroll(w, EntityId::PLAYER); let c = m.casters.get_mut(&1).unwrap(); c.rank = rank; c.sway = c.sway_max(); m }
fn refill(m: &mut MagicState) { let c = m.casters.get_mut(&1).unwrap(); c.sway = c.sway_max(); c.ready = 0; }

#[test]
fn starter_spells_cost_and_rank() {
    let w = Mock::new(); let want: [(&str, u16, u8); 30] = [("warm_hands", 3, 0), ("cold_word", 3, 0), ("lantern_thought", 5, 0), ("featherfall", 5, 0), ("quickroot", 5, 0), ("mend_flesh", 5, 0), ("fleetfoot", 5, 0), ("douse", 6, 1), ("wither", 6, 1), ("calm_beast", 6, 1),
        ("dry_spell", 8, 1), ("dread", 8, 1), ("beckon", 8, 1), ("shoo", 10, 1), ("truthlight", 5, 1), ("borrowed_glow", 7, 0), ("keep", 7, 0), ("undo_knot", 7, 0), ("trade_places", 9, 0), ("take_heart", 7, 0),
        ("hearthbind", 11, 2), ("tripword", 9, 3), ("mire", 10, 2), ("greenward", 20, 2), ("stonefast", 7, 3), ("crumble", 8, 3), ("loft", 7, 3), ("remake", 19, 3), ("rainmaking", 14, 3), ("timber_dread", 16, 4)];
    assert!(w.reg.spells.len() >= 30, "the 30 starter spells, and whatever else the grimoire holds");
    for (key, cost, rank) in want {
        let d = w.reg.spell(Sym::new(key)).unwrap_or_else(|| panic!("missing {key}")); let g = Glyphs::of(d);
        assert_eq!((g.cost(), g.rank()), (cost, rank), "{key}");
    }
    let mut sentences = std::collections::BTreeMap::new();
    for d in &w.reg.spells {
        let key = d.key; let g = Glyphs::of(d); let mut c = d.clone(); glyphs::compile(&mut c);
        assert_eq!((d.sway, d.range, d.radius, d.cooldown), (c.sway, c.range, c.radius, c.cooldown), "{key}: the data file must match what compile derives: sway: {}, range: {}, radius: {}, cooldown: {}", c.sway, c.range, c.radius, c.cooldown);
        assert!(c.color != 0 && (d.color == 0 || d.color == c.color), "{key}: a colour set in the data is kept");
        assert!(!c.rules.is_empty() && !d.lore.is_empty() && d.name.len() <= 32 && g.rank() <= 5 && g.cost() <= 70, "{key}");
        if let Some(other) = sentences.insert(g.hash(), key) { panic!("{key} and {other} are the same sentence"); }
        let mut again = c.clone(); glyphs::compile(&mut again); assert_eq!(c, again, "compile is idempotent");
        assert!(validate::creation(&mut Creation::Spell(c.clone()), &w.reg).is_ok()); for r in &c.rules { assert!(validate::rule(&mut r.clone(), ThingKind::Spell, &w.reg).is_ok(), "{key}"); }
    }
    assert_eq!(super::starter_spells(&w.reg).len(), 2);
}
#[test]
fn every_sentence_compiles_to_valid_rules_and_laws() {
    let w = Mock::new(); let mut n = 0;
    for &form in SpellForm::ALL { for &verb in SpellVerb::ALL { for &subject in Prop::ALL { for power in [25u8, 100] {
        let g = Glyphs { form, verb, subject, power, mods: Default::default() };
        for aim in [Aim::Any, Aim::Living { cur: Some(30) }, Aim::Caster { cur: None }, Aim::Block(Props([50; 64]))] { for r in glyphs::rules(&g, power, aim) { let mut c = r.clone(); assert!(validate::rule(&mut c, ThingKind::Spell, &w.reg).is_ok(), "{g:?}"); assert_eq!(c, r, "validation must not need to change {g:?}"); n += 1; } }
        for host in [glyphs::Host::Any, glyphs::Host::Key(Kinds::CREATURE, Sym::new("wolf")), glyphs::Host::Key(Kinds::BLOCK, Sym::new("stone")), glyphs::Host::Kinds(Kinds::VILLAGER)] {
            let rules = glyphs::bend_rules(&g, power, host, 40, 60); assert!(!rules.is_empty());
            let mut law = Law { key: Sym::new("t"), name: "T".into(), rules: rules.clone(), ..Default::default() }; assert!(validate::law(&mut law, &w.reg).is_ok()); assert_eq!(law.rules.len(), rules.len(), "{g:?} {host:?}"); n += rules.len();
        }
    } } } }
    assert!(n > 10_000);
}
#[test]
fn miss_formula() {
    let mut w = Mock::new(); let sapling = w.put(2, GROUND, 0, "paleleaf_sapling");
    // the worked example: rank 1, strain 40, first ever Quickroot, three glyphs
    let mut m = player(&w, 1); m.cells.entry((0, 0)).or_default().strain = 40; m.rig = Some((99, 1));
    let p = w.cast(&mut m, "quickroot", sapling, 0); assert_eq!((p.miss, p.clean, p.sway), (36, true, 5)); assert_eq!(m.strain(sapling), 43);
    // practised now: 10 less, and the strain went up by ceil(5 / 2)
    refill(&mut m); w.tick += 20; let p = w.cast(&mut m, "quickroot", sapling, 0); assert_eq!(p.miss, 4 * 3 + 43 / 2 - 6);
    // wildness 50 halves it
    let mut m = player(&w, 1); m.cells.entry((0, 0)).or_default().strain = 40; m.rig = Some((99, 1)); w.set.change_wildness_pct = 50;
    assert_eq!(w.cast(&mut m, "quickroot", sapling, 0).miss, 18); w.set.change_wildness_pct = 100;
    // clamps: never below 1, never above 90
    let mut m = player(&w, 5); m.rig = Some((99, 1)); m.casters.get_mut(&1).unwrap().focus = 15; assert_eq!(w.cast(&mut m, "warm_hands", sapling, 0).miss, 1);
    let mut m = player(&w, 0); m.rig = Some((99, 1)); m.cells.entry((0, 0)).or_default().strain = 100; m.taboo = 80; m.casters.get_mut(&1).unwrap().sway = 0; w.set.change_wildness_pct = 300;
    let p = w.cast(&mut m, "warm_hands", sapling, 0); assert_eq!(p.miss, 100, "90 x 300% wildness, capped at certain"); assert_eq!(w.hurt, vec![(EntityId::PLAYER, 3)], "missing sway is paid in health");
}
#[test]
fn severity_reaches_every_row() {
    let mut seen = std::collections::BTreeSet::new();
    for strain in [0u8, 60, 100] { for d in 1..=100 { for power in [25u8, 100] {
        let sev = miscast::severity(d, strain, power, 0, 100, 100); let (_, row) = miscast::row(sev); seen.insert(row.kind);
        if strain < 60 { assert_ne!(row.kind, MiscastKind::Tear, "no tears in calm air"); }
        let tame = miscast::severity(d, strain, power, 0, 100, 50); assert!(tame <= 90 && miscast::row(tame).1.kind <= MiscastKind::Stray, "a tame world never gets a permanent miscast");
    } } }
    assert_eq!(seen.len(), 13, "{seen:?}"); assert_eq!(miscast::rows().len(), 13);
    for r in miscast::rows() { assert!(!r.lines.is_empty() && r.lasting == (r.kind >= MiscastKind::Echo) && (!r.lasting || !r.word.is_empty()), "{:?}", r.kind); }
    assert_eq!(miscast::severity(60, 40, 50, 0, 100, 100), 92, "the worked example"); assert_eq!(miscast::row(92).1.kind, MiscastKind::Graft);
}
#[test]
fn a_graft_is_one_traceable_law_and_reverting_removes_it() {
    let mut w = Mock::new(); let sapling = w.put(2, GROUND, 0, "paleleaf_sapling"); w.ents.push(ent(12, Kinds::VILLAGER, "bram", 4.0, 3.0, &[])); w.tick = 500;
    let mut m = player(&w, 1); m.cells.entry((0, 0)).or_default().strain = 40; m.rig = Some((21, 60));
    let p = w.cast(&mut m, "quickroot", sapling, 0);
    assert_eq!(p.outcome, Outcome::Miscast { kind: MiscastKind::Graft, severity: 92 }); assert!(!p.clean && p.rules.is_empty()); assert_eq!(p.sway, 5, "the cost is always paid");
    assert_eq!((w.laws.len(), m.bends().len(), m.scars().count()), (1, 1, 1));
    let law = &w.laws[0]; assert_eq!(law.name, "Your Grafted Quickroot"); assert_eq!(law.scope, LawScope::Sphere { center: sapling, r: 48 }); assert_eq!(law.expires, None);
    assert!(law.rules.iter().any(|r| r.host.id == Sym::new("paleleaf_sapling") && matches!(r.rule.effects[0], Effect::SetLevel { delta: 2, .. })), "every sapling nearby grows faster: {:?}", law.rules);
    let c = &law.cause; assert_eq!((c.kind, c.actor.as_str(), c.actor_id, c.at), (CauseKind::Magic, "You", EntityId::PLAYER, sapling)); assert_eq!(c.thing, Some(Thing::spell(Sym::new("quickroot"))));
    assert_eq!(c.counts, vec![("risk %".to_string(), 36), ("severity".to_string(), 92), ("strain".to_string(), 40), ("witnesses".to_string(), 1)]); assert!(c.line.contains("36%") && c.line.contains("92"), "{}", c.line);
    assert_eq!(m.strain(sapling), 48, "40 + ceil(5 / 2) + 5 for the miscast"); assert!(p.line.contains("Your Grafted Quickroot"), "{}", p.line);
    assert!(p.ops.iter().any(|o| matches!(o, Op::Emit(e) if e.kind == EventKind::Miscast { spell: Sym::new("quickroot"), severity: 92 })));
    w.run(&mut m, 40); assert_eq!(m.bends()[0].law, Some(LawId(1)));
    // Truthlight reads the cause off the scar without the book
    m.rig = Some((99, 1)); m.casters.get_mut(&1).unwrap().rank = 1; refill(&mut m); let p = w.cast(&mut m, "truthlight", sapling, 0); assert!(p.line.contains("Your Grafted Quickroot") && p.line.contains("36%"), "{}", p.line);
    // the player reverts it in the History book
    w.laws[0].status = LawStatus::Reverted; w.run(&mut m, 40); assert_eq!((m.bends().len(), m.scars().count()), (0, 0));
}
#[test]
fn caps_hold() {
    let mut w = Mock::new(); let mut m = player(&w, 3); m.rig = Some((99, 1));
    for i in 0..tune::BENDS_PER_REGION { refill(&mut m); w.tick += 20; let p = w.cast(&mut m, ["mire", "tripword", "hearthbind"][i % 3], BlockPos::new(i as i32 * 3, GROUND, 5), 0); assert!(p.clean, "{}", p.line); }
    refill(&mut m); w.tick += 20; let p = w.cast(&mut m, "mire", BlockPos::new(40, GROUND, 5), 0); assert_eq!(p.outcome, Outcome::Refused); assert!(p.line.contains("the air here is full") && p.sway == 0, "{}", p.line);
    assert_eq!(m.bends().len(), tune::BENDS_PER_REGION);
    // permanent laws: the weakest unlocked one fades, never a locked one
    let mut w = Mock::new(); let mut m = player(&w, 0);
    for i in 0..tune::MAGIC_LAWS as i32 { m.rig = Some((0, 85)); refill(&mut m); w.tick += 20; m.cells.clear(); let p = w.cast(&mut m, if i == 0 { "warm_hands" } else { "lantern_thought" }, BlockPos::new(i * 200, GROUND, 0), 0); assert!(matches!(p.outcome, Outcome::Miscast { kind: MiscastKind::Graft | MiscastKind::Stick, .. }), "{:?}", p.outcome); }
    w.run(&mut m, 40); assert_eq!(m.bends().iter().filter(|b| b.permanent()).count(), tune::MAGIC_LAWS);
    let weakest = m.bends().iter().min_by_key(|b| (b.power, b.born)).unwrap().key; assert_eq!(m.bends()[0].key, weakest, "Warm Hands at half of 25"); assert_eq!(m.bends()[0].power, 12);
    w.laws.iter_mut().find(|l| l.key == weakest).unwrap().status = LawStatus::Locked; w.run(&mut m, 40); assert!(m.bends()[0].locked);
    m.rig = Some((0, 85)); refill(&mut m); m.cells.clear(); w.cast(&mut m, "lantern_thought", BlockPos::new(-300, GROUND, 0), 0); w.run(&mut m, 40);
    assert_eq!(m.bends().iter().filter(|b| b.permanent()).count(), tune::MAGIC_LAWS); assert!(m.bends().iter().any(|b| b.key == weakest), "the locked law stays");
    assert_eq!(w.laws.iter().filter(|l| l.status == LawStatus::Expired).count(), 1);
}
#[test]
fn a_tear_leaves_a_rift_that_seals() {
    let mut w = Mock::new(); let mut m = player(&w, 0); m.cells.entry((0, 0)).or_default().strain = 80; m.rig = Some((0, 100));
    let p = w.cast(&mut m, "warm_hands", here(), 0); assert!(matches!(p.outcome, Outcome::Miscast { kind: MiscastKind::Tear, .. })); assert_eq!(m.rifts.len(), 1); assert_eq!(w.laws[0].name, "Your Torn Warm Hands");
    let (period, left) = (m.rifts[0].period as u64, m.rifts[0].left as u64); m.rig = None;
    w.run(&mut m, period * left + 100); assert!(m.rifts.is_empty(), "sealed after {left} casts");
    let rift_laws = w.laws.iter().filter(|l| l.tags.contains(&Sym::new("rift"))).count() as u64; assert!(rift_laws >= left - 2 && rift_laws <= left, "{rift_laws} rift casts of {left}");
    assert!(m.log().iter().any(|l| l.contains("seals itself")));
}
#[test]
fn three_clean_casts_in_one_place_bend_a_law() {
    let mut w = Mock::new(); let mut m = player(&w, 2); m.rig = Some((99, 1)); let field = BlockPos::new(5, GROUND, 5);
    for i in 0..3u64 { w.tick = 100 + i * 3000; refill(&mut m); let p = w.cast(&mut m, "greenward", field, 0); assert!(p.clean, "{}", p.line); if i < 2 { assert_eq!(m.rite_marks(field), Some(("Greenward", i as u8 + 1))); } }
    let rite: Vec<_> = w.laws.iter().filter(|l| l.tags.contains(&Sym::new("ritual"))).collect(); assert_eq!(rite.len(), 1);
    let l = rite[0]; assert_eq!((l.name.as_str(), l.expires), ("The Greenward Rite", None)); assert_eq!(l.cause.counts[0], ("casts".to_string(), 3)); assert_eq!(l.cause.line.matches("You at").count(), 3, "{}", l.cause.line);
    assert!(l.rules.iter().any(|r| matches!(r.rule.effects[0], Effect::ModProp { prop: Prop::Growth, op: Math::Add, v: 12, .. })), "half power for good: {:?}", l.rules);
    assert_eq!(m.rite_marks(field), None); w.run(&mut m, 40); assert_eq!(m.bends().len(), 1, "the two fading casts are gathered into the rite"); assert_eq!(m.bends()[0].origin, BendOrigin::Ritual);
    // a third cast a day late does not count
    let mut w = Mock::new(); let mut m = player(&w, 2); m.rig = Some((99, 1)); let day = w.set.ticks_per_day();
    for t in [100, 3000, 101 + day] { w.tick = t; refill(&mut m); w.cast(&mut m, "greenward", field, 0); }
    assert!(w.laws.iter().all(|l| !l.tags.contains(&Sym::new("ritual")))); assert_eq!(m.rite_marks(field), Some(("Greenward", 1)));
    // three magicians casting once each count the same
    let mut w = Mock::new(); let mut m = MagicState::new(&w.set); m.rig = Some((99, 1)); let s = w.reg.spell(Sym::new("greenward")).unwrap().clone();
    for id in 10..13 { w.ents.push(ent(id, Kinds::VILLAGER, "osk", 3.0, id as f32 - 8.0, &[(Prop::Magic, 80)])); w.tick += 50; let p = m.cast(&w, EntityId(id), &s, field, EntityId::NONE); assert!(p.clean, "{}", p.line); let ops = p.ops; w.apply(&ops); }
    assert_eq!(w.laws.iter().filter(|l| l.tags.contains(&Sym::new("ritual"))).count(), 1);
}
#[test]
fn counter_magic() {
    let mut w = Mock::new(); let mut m = player(&w, 2); m.rig = Some((99, 1)); let spot = BlockPos::new(3, GROUND, 3);
    // weaker than the ward: it holds and loses time by the stated ratio
    w.cast(&mut m, "mire", spot, 0); w.run(&mut m, 40); let b = &m.bends()[0]; assert_eq!((b.power, b.owner_rank), (50, 2)); let left = b.expires - w.tick;
    m.casters.get_mut(&1).unwrap().rank = 0; refill(&mut m); let p = w.cast(&mut m, "undo_knot", spot, 0); assert!(p.line.contains("holds (50 against 70)"), "{}", p.line);
    assert_eq!(m.bends()[0].expires - w.tick, left * 20 / 70); assert_eq!(w.active(), 1);
    // strong enough: it ends, and the law is recorded as reverted
    m.casters.get_mut(&1).unwrap().rank = 2; refill(&mut m); w.tick += 20; let p = w.cast(&mut m, "undo_knot", spot, 0); assert!(p.line.contains("comes undone (70 against 70)"), "{}", p.line);
    assert_eq!((m.bends().len(), w.active(), w.laws[0].status), (0, 0, LawStatus::Reverted)); assert_eq!(m.stats.unbound, 1);
    // a locked law is not touched
    refill(&mut m); w.tick += 20; w.cast(&mut m, "mire", spot, 0); w.run(&mut m, 40); w.laws[1].status = LawStatus::Locked; w.run(&mut m, 40);
    refill(&mut m); let p = w.cast(&mut m, "undo_knot", spot, 0); assert!(p.line.contains("is locked"), "{}", p.line); assert_eq!(w.laws[1].status, LawStatus::Locked); assert!(m.bends()[0].permanent(), "locked laws do not fade");
    // null ground: the cost is paid and nothing changes
    let null = w.put(20, GROUND, 20, "null_stone"); refill(&mut m); w.tick += 20; let p = w.cast(&mut m, "stonefast", null, 0); assert!(p.outcome == Outcome::Refused || (p.power == 0 && p.rules.is_empty() && p.hits.is_empty()), "{}", p.line);
    w.ents.push(ent(21, Kinds::CREATURE, "wolf", 20.5, 22.5, &[(Prop::Aggressive, 75)])); w.put(20, GROUND - 1, 22, "null_stone");
    m.casters.get_mut(&1).unwrap().rank = 3; refill(&mut m); w.tick += 20; let p = w.cast(&mut m, "calm_beast", BlockPos::new(20, GROUND, 22), 21); assert!(p.power == 0 && p.rules.is_empty() && p.sway == 6 && p.line.contains("does not take magic"), "{}", p.line);
    // off the null stone the same cast works
    w.ent_mut(21).pos = Vec3::new(10.5, GROUND as f32, 10.5); refill(&mut m); w.tick += 20; let p = w.cast(&mut m, "calm_beast", BlockPos::new(10, GROUND, 10), 21);
    assert_eq!(p.hits, vec![super::Hit { who: EntityId(21), at: BlockPos::new(10, GROUND, 10) }]); assert!(matches!(p.rules[0].effects[0], Effect::ModProp { who: Who::Target, prop: Prop::Aggressive, op: Math::Sub, v: 25, dur: 600 }), "{:?}", p.rules);
}
#[test]
fn no_magic_means_no_magic_and_bends_wait() {
    let mut w = Mock::new(); let mut m = player(&w, 2); m.rig = Some((99, 1)); w.cast(&mut m, "mire", here(), 0); w.run(&mut m, 100);
    let left = m.bends()[0].expires - w.tick; assert_eq!(w.active(), 1);
    w.set.magic_pct = 0; w.run(&mut m, 5000); assert_eq!((w.active(), m.bends().len()), (0, 1), "the law is lifted, the bend is kept"); assert!(m.bends()[0].suspended.is_some());
    refill(&mut m); let p = w.cast(&mut m, "warm_hands", here(), 0); assert_eq!(p.outcome, Outcome::Refused); assert_eq!(m.sway(EntityId::PLAYER).0, 40);
    w.set.magic_pct = 100; w.run(&mut m, 1); assert_eq!(m.bends()[0].expires - w.tick, left - 1, "it resumes with the time it had left"); w.run(&mut m, 40); assert_eq!(w.active(), 1);
    w.run(&mut m, left + 60); assert_eq!((w.active(), m.bends().len()), (0, 0));
}
#[test]
fn settings_and_belief_scale_power() {
    let mut w = Mock::new(); w.ents.push(ent(21, Kinds::CREATURE, "wolf", 2.5, 0.5, &[(Prop::Aggressive, 75)])); let at = BlockPos::new(2, GROUND, 0);
    let power = |w: &mut Mock, m: &mut MagicState| { refill(m); w.tick += 20; m.rig = Some((99, 1)); w.cast(m, "lantern_thought", at, 0).power };
    let mut m = player(&w, 1); assert_eq!(power(&mut w, &mut m), 50);
    w.set.magic_pct = 50; assert_eq!(power(&mut w, &mut m), 25); w.set.magic_pct = 200; assert_eq!(power(&mut w, &mut m), 100); w.set.magic_pct = 100;
    // villagers who watched it go right make it stronger, up to a quarter more
    m.casters.get_mut(&1).unwrap().renown = 20; assert_eq!(power(&mut w, &mut m), 55); m.casters.get_mut(&1).unwrap().renown = 50; assert_eq!(power(&mut w, &mut m), 62); m.casters.get_mut(&1).unwrap().renown = 0;
    // a village that holds the moon sacred makes Glow stronger there
    w.laws.push(Law { id: LawId(900), key: Sym::new("moon_is_god"), name: "Moonfaith".into(), strength: 80, cause: Cause { kind: CauseKind::Belief, ..Default::default() }, ..Default::default() });
    assert_eq!(m.belief_bonus(&w, Prop::Glow, at), 20); assert_eq!(m.belief_bonus(&w, Prop::Heat, at), 0); assert_eq!(power(&mut w, &mut m), 60);
    // and one that forbids fire makes Heat riskier
    w.laws.push(Law { id: LawId(901), key: Sym::new("fire_is_forbidden"), name: "No fires".into(), cause: Cause { kind: CauseKind::Belief, ..Default::default() }, ..Default::default() });
    assert!(m.taboo(&w, Prop::Heat, at) && !m.taboo(&w, Prop::Glow, at));
    m.cells.clear(); refill(&mut m); w.tick += 20; let a = w.cast(&mut m, "warm_hands", at, 21).miss; m.cells.clear(); w.laws.pop(); refill(&mut m); w.tick += 20; let b = w.cast(&mut m, "warm_hands", at, 21).miss; assert_eq!(a as i32 - b as i32, tune::TABOO + tune::UNPRACTISED);
    // magicians never miscast when the rule is switched off
    w.set.rules.magicians = false; w.ents.push(ent(10, Kinds::VILLAGER, "pell", 3.0, 3.0, &[(Prop::Magic, 35)])); m.rig = None; let s = w.reg.spell(Sym::new("quickroot")).unwrap().clone(); m.cells.entry((0, 0)).or_default().strain = 100;
    assert_eq!(m.cast(&w, EntityId(10), &s, at, EntityId::NONE).miss, 0);
}
#[test]
fn practice_raises_rank_and_sway_comes_back() {
    let mut w = Mock::new(); let mut m = player(&w, 0); m.rig = Some((99, 1)); let at = w.put(1, GROUND, 1, "ice");
    for (i, key) in ["warm_hands", "cold_word", "warm_hands", "warm_hands", "lantern_thought"].iter().enumerate() { refill(&mut m); w.tick += 20; let p = w.cast(&mut m, key, at, 0); assert!(p.clean); assert_eq!(m.caster(EntityId::PLAYER).unwrap().rank, (i == 4) as u8, "repeating one spell never raises rank"); }
    assert_eq!(m.sway(EntityId::PLAYER), (15, 30), "rank 1 holds 30"); let p = w.cast(&mut m, "warm_hands", at, 0); assert_eq!(p.outcome, Outcome::Refused, "cooldown");
    w.run(&mut m, 200); assert_eq!(m.sway(EntityId::PLAYER), (20, 30), "one point per 40 ticks at 100% magic");
    // Warm Hands melts ice, and says so
    refill(&mut m); let p = w.cast(&mut m, "warm_hands", at, 0); assert!(matches!(p.rules[0].effects[0], Effect::SetBlock { at: Where::Target, to: BlockRef::Form(Form::Melted) }) && p.hits.len() == 1, "{:?}", p.rules);
    // too far above your rank is refused before anything is paid
    w.tick += 20; let p = w.cast(&mut m, "rainmaking", at, 0); assert!(p.outcome == Outcome::Refused && p.line.contains("rank 3"), "{}", p.line);
    // strain builds with casting and drains with time
    let s = m.strain(at); assert!(s >= 10); w.run(&mut m, tune::STRAIN_DECAY * s as u64 + 300); assert_eq!(m.strain(at), 0); assert!(m.cells.is_empty(), "calm regions are dropped");
    // save and load
    let bytes = m.save(); let back = MagicState::load(&bytes).expect("loads"); assert_eq!(back.save(), bytes); assert!(MagicState::load(&bytes[..bytes.len() / 2]).is_none(), "a cut-off blob is refused, not half loaded");
}

/// Wrenfold, one day. Pell is a hedge magician with a focus stone, Mother Osk a loremaster, the ember fox has magic in it.
fn village(seed: u64) -> (Mock, MagicState) {
    let mut w = Mock::new(); w.set.seed = seed;
    w.ents.push(ent(10, Kinds::VILLAGER, "pell", 6.5, 2.5, &[(Prop::Magic, 35), (Prop::Curious, 80)])); w.ents.push(ent(11, Kinds::VILLAGER, "osk", -5.5, 4.5, &[(Prop::Magic, 80)]));
    w.ents.push(ent(12, Kinds::VILLAGER, "bram", 3.5, -4.5, &[])); w.ents.push(ent(13, Kinds::VILLAGER, "ilsa", -3.5, -2.5, &[]));
    w.ents.push(ent(20, Kinds::CREATURE, "fenhen", 9.5, 5.5, &[(Prop::Fearful, 70), (Prop::Hunger, 45)])); w.ents.push(ent(22, Kinds::CREATURE, "ember_fox", 14.5, -9.5, &[(Prop::Magic, 60), (Prop::Heat, 80), (Prop::Speed, 60)])); w.ents.push(ent(23, Kinds::CREATURE, "fenhen", 15.5, -8.5, &[(Prop::Fearful, 70), (Prop::Hunger, 45)]));
    for x in -2..=2 { w.put(8 + x, GROUND, 8, "hullgrain_crop"); } w.put(2, GROUND, 0, "paleleaf_sapling"); w.put(-2, GROUND, 6, "ice");
    let mut m = MagicState::new(&w.set);
    for (id, name) in [(10, "Pell"), (11, "Mother Osk"), (12, "Bram"), (13, "Ilsa")] { m.set_name(EntityId(id), name); }
    (w, m)
}
fn day(w: &mut Mock, m: &mut MagicState) {
    let script: &[(u64, &str, (i32, i32), u32)] = &[(120, "warm_hands", (-2, 6), 0), (300, "warm_hands", (2, 0), 0), (480, "cold_word", (-2, 6), 0), (700, "lantern_thought", (0, 0), 0), (1500, "quickroot", (2, 0), 0), (2100, "featherfall", (0, 0), 0), (2600, "mend_flesh", (3, -5), 12),
        (3200, "borrowed_glow", (9, 5), 20), (3900, "keep", (2, 0), 0), (4600, "trade_places", (9, 5), 20), (5400, "dread", (0, 0), 0), (6300, "truthlight", (0, 0), 0), (7200, "undo_knot", (6, 2), 0), (8100, "calm_beast", (12, 0), 21), (9000, "fleetfoot", (0, 0), 0), (9900, "beckon", (9, 5), 20),
        (10800, "hearthbind", (0, 0), 0), (11400, "take_heart", (9, 5), 20), (12600, "greenward", (8, 8), 0), (14000, "greenward", (8, 8), 0), (15500, "greenward", (8, 8), 0), (17000, "mire", (12, 0), 0), (18500, "warm_hands", (3, -5), 12), (20000, "undo_knot", (12, 0), 0), (21500, "truthlight", (0, 0), 0), (23000, "lantern_thought", (0, 0), 0)];
    let mut ops = Vec::new(); let mut events = Vec::new();
    for t in 1..=24_000u64 {
        w.tick = t; events.clear();
        match t { 5000 => w.ent_mut(13).hp_pct = 35, 5600 => w.ent_mut(13).hp_pct = 100, 8000 => { w.ents.push(ent(21, Kinds::CREATURE, "wolf", 12.5, 0.5, &[(Prop::Aggressive, 75), (Prop::Hunger, 60)])); w.ent_mut(21).goal = GoalKind::Attack; } 9400 => w.ents.retain(|e| e.id.0 != 21),
            10_000 | 16_000 => events.push(Event { tick: t, pos: here(), actor: EntityId(21), kind: EventKind::Hurt { who: EntityId(22), species: Sym::new("ember_fox"), amount: 3, kind: DamageKind::Pierce } }), 16_500 => w.weather = WeatherKind::Snow, 19_000 => w.weather = WeatherKind::Clear, _ => {} }
        ops.clear(); m.step(w, &events, &mut ops); w.apply(&ops);
        for c in m.take_npc_casts() { for r in &c.plan.rules { assert!(validate::rule(&mut r.clone(), ThingKind::Spell, &w.reg).is_ok()); if r.effects.iter().any(|e| matches!(e, Effect::Heal { who: Who::Target, .. })) { for h in &c.plan.hits { if let Some(e) = w.ents.iter_mut().find(|e| e.id == h.who) { e.hp_pct = 100; } } } } }
        if let Some((_, key, (x, z), target)) = script.iter().find(|s| s.0 == t) { if w.entity(EntityId(*target)).is_none() && *target != 0 { continue; } m.learn(w, EntityId::PLAYER, &w.reg.spell(Sym::new(key)).unwrap().clone()); w.cast(m, key, BlockPos::new(*x, GROUND, *z), *target); }
    }
}
#[test]
fn session_log() {
    let (mut w, mut m) = village(SEED); day(&mut w, &mut m);
    println!("\n===== A day of magic in Wrenfold =====");
    for l in m.log() { println!("{l}"); }
    println!("===== {:?}; {} laws proposed, {} still standing; {} magicians known; player rank {} =====\n", m.stats, w.proposed, w.active(), m.casters().count() - 1, m.caster(EntityId::PLAYER).unwrap().rank);
    let c = |id: u32| m.caster(EntityId(id)).unwrap();
    assert_eq!((c(10).kind, c(11).kind, c(22).kind), (CasterKind::Hedge, CasterKind::Loremaster, CasterKind::Innate)); assert!(m.caster(EntityId(12)).is_none(), "Bram has no focus");
    assert!(c(10).casts >= 5 && c(11).casts >= 2 && c(22).casts >= 1, "magicians cast: Pell {}, Osk {}, fox {}", c(10).casts, c(11).casts, c(22).casts);
    assert!(m.stats.miscasts >= 3 && m.stats.clean > m.stats.miscasts, "{:?}", m.stats); assert!(w.speech >= 4, "they talk about it");
    assert!(c(10).book.len() > 3 || c(11).book.len() > 10, "somebody learned something: Pell {}, Osk {}", c(10).book.len(), c(11).book.len());
    for l in m.log() { assert!(l.starts_with("[day 1 ") || l.starts_with("    "), "{l}"); assert!(!l.contains('{') && !l.contains("  cast"), "unfilled or malformed: {l}"); }
}
#[test]
fn the_same_commands_give_the_same_world() {
    let run = || { let (mut w, mut m) = village(SEED); day(&mut w, &mut m); (m.log().to_vec(), postcard::to_stdvec(&m).unwrap(), w.laws) };
    let (a, b) = (run(), run()); assert_eq!(a.0, b.0); assert_eq!(a.1, b.1); assert_eq!(a.2, b.2); assert!(a.0.len() > 30);
}
#[test]
fn step_is_cheap() {
    let mut w = Mock::new(); let mut m = MagicState::new(&w.set);
    for i in 0..40u32 { w.ents.push(ent(100 + i, Kinds::VILLAGER, "mage", (i % 8) as f32 * 6.0 - 20.0, (i / 8) as f32 * 6.0 - 12.0, &[(Prop::Magic, 30 + (i % 3) as u8 * 25)])); }
    for i in 0..60u32 { w.ents.push(ent(300 + i, Kinds::CREATURE, "fenhen", (i % 10) as f32 * 5.0 - 25.0, (i / 10) as f32 * 5.0 - 15.0, &[(Prop::Fearful, 70)])); }
    w.run(&mut m, 200); assert_eq!(m.casters().count(), 40);
    // fill the world with bends
    let s = w.reg.spell(Sym::new("mire")).unwrap().clone(); m.rig = Some((99, 1)); let mut n = 0;
    'fill: for rx in 0..12 { for i in 0..tune::BENDS_PER_REGION as i32 { let id = EntityId(100 + (n % 40)); if let Some(c) = m.casters.get_mut(&id.0) { c.rank = 5; c.sway = 70; c.ready = 0; } let p = m.cast(&w, id, &s, BlockPos::new(rx * 128 + i * 4, GROUND, 300), EntityId::NONE); let ops = p.ops; w.apply(&ops); n += 1; if m.bends().len() >= tune::BENDS_WORLD { break 'fill; } } }
    m.rig = None; assert_eq!(m.bends().len(), tune::BENDS_WORLD);
    let mut ops = Vec::with_capacity(256); let (ticks, start) = (4000u64, std::time::Instant::now()); let mut worst = std::time::Duration::ZERO;
    for _ in 0..ticks { w.tick += 1; ops.clear(); let t = std::time::Instant::now(); m.step(&w, &[], &mut ops); worst = worst.max(t.elapsed()); w.apply(&ops); m.take_npc_casts(); }
    let mean = start.elapsed().as_secs_f64() * 1e6 / ticks as f64;
    println!("magic step: mean {mean:.1} us/tick (including the mock world), worst {:.0} us, {} bends, 40 magicians, {} casts", worst.as_secs_f64() * 1e6, m.bends().len(), m.stats.casts);
    assert!(mean < 300.0, "magic must stay under 0.3 ms per tick, was {mean:.0} us");
}

// ---------- round two: variants, learning, commissions, grudges, magicians out of sight ----------
fn npc_cast(w: &mut Mock, m: &mut MagicState, id: u32, key: &str, at: BlockPos, target: u32) -> super::CastPlan {
    let s = w.reg.spell(Sym::new(key)).unwrap().clone(); if let Some(c) = m.casters.get_mut(&id) { c.ready = 0; c.sway = 60; }
    let p = m.cast(w, EntityId(id), &s, at, EntityId(target)); let ops = p.ops.clone(); w.apply(&ops); p
}
#[test]
fn miscast_variants_occur_inside_their_band() {
    assert_eq!(miscast::variants().len(), 25, "the grimoire's variants load beside the base table"); assert_eq!(miscast::rows().len(), 13);
    for sev in [84u8, 88, 92, 96, 98, 120] {
        let (_, base) = miscast::row(sev); assert_eq!(miscast::variant(sev, 0).1, base, "pick 0 is the base row");
        let n = miscast::variants().iter().filter(|r| r.kind == base.kind).count(); assert!(n >= 3, "{:?}", base.kind);
        let mut words = std::collections::BTreeMap::new(); for pick in 0..1000 { let r = miscast::variant(sev, pick).1; assert_eq!(r.kind, base.kind); *words.entry(r.word.clone()).or_insert(0u32) += 1; }
        assert_eq!(words.len(), n + 1, "{:?}: every variant turns up: {words:?}", base.kind); assert!(words.values().all(|c| *c >= 1000 / (n as u32 + 1) - 1), "{words:?}");
    }
    // in play: the same Stick severity gives different laws on different rolls
    let mut names = std::collections::BTreeSet::new();
    for seed in 0..40 { let mut w = Mock::new(); w.set.seed = seed; let mut m = player(&w, 0); m.rig = Some((0, 85)); w.cast(&mut m, "lantern_thought", here(), 0); m.rig = None; names.insert(w.laws[0].name.clone()); }
    assert_eq!(names.len(), 1, "rigged tests keep the base row");
    for seed in 0..60u64 { let mut w = Mock::new(); w.set.seed = seed; w.set.change_wildness_pct = 400; let mut m = player(&w, 0); m.cells.entry((0, 0)).or_default().strain = 59; let p = w.cast(&mut m, "lantern_thought", here(), 0); if let Some(l) = w.laws.first() { assert!(!p.clean); names.insert(l.name.clone()); } }
    assert!(names.len() >= 8, "variants show up in law names: {names:?}");
    // a tear is as wide as its row says, or as the Stick row
    let mut w = Mock::new(); let mut m = player(&w, 0); m.cells.entry((0, 0)).or_default().strain = 80; m.rig = Some((0, 100)); w.cast(&mut m, "warm_hands", here(), 0);
    assert_eq!(w.laws[0].scope, LawScope::Sphere { center: BlockPos::new(0, GROUND - 1, 0).up(), r: 32 });
}
#[test]
fn compile_keeps_a_colour_the_data_sets() {
    let mut d = SpellDef { name: "Plum Dusk".into(), form: SpellForm::Self_, verb: SpellVerb::Raise, subject: Some(Prop::Glow), power: 50, color: 0x6B4E71, ..Default::default() };
    glyphs::compile(&mut d); assert_eq!(d.color, 0x6B4E71); d.color = 0; glyphs::compile(&mut d); assert_eq!(d.color, glyphs::color(Prop::Glow));
}
#[test]
fn spells_are_learned_not_given() {
    let mut w = Mock::new(); w.ents.push(ent(10, Kinds::VILLAGER, "pell", 4.5, 2.5, &[(Prop::Magic, 35)])); w.ents.push(ent(20, Kinds::CREATURE, "fenhen", 2.5, 0.5, &[(Prop::Fearful, 70)]));
    let sapling = w.put(2, GROUND, 2, "paleleaf_sapling"); let mut m = player(&w, 1); m.set_name(EntityId(10), "Pell"); m.rig = Some((99, 1));
    assert_eq!(m.known(EntityId::PLAYER).len(), 2, "a new player has the two starter spells, not the grimoire");
    let all = m.hints(&w); assert_eq!(all.len(), w.reg.spells.len()); assert!(all[0].known && all[1].known && !all[2].known); assert!(all.iter().filter(|h| h.name.is_empty()).count() > 100, "most spells are not even names yet");
    // not yet: the glyph is missing, and the refusal says which
    let lantern = w.reg.spell(Sym::new("lantern_thought")).unwrap().clone(); let quick = w.reg.spell(Sym::new("quickroot")).unwrap().clone();
    let p = m.cast(&w, EntityId::PLAYER, &lantern, here(), EntityId::NONE); assert!(p.outcome == Outcome::Refused && p.line.contains("glyph Glow"), "{}", p.line);
    let h = m.hint(&w, lantern.key).unwrap(); assert_eq!((h.known, h.seen, h.glyphs, h.name.as_str()), (false, 0, [true, true, false], "")); assert!(h.how.contains("1 of its 3 glyphs") || h.how.contains("2 of its 3"), "{}", h.how);
    // watching: once is a sighting and the glyphs, twice is the spell
    npc_cast(&mut w, &mut m, 10, "lantern_thought", here(), 0);
    let h = m.hint(&w, lantern.key).unwrap(); assert_eq!((h.known, h.seen, h.need, h.name.as_str()), (false, 1, 2, "Lantern Thought")); assert!(m.take_learned().is_empty());
    w.tick += 20; npc_cast(&mut w, &mut m, 10, "lantern_thought", here(), 0);
    let h = m.hint(&w, lantern.key).unwrap(); assert!(h.known && h.castable && h.how == Source::Witness.label(), "{h:?}"); assert_eq!(m.take_learned().iter().map(|s| s.key).collect::<Vec<_>>(), vec![lantern.key]);
    assert!(w.toasts.iter().any(|t| t.starts_with("Lantern Thought: Learned by watching")), "{:?}", w.toasts); assert_eq!(m.lore(lantern.key).source, Source::Witness);
    w.tick += 20; assert!(m.cast(&w, EntityId::PLAYER, &lantern, here(), EntityId::NONE).clean);
    // one sighting of Quickroot gives the Growth glyph; the player has Touch and Raise, so trying the sentence finds the spell
    w.tick += 20; npc_cast(&mut w, &mut m, 10, "quickroot", sapling, 0);
    let h = m.hint(&w, quick.key).unwrap(); assert!(!h.known && h.glyphs == [true; 3] && h.how.contains("Try the sentence: Touch Raise Growth"), "{}", h.how);
    let sentence = SpellDef { form: SpellForm::Touch, verb: SpellVerb::Raise, subject: Some(Prop::Growth), power: 50, ..Default::default() };
    refill(&mut m); w.tick += 20; let p = m.cast(&w, EntityId::PLAYER, &sentence, sapling, EntityId::NONE); assert!(p.clean && p.line.contains("That sentence has a name: Quickroot"), "{}", p.line);
    assert_eq!(m.lore(quick.key).source, Source::Experiment); assert_eq!(m.known(EntityId::PLAYER).iter().filter(|s| s.name == "Quickroot").count(), 1);
    // a spell seen going wrong teaches the glyph it turned into: Warm Hands reaching for Heat and finding Wet
    assert_eq!(m.caster(EntityId::PLAYER).unwrap().subjects & 1 << Prop::Wet as u64, 0);
    m.rig = Some((0, 72)); w.tick += 20; m.cells.clear(); m.casters.get_mut(&10).unwrap().practised.clear(); w.set.change_wildness_pct = 400; let p = npc_cast(&mut w, &mut m, 10, "warm_hands", here(), 20); w.set.change_wildness_pct = 100;
    assert!(matches!(p.outcome, Outcome::Miscast { kind: MiscastKind::WrongNoun, .. }), "{:?}", p.outcome); assert_ne!(m.caster(EntityId::PLAYER).unwrap().subjects & 1 << Prop::Wet as u64, 0);
    assert!(w.toasts.iter().any(|t| t.contains("came out as Wet")), "{:?}", w.toasts);
    // creative: everything is known
    w.set.mode = GameMode::Creative; assert!(m.hints(&w).iter().all(|h| h.known && h.castable)); m.rig = Some((99, 1)); w.tick += 20;
    assert!(m.cast(&w, EntityId::PLAYER, &w.reg.spell(Sym::new("rainmaking")).unwrap().clone(), here(), EntityId::NONE).clean);
    let back = MagicState::load(&m.save()).unwrap(); assert_eq!(back.lore(lantern.key), m.lore(lantern.key));
}
#[test]
fn books_and_lessons() {
    let mut w = Mock::new(); w.ents.push(ent(11, Kinds::VILLAGER, "osk", 3.5, 0.5, &[(Prop::Magic, 80)])); let mut m = player(&w, 1); m.set_name(EntityId(11), "Mother Osk");
    // six shelves by the player: some are almanacs, some hold a page, each is read once
    for i in 0..6 { w.put(-2 + i % 3, GROUND + i / 3, 2, "bookshelf"); }
    w.run(&mut m, 120); let got = m.take_learned(); assert!(!got.is_empty() && got.len() < 6, "{} pages in 6 shelves", got.len()); assert_eq!(m.shelves.len(), 6);
    for s in &got { let h = m.hint(&w, s.key).unwrap(); assert!(h.known && Glyphs::of(s).rank() <= 3, "{}", s.name); assert_eq!(m.lore(s.key).source, Source::Book); }
    assert!(m.log().iter().any(|l| l.contains("You find a page in a bookshelf")) && m.log().iter().any(|l| l.contains("almanacs")), "{:?}", m.log());
    w.run(&mut m, 200); assert!(m.take_learned().is_empty(), "a shelf is read once"); assert_eq!(m.stats.learned as usize, got.len());
    // a loremaster teaches what she knows, for essence: one, plus one per rank of the spell
    assert_eq!(m.caster(EntityId(11)).unwrap().kind, CasterKind::Loremaster);
    let offers = m.lessons(&w, EntityId(11)); assert!(offers.len() >= 8 && offers.windows(2).all(|x| x[0].price.1 <= x[1].price.1), "{offers:?}");
    let pick = offers.iter().find(|l| l.ok && l.rank >= 2).expect("something worth paying for").clone(); assert_eq!(pick.price, (Thing::item(Sym::new("essence")), 1 + pick.rank as u16));
    let h = m.hint(&w, pick.spell).unwrap(); assert!(h.teacher == "Mother Osk" && h.name == pick.name && h.how.contains("pay for a lesson"), "{h:?}");
    let mut ops = Vec::new(); let e = m.buy_lesson(&w, EntityId(11), pick.spell, 0, &mut ops).unwrap_err(); assert!(e.contains("Mother Osk wants") && e.contains("essence") && ops.is_empty(), "{e}");
    let s = m.buy_lesson(&w, EntityId(11), pick.spell, 9, &mut ops).unwrap(); w.apply(&ops); assert_eq!(w.items, vec![(false, Sym::new("essence"), pick.price.1)]);
    let h = m.hint(&w, s.key).unwrap(); assert!(h.known && !h.castable && h.how.contains(&format!("needs rank {}", pick.rank)) || h.castable, "{h:?}"); assert_eq!(m.lore(s.key).source, Source::Lesson);
    assert!(m.buy_lesson(&w, EntityId(11), pick.spell, 9, &mut ops).is_err(), "not twice"); assert_eq!(m.standing(EntityId::PLAYER, EntityId(11)), 1, "she remembers a paying pupil");
    assert!(m.lessons(&w, EntityId(12)).is_empty() && m.lessons(&w, EntityId::PLAYER).is_empty());
}
#[test]
fn a_villager_asks_pays_and_remembers() {
    // Ilsa is hurt and Mother Osk is near: Ilsa asks, Osk casts, Ilsa pays
    let mut w = Mock::new(); w.ents.push(ent(11, Kinds::VILLAGER, "osk", -5.5, 4.5, &[(Prop::Magic, 80)])); w.ents.push(ent(13, Kinds::VILLAGER, "ilsa", -3.5, -2.5, &[]));
    let mut m = player(&w, 0); m.set_name(EntityId(11), "Mother Osk"); m.set_name(EntityId(13), "Ilsa"); w.run(&mut m, 120); w.ent_mut(13).hp_pct = 40;
    assert!(m.casters.get(&11).unwrap().book.iter().any(|s| s.tags.contains(&Sym::new("heal"))), "a loremaster's book has a healing spell");
    let mut ops = Vec::new(); let mut done = 0;
    for _ in 0..1200 { w.tick += 1; ops.clear(); m.step(&w, &[], &mut ops); w.apply(&ops); for c in m.take_npc_casts() { if c.plan.rules.iter().any(|r| r.effects.iter().any(|e| matches!(e, Effect::Heal { .. }))) { w.ent_mut(13).hp_pct = 100; done += 1; } } }
    let d = &m.deals()[0]; assert_eq!((d.client, d.magician, d.want, d.state, d.pay), (EntityId(13), EntityId(11), Sym::new("heal"), DealState::Done, Thing::item(Sym::new("egg")))); assert!(d.price >= 2 && d.words.starts_with("Mother Osk, it hurts"), "{d:?}");
    assert_eq!((done, m.stats.deals, m.standing(EntityId(13), EntityId(11))), (1, 1, 1)); assert!(m.log().iter().any(|l| l.contains("Ilsa paid Mother Osk") && l.contains("egg")), "{:?}", m.log());
    assert!(m.log().iter().any(|l| l.contains("Mother Osk: \"As agreed.\"")));
    // nobody else to ask: Bram asks the player, who knows Mend Flesh
    let mut w = Mock::new(); w.ents.push(ent(12, Kinds::VILLAGER, "bram", 3.5, -4.5, &[])); let mut m = player(&w, 0); m.set_name(EntityId(12), "Bram");
    m.learn(&w, EntityId::PLAYER, &w.reg.spell(Sym::new("mend_flesh")).unwrap().clone()); w.ent_mut(12).hp_pct = 30; w.run(&mut m, 400);
    let d = m.deals()[0].clone(); assert_eq!((d.magician, d.state), (EntityId::PLAYER, DealState::Open)); assert!(d.words.starts_with("You there, it hurts") && w.toasts.iter().any(|t| t.starts_with("Bram asks a favour")), "{d:?}");
    // botch it first: the spell lands on the caster. Bram is angry, does not pay, and will not ask again
    m.rig = Some((0, 60)); w.cast(&mut m, "mend_flesh", BlockPos::new(3, GROUND, -5), 12);
    assert_eq!(m.deals()[0].state, DealState::Botched); assert!(w.items.is_empty()); assert_eq!((m.grudge(EntityId(12), EntityId::PLAYER), m.standing(EntityId(12), EntityId::PLAYER), m.stats.botched), (30, -2, 1));
    w.run(&mut m, 3000); assert_eq!(m.deals().len(), 1, "once bitten");
    // a different village, done properly: paid in eggs
    let mut w = Mock::new(); w.ents.push(ent(12, Kinds::VILLAGER, "bram", 3.5, -4.5, &[])); let mut m = player(&w, 0); m.set_name(EntityId(12), "Bram"); w.ent_mut(12).hp_pct = 30;
    m.learn(&w, EntityId::PLAYER, &w.reg.spell(Sym::new("mend_flesh")).unwrap().clone()); w.run(&mut m, 400); let price = m.deals()[0].price;
    m.rig = Some((99, 1)); let p = w.cast(&mut m, "mend_flesh", BlockPos::new(3, GROUND, -5), 12); assert!(p.clean); assert_eq!(w.items, vec![(true, Sym::new("egg"), price)]); assert_eq!(m.deals()[0].state, DealState::Done);
    assert!(m.caster(EntityId::PLAYER).unwrap().renown >= 2);
    // a request nobody answers lapses
    let mut w = Mock::new(); w.ents.push(ent(12, Kinds::VILLAGER, "bram", 3.5, -4.5, &[])); let mut m = player(&w, 0); m.learn(&w, EntityId::PLAYER, &w.reg.spell(Sym::new("mend_flesh")).unwrap().clone()); w.ent_mut(12).hp_pct = 30;
    w.run(&mut m, tune::DEAL_WAIT + 900); assert_eq!(m.deals()[0].state, DealState::Lapsed);
}
#[test]
fn grudges_become_curses_and_the_player_can_hire() {
    let mut w = Mock::new(); w.ents.push(ent(10, Kinds::VILLAGER, "pell", 6.5, 2.5, &[(Prop::Magic, 35)])); w.ents.push(ent(12, Kinds::VILLAGER, "bram", 3.5, -4.5, &[])); w.ents.push(ent(21, Kinds::CREATURE, "wolf", 30.5, 30.5, &[]));
    let mut m = player(&w, 0); m.set_name(EntityId(10), "Pell"); m.set_name(EntityId(12), "Bram"); w.run(&mut m, 120);
    // magic sees who hurt whom
    let mut ops = Vec::new(); w.tick += 1; m.step(&w, &[Event { tick: w.tick, pos: here(), actor: EntityId(21), kind: EventKind::Hurt { who: EntityId(12), species: Sym::NONE, amount: 3, kind: DamageKind::Pierce } }], &mut ops);
    assert_eq!((m.grudge(EntityId(12), EntityId(21)), m.grudge(EntityId(21), EntityId(12))), (25, 0));
    // Pell holds something against Bram, and knows Wither
    let mut wither = w.reg.spell(Sym::new("wither")).unwrap().clone(); glyphs::compile(&mut wither); let c = m.casters.get_mut(&10).unwrap(); c.practised.push(Glyphs::of(&wither).hash()); c.practised.sort_unstable(); c.book.push(wither); c.sway = 30;
    m.set_grudge(EntityId(10), EntityId(12), 80); m.rig = Some((99, 1)); let mut cursed = None;
    for _ in 0..400 { w.tick += 1; ops.clear(); m.step(&w, &[], &mut ops); w.apply(&ops); for c in m.take_npc_casts() { if c.plan.hits.iter().any(|h| h.who == EntityId(12)) { cursed = Some(c.plan); } } }
    let plan = cursed.expect("Pell curses Bram"); assert!(matches!(plan.rules[0].effects[0], Effect::ModProp { who: Who::Target, prop: Prop::Decay, op: Math::Add, .. }), "{:?}", plan.rules);
    assert!(m.log().iter().any(|l| l.contains("Pell: \"I have not forgotten.\""))); assert_eq!(m.grudge(EntityId(10), EntityId(12)), 40, "a curse settles most of it");
    // hire Pell: paid up front in eggs, done on his next turn
    let key = m.caster(EntityId(10)).unwrap().book.iter().find(|s| s.form == SpellForm::Self_ || s.form == SpellForm::Touch).map(|s| s.key).unwrap(); m.casters.get_mut(&10).unwrap().sway = 30;
    let e = m.hire(&w, EntityId(10), key, EntityId(12), 0, &mut ops).unwrap_err(); assert!(e.contains("Pell wants") && e.contains("egg"), "{e}");
    ops.clear(); let price = m.hire(&w, EntityId(10), key, EntityId(12), 9, &mut ops).unwrap(); w.apply(&ops); assert_eq!(w.items, vec![(false, Sym::new("egg"), price)]);
    assert!(m.hire(&w, EntityId(10), key, EntityId(12), 9, &mut ops).is_err(), "one job at a time"); w.run(&mut m, 400);
    let d = m.deals().iter().find(|d| d.client == EntityId::PLAYER).unwrap(); assert_eq!(d.state, DealState::Done, "{:?}", m.log()); assert!(m.log().iter().any(|l| l.contains("did the job you paid")));
}
#[test]
fn magicians_out_of_sight_leave_traces() {
    let run = |days: u64| {
        let mut w = Mock::new(); w.ents.push(ent(10, Kinds::VILLAGER, "pell", 6.5, 2.5, &[(Prop::Magic, 35)])); w.ents.push(ent(11, Kinds::VILLAGER, "osk", -5.5, 4.5, &[(Prop::Magic, 80)]));
        let mut m = MagicState::new(&w.set); m.set_name(EntityId(10), "Pell"); m.set_name(EntityId(11), "Mother Osk"); w.run(&mut m, 120); assert_eq!(m.casters().count(), 2);
        // the player walks 2 km away; the magicians stay home
        w.ent_mut(1).pos = Vec3::new(2000.5, GROUND as f32, 0.5); let before = m.stats.casts;
        let mut peak = 0; let mut ops = Vec::new(); let mut worst = std::time::Duration::ZERO;
        for _ in 0..days * 24_000 { w.tick += 1; ops.clear(); let t = std::time::Instant::now(); m.step(&w, &[], &mut ops); worst = worst.max(t.elapsed()); w.apply(&ops); assert!(m.take_npc_casts().is_empty(), "no rules run for casts nobody is near"); peak = peak.max(m.strain(BlockPos::new(6, GROUND, 2))); }
        (m.stats, m.stats.casts - before, peak, w.laws.len(), m.log().to_vec(), m.casters().count(), worst, m.scars().count(), m.save())
    };
    let (stats, casts, peak, laws, log, known, worst, _, bytes) = run(3);
    println!("3 days out of sight: {stats:?}, {laws} laws, home strain peaked at {peak}, worst step {:.0} us", worst.as_secs_f64() * 1e6); for l in log.iter().filter(|l| l.contains("Far off")).take(12) { println!("{l}"); }
    assert_eq!(known, 2, "magicians are not forgotten when they are out of sight"); assert_eq!(stats.far, casts); assert!((20..=120).contains(&casts), "about one turn in three, every minute each: {casts}");
    assert!(peak >= 5, "their home air shows they have been at it: {peak}"); assert!(laws >= 1, "held spells and lasting mistakes are real laws"); assert!(log.iter().any(|l| l.starts_with("[day") && l.contains("Far off, ")));
    assert!(stats.miscasts >= 1 && stats.clean > stats.miscasts, "{stats:?}"); assert_eq!(run(3).8, bytes, "deterministic");
}
