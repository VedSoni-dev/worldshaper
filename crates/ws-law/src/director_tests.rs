//! Director tests on a mock world: a flat valley, a village, a few herds and a scripted player.
//! `cargo test --release -p ws-law director -- --nocapture` prints numbers; the ignored `stories` test prints five-hour stories.
use super::*;
use crate::LawState;
use std::collections::BTreeMap;

const HOUR: u64 = 72_000;
const HOME: BlockPos = BlockPos::new(200, 64, 200);
const VILLAGE: BlockPos = BlockPos::new(8, 64, 8);
const FOREST: BlockPos = BlockPos::new(300, 64, 10);
const MINE: BlockPos = BlockPos::new(10, 40, 300);
const WILD: BlockPos = BlockPos::new(-260, 64, 90);
const TOWER: BlockPos = BlockPos::new(120, 64, -200);
const POND: BlockPos = BlockPos::new(150, 64, -60);
const FAR: BlockPos = BlockPos::new(1200, 64, 1200);

struct Mock { tick: u64, s: WorldSettings, reg: Registry, ents: Vec<EntityInfo>, laws: Vec<Law>, bases: Vec<(BlockPos, u16, u32)>, counts: BTreeMap<Sym, u32> }
impl Mock {
    fn player(&self) -> BlockPos { BlockPos::from_vec(self.ents[0].pos) }
    fn ent(id: u32, kind: Kinds, species: Sym, at: BlockPos, props: Props) -> EntityInfo { EntityInfo { id: EntityId(id), kind, species, pos: at.center(), hp_pct: 100, hunger_pct: 100, goal: GoalKind::Idle, target: EntityId::NONE, props, flags: 0, owner: EntityId::NONE } }
}
impl WorldRead for Mock {
    fn tick(&self) -> u64 { self.tick }
    fn seed(&self) -> u64 { self.s.seed }
    fn settings(&self) -> &WorldSettings { &self.s }
    fn registry(&self) -> &Registry { &self.reg }
    /// Bases are plank boxes with a crate and a bedroll in the middle.
    fn cell(&self, p: BlockPos) -> Cell {
        for b in &self.bases { let (dx, dy, dz) = (p.x - b.0.x, p.y - b.0.y, p.z - b.0.z);
            if dx == 0 && dy == 0 && dz == 0 { return Cell::new(self.reg.block_id(sym!("crate"))); }
            if dx == 1 && dy == 0 && dz == 0 { return Cell::new(self.reg.block_id(sym!("bedroll"))); }
            if dx.abs() <= b.1 as i32 && dz.abs() <= b.1 as i32 && (0..5).contains(&dy) && (dx + dz) % 2 == 0 { return Cell::new(self.reg.block_id(sym!("plank"))); } }
        Cell::AIR
    }
    fn loaded(&self, p: BlockPos) -> bool { flat2(p, self.player()) <= 160 * 160 }
    fn light(&self, _p: BlockPos) -> u8 { 12 }
    fn surface_y(&self, x: i32, z: i32) -> Option<i32> { self.loaded(BlockPos::new(x, 64, z)).then_some(64) }
    fn biome(&self, _x: i32, _z: i32) -> Sym { sym!("home_valley") }
    fn near(&self, p: glam::Vec3, r: f32, max: usize, out: &mut Vec<EntityInfo>) {
        let at = out.len(); out.extend(self.ents.iter().filter(|e| e.pos.distance_squared(p) <= r * r).copied());
        out[at..].sort_by(|a, b| a.pos.distance_squared(p).total_cmp(&b.pos.distance_squared(p)).then(a.id.cmp(&b.id))); out.truncate(at + max);
    }
    fn entity(&self, id: EntityId) -> Option<EntityInfo> { self.ents.iter().find(|e| e.id == id).copied() }
    fn time_of_day(&self) -> f32 { let d = self.s.ticks_per_day(); (self.tick % d) as f32 / d as f32 }
    fn weather(&self) -> WeatherKind { WeatherKind::Clear }
    fn laws(&self) -> &[Law] { &self.laws }
    fn dial(&self, _d: Dial) -> u32 { 100 }
    fn bases(&self) -> &[(BlockPos, u16, u32)] { &self.bases }
    fn count_species(&self, s: Sym) -> u32 { self.counts.get(&s).copied().unwrap_or(0) }
}

/// One event going Active, with what the rails must have seen.
#[derive(Clone, Debug)]
struct Fired { tick: u64, template: Sym, kind: EvKind, tier: EvTier, harmful: bool, warned: u32, need: u32, faded: bool, scale: u8, hp: u8, since_death: Option<u64>, key: u64 }
#[derive(Default)]
struct Log { retired: u32, gifts: u32, villagers: u32, blocks: Vec<(u64, BlockPos, Sym, bool)>, spawned: u32, speeches: Vec<(u64, String)>, proposals: Vec<Law>, stamps: Vec<(Sym, BlockPos)>, fired: Vec<Fired>, max_temp: usize, max_inst: usize, refused: u32 }

struct Sim { w: Mock, law: LawState, dir: Director, inbox: Vec<Event>, next_law: u32, next_ent: u32, log: Log, bot: Bot, nanos: Vec<u32>, time: bool }
impl Sim {
    fn new(seed: u64, kind: DirectorKind, profile: Profile) -> Sim {
        let mut s = WorldSettings { seed, director: kind, ..Default::default() }; s.sanitize();
        let mut reg = ws_content::content().registry.clone();
        // The player's own invention, for the creation templates.
        reg.insert(Creation::Species(SpeciesDef { key: sym!("glass_hen"), name: "Glass hen".into(), plural: "Glass hens".into(), tags: vec![sym!("bird")], props: Props::of(&[(Prop::Alive, 20), (Prop::Brittle, 80), (Prop::Glow, 60), (Prop::Speed, 40), (Prop::Curious, 70)]), origin: Origin::Player { parents: vec![], words: "a hen made of glass".into() }, ..Default::default() }), true);
        reg.rebuild(&[]);
        let mut ents = vec![Mock::ent(1, Kinds::PLAYER, Sym::NONE, VILLAGE, Props::EMPTY)];
        let people = &ws_content::content().villagers;
        for i in 0..12u32 { let key = people.get(i as usize).map(|v| v.key).unwrap_or(Sym::new(&format!("neighbour_{i}"))); ents.push(Mock::ent(100 + i, Kinds::VILLAGER, key, BlockPos::new(2 + (i as i32 % 4) * 5, 64, 2 + (i as i32 / 4) * 5), Props::EMPTY)); }
        let mut herd = |id: u32, sp: Sym, at: BlockPos, n: u32| { let props = reg.species(sp).map(|d| d.props).unwrap_or_default(); for k in 0..n { ents.push(Mock::ent(id + k, Kinds::CREATURE, sp, at.offset(k as i32 * 3, 0, 4), props)); } };
        herd(200, sym!("woolback"), HOME.offset(30, 0, 0), 4); herd(210, sym!("wolf"), WILD.offset(10, 0, 10), 3); herd(220, sym!("longear"), FOREST.offset(8, 0, 8), 4); herd(230, sym!("branchdeer"), WILD.offset(-20, 0, 0), 2);
        let counts = reg.species.iter().map(|d| (d.key, 6)).collect();
        let w = Mock { tick: 0, s: s.clone(), reg, ents, laws: vec![], bases: vec![], counts };
        Sim { w, law: LawState::new(&s), dir: Director::new(&s), inbox: vec![], next_law: 1, next_ent: 1000, log: Log::default(), bot: Bot { seed, profile, ..Default::default() }, nanos: vec![], time: false }
    }
    fn run(&mut self, ticks: u64) { for _ in 0..ticks { self.step(); } }
    fn step(&mut self) {
        let tick = self.w.tick; let mut events = std::mem::take(&mut self.inbox);
        let mut bot = std::mem::take(&mut self.bot); bot.act(self, &mut events); self.bot = bot;
        for l in &mut self.w.laws { if l.status == LawStatus::Active && l.expires.is_some_and(|e| e <= tick) { l.status = LawStatus::Expired; events.push(Event { tick, pos: BlockPos::default(), actor: EntityId::NONE, kind: EventKind::LawChanged { law: l.id, status: LawStatus::Expired } }); } }
        let mut ops = Vec::new();
        if self.time { let t = std::time::Instant::now(); self.dir.step(&self.w, &self.law, &events, &mut ops); self.nanos.push(t.elapsed().as_nanos().min(u32::MAX as u128) as u32); } else { self.dir.step(&self.w, &self.law, &events, &mut ops); }
        let lib = library();
        for i in &self.dir.instances { if i.stage == Stage::Active && i.stage_start == tick && let Some(t) = lib.template(i.template) {
            self.log.fired.push(Fired { tick, template: t.id, kind: t.kind, tier: t.tier, harmful: t.is_harmful(), warned: i.warned_ticks, need: omen_need(t, &persona(i.persona)), faded: i.faded, scale: i.scale, hp: self.w.ents[0].hp_pct, since_death: self.dir.deeds.last_death.map(|d| tick - d), key: i.bind_key }); } }
        self.log.max_inst = self.log.max_inst.max(self.dir.instances.len());
        for op in ops { self.apply(op); }
        self.log.max_temp = self.log.max_temp.max(self.w.laws.iter().filter(|l| l.status == LawStatus::Active && l.expires.is_some() && l.tags.contains(&sym!("director"))).count());
        self.w.tick += 1;
    }
    /// What ws-sim would do with the Director's ops, kept simple: laws are accepted unless the key is live, entries go to the real book.
    fn apply(&mut self, op: Op) {
        let tick = self.w.tick;
        match op {
            Op::Record(e) => { self.law.record(*e); }
            Op::ProposeLaw(mut l) => {
                assert!(validate::law(&mut l, &self.w.reg).is_ok(), "director proposed an invalid law {}", l.key);
                assert!(l.cause.kind != CauseKind::Origin && (!l.cause.counts.is_empty() || !l.cause.from.is_empty()), "law {} without a cause", l.key);
                self.log.proposals.push((*l).clone());
                if self.w.laws.iter().any(|x| x.key == l.key && x.status == LawStatus::Active) { self.log.refused += 1; return; }
                l.id = LawId(self.next_law); self.next_law += 1;
                self.inbox.push(Event { tick, pos: l.cause.at, actor: EntityId::NONE, kind: EventKind::LawBorn { law: l.id, key: l.key } });
                self.w.laws.push(*l);
            }
            Op::Register(c) => { let mut c = *c; assert!(validate::creation(&mut c, &self.w.reg).is_ok()); let key = c.thing().key; assert!(self.w.reg.insert(c, true)); self.w.reg.rebuild(&[]); self.w.counts.entry(key).or_insert(0); }
            Op::Spawn { species, at, count, .. } => {
                assert!(self.w.reg.species_ix.contains_key(&species), "spawn of unknown species {species}");
                assert!(flat2(at, self.w.player()) >= 48 * 48 && rails::in_base(&self.w.bases, at, 0).is_none(), "founders too close");
                *self.w.counts.entry(species).or_insert(0) += count as u32; self.log.spawned += count as u32;
                let props = self.w.reg.species(species).map(|d| d.props).unwrap_or_default();
                if self.w.ents.len() < 80 { self.w.ents.push(Mock::ent(self.next_ent, Kinds::CREATURE, species, at, props)); self.next_ent += 1; }
            }
            Op::SetBlock { at, to, soft } => { assert!(self.w.reg.block_ix.contains_key(&to)); self.log.blocks.push((tick, at, to, soft)); }
            Op::Stamp { structure, at, .. } => { assert!(self.w.reg.structure_ix.contains_key(&structure), "stamp of unknown structure"); assert!(rails::in_base(&self.w.bases, at, 0).is_none()); self.log.stamps.push((structure, at)); }
            Op::Speech { text, .. } => self.log.speeches.push((tick, text)),
            Op::GiveItem { to, thing, count } => { assert!(to == EntityId::PLAYER && self.w.reg.exists(thing) && count > 0); self.log.gifts += count as u32; }
            Op::SpawnVillager(v) => { assert!(!v.name.is_empty() && !v.bio.is_empty() && v.key.is_some(), "a stranger without a name"); self.log.villagers += 1; let at = BlockPos::new(v.home.0, v.home.1, v.home.2); self.w.ents.push(Mock::ent(self.next_ent, Kinds::VILLAGER, sym!("villager"), at, Props::EMPTY)); self.next_ent += 1; }
            Op::Emit(e) => self.inbox.push(*e),
            Op::Retire(t) => { assert!(self.w.reg.exists(t)); self.log.retired += 1; }
            Op::Kill { .. } | Op::Hurt { .. } | Op::Explode { .. } | Op::Ignite { .. } => panic!("the Director never hurts anything directly"),
            _ => {}
        }
    }
    fn revert(&mut self, id: LawId) { if let Some(l) = self.w.laws.iter_mut().find(|l| l.id == id) { l.status = LawStatus::Reverted; } self.inbox.push(Event { tick: self.w.tick, pos: BlockPos::default(), actor: EntityId::PLAYER, kind: EventKind::LawChanged { law: id, status: LawStatus::Reverted } }); }
    /// Entries the player caused (not the authored prehistory).
    fn story(&self) -> impl Iterator<Item = &HistoryEntry> { self.law.history.iter().filter(|e| !matches!(e.cause.kind, CauseKind::Origin | CauseKind::Setting)) }
    fn count_kind(&self, k: EvKind) -> usize { self.log.fired.iter().filter(|f| f.kind == k).count() }
    fn force(&mut self, id: &str) -> bool {
        let lib = library(); let Some(i) = lib.index(Sym::new(id)) else { return false };
        let Some(b) = self.dir.bind(&self.w, &lib.templates[i]) else { return false };
        if !b.has_cause() { return false; } self.dir.seed(&self.w, i, b, true); true
    }
    fn print_story(&self, title: &str) -> String {
        let day = self.w.s.ticks_per_day(); let mut out = format!("\n================ {title} ================\n");
        for e in self.story() {
            let (d, t) = ((e.tick + day / 4) / day + 1, (e.tick % day) * 24 * 60 / day); let clock = (t + 6 * 60) % (24 * 60);
            out += &format!("[day {d} {:02}:{:02}] {:<9} {}\n      {}\n", clock / 60, clock % 60, e.kind.label(), e.title, e.text);
            if let Some(b) = &e.believed { out += &format!("      they say: {b}\n"); }
            if !matches!(e.kind, EntryKind::Omen | EntryKind::Rumor) { out += &format!("      because: {} {:?} from {:?}\n", e.cause.line, e.cause.counts, e.cause.from.iter().map(|x| x.0).collect::<Vec<_>>()); }
        }
        let f = &self.log.fired; let n = |k| f.iter().filter(|x| x.kind == k).count();
        out += &format!("-- {} events: {} species, {} feuds, {} disasters, {} miracles, {} legends; {} faded; title: {:?}; species made {}; laws proposed {}\n", f.len(), n(EvKind::Species), n(EvKind::Feud), n(EvKind::Disaster), n(EvKind::Miracle), n(EvKind::Legend), f.iter().filter(|x| x.faded).count(), self.dir.title, self.dir.species_made, self.log.proposals.len());
        let mut by: BTreeMap<&str, usize> = BTreeMap::new(); for x in f { *by.entry(x.template.as_str()).or_default() += 1; }
        out += &format!("-- by template: {by:?}\n");
        out
    }
}

// ---------- the scripted player ----------
#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Do { #[default] Idle, Fell, Replant, Mine, Build, Hunt, HuntPred, Farm, Gift, Trade, Preach, Magic, Create, Water, Burn, Away, Steal, Feed, Loud }
const ALL: [Do; 18] = [Do::Fell, Do::Build, Do::Hunt, Do::Gift, Do::Mine, Do::Farm, Do::Preach, Do::HuntPred, Do::Magic, Do::Create, Do::Feed, Do::Water, Do::Trade, Do::Burn, Do::Replant, Do::Steal, Do::Away, Do::Loud];
#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Profile { #[default] Idle, Busy, Life, Only(Do) }
const SESSION: u64 = 3000;
#[derive(Default)]
struct Bot { seed: u64, profile: Profile, deaths: bool, built: u32, believers: u8, preached: u32, revert: Option<EvKind>, reverted: u32, revert_ticks: Vec<u64>, stay: Option<BlockPos>, hurt_until: u64 }
impl Bot {
    fn doing(&self, tick: u64) -> Do {
        let session = tick / SESSION;
        match self.profile { Profile::Idle => Do::Idle, Profile::Only(d) => d, Profile::Busy => ALL[session as usize % ALL.len()],
            // A life: stretches of the same work, with habits that depend on the seed.
            Profile::Life => { let mut r = Rng::new(self.seed, session / 2, 7, 1); let habit = ALL[(rng::hash2(self.seed, 99) % 6) as usize]; if r.below(100) < 22 { habit } else if r.below(100) < 6 { Do::Idle } else { ALL[r.below(ALL.len() as u32) as usize] } } }
    }
    fn act(&mut self, sim: &mut Sim, out: &mut Vec<Event>) {
        let tick = sim.w.tick; let what = self.doing(tick); let t = tick % SESSION;
        let at = self.stay.unwrap_or(match what { Do::Idle | Do::Gift | Do::Trade | Do::Preach | Do::Steal => VILLAGE, Do::Fell | Do::Replant | Do::Burn => FOREST, Do::Mine => MINE, Do::Build | Do::Create | Do::Feed => HOME, Do::Farm => HOME.offset(14, 0, 14), Do::Hunt | Do::HuntPred | Do::Loud => WILD, Do::Magic => TOWER, Do::Water => POND, Do::Away => FAR });
        sim.w.ents[0].pos = at.center();
        let me = EntityId::PLAYER; let mut ev = |kind: EventKind| out.push(Event { tick, pos: at, actor: me, kind });
        let v = |i: u32| EntityId(100 + i); let bread = Thing::item(sym!("bread"));
        if self.deaths && t == 0 && (tick / SESSION) % 17 == 9 { ev(EventKind::PlayerDied { kind: DamageKind::Fall }); self.hurt_until = tick + 400; }
        sim.w.ents[0].hp_pct = if tick < self.hurt_until { 20 } else if what == Do::HuntPred && t % 1000 < 150 { 60 } else { 100 };
        match what {
            Do::Idle => if t.is_multiple_of(600) { ev(EventKind::IdleFor { ticks: 600 }) },
            Do::Fell => if t.is_multiple_of(60) { ev(EventKind::TreeFelled { tree: sym!("paleleaf"), logs: 5 }) },
            Do::Replant => if t.is_multiple_of(60) { ev(EventKind::Planted { crop: sym!("paleleaf_sapling") }) },
            Do::Mine => if t.is_multiple_of(6) { ev(EventKind::BlockBroken { block: sym!("stone") }) },
            Do::Build => if t.is_multiple_of(8) { ev(EventKind::BlockPlaced { block: sym!("plank") }); self.built += 1; if self.built >= 40 { sim.w.bases = vec![(HOME, 10, self.built)]; } },
            Do::Hunt => if t.is_multiple_of(250) { let sp = [sym!("longear"), sym!("branchdeer"), sym!("woolback")][(tick / 250 % 3) as usize]; if let Some(c) = sim.w.counts.get_mut(&sp) { *c = c.saturating_sub(1).max(1); } ev(EventKind::Killed { who: EntityId(5000 + tick as u32), species: sp }) },
            Do::HuntPred => if t.is_multiple_of(300) { ev(EventKind::Killed { who: EntityId(5000 + tick as u32), species: sym!("wolf") }) },
            Do::Farm => { if t.is_multiple_of(30) { ev(EventKind::Planted { crop: if self.seed.is_multiple_of(3) && t.is_multiple_of(150) { sym!("knobroot_crop") } else { sym!("hullgrain_crop") } }) }
            if t.is_multiple_of(45) { ev(EventKind::Harvested { crop: sym!("hullgrain_crop") }) } }
            Do::Gift => if t.is_multiple_of(300) { ev(EventKind::Gave { to: v(1), thing: bread, count: 1 }) },
            Do::Trade => if t.is_multiple_of(250) { ev(EventKind::Traded { with: v(3), thing: bread }) },
            Do::Preach => {
                if t.is_multiple_of(400) { self.preached += 1; let text = if self.preached > 14 && self.preached.is_multiple_of(5) { "the moon is only a stone, I was wrong" } else { "the moon is a lantern someone forgot to put out" }; ev(EventKind::ClaimMade { topic: sym!("moon"), text: text.into(), believed: 1 }) }
                if t % 600 == 300 { self.believers = (self.believers + 1).min(10); out.push(Event { tick, pos: at, actor: EntityId::NONE, kind: EventKind::ConvictionSpread { topic: sym!("moon"), text: "the moon is a lantern someone forgot to put out".into(), holders: self.believers, of: 12 } }); }
            }
            Do::Magic => { if t.is_multiple_of(40) { ev(EventKind::Cast { spell: sym!("spark"), clean: true }) }
            if t % 700 == 350 { ev(EventKind::Miscast { spell: sym!("spark"), severity: 2 }) } }
            Do::Create => if t % 500 == 250 { ev(EventKind::Created { thing: Thing::creature(sym!("glass_hen")), how: Verb::Fuse, words: "a hen made of glass".into() }) },
            Do::Water => if t.is_multiple_of(20) { ev(EventKind::BlockPlaced { block: sym!("water") }) },
            Do::Burn => if t % 500 == 100 { ev(EventKind::Ignited { block: sym!("tall_grass") }) },
            Do::Away => if t.is_multiple_of(200) { ev(EventKind::Moved { meters: 40 }) },
            Do::Steal => if t == 100 { ev(EventKind::Stole { from: v(4), thing: bread }) },
            Do::Feed => if t.is_multiple_of(200) { ev(EventKind::Fed { who: EntityId(200), species: sym!("woolback"), item: sym!("hullgrain") }) },
            Do::Loud => if t == 50 { ev(EventKind::Exploded { r: 3 }) },
        }
        // A player who throws back every law of one kind, three times.
        if let Some(k) = self.revert && self.reverted < 3 && let Some(p) = sim.dir.past.iter().find(|p| p.kind == k && p.law.is_some() && !p.reverted) && sim.w.laws.iter().any(|l| Some(l.id) == p.law && l.status == LawStatus::Active) { let id = p.law.unwrap(); self.reverted += 1; self.revert_ticks.push(tick); sim.revert(id); }
    }
}

// ---------- content (design test 10) ----------
#[test]
fn content_parses_and_resolves() {
    let lib = library(); let reg = &ws_content::content().registry;
    assert!(lib.errors.is_empty(), "{} director content errors:\n{}", lib.errors.len(), lib.errors.join("\n"));
    assert!(lib.templates.len() >= 110, "{} templates", lib.templates.len());
    let n = |k| lib.templates.iter().filter(|t| t.kind == k).count();
    println!("templates: {} (species {}, feuds {}, disasters {}, miracles {}, legends {}); families: {:?}", lib.templates.len(), n(EvKind::Species), n(EvKind::Feud), n(EvKind::Disaster), n(EvKind::Miracle), n(EvKind::Legend), { let mut f: BTreeMap<&str, usize> = BTreeMap::new(); for t in &lib.templates { *f.entry(t.family.as_str()).or_default() += 1; } f });
    // Every quarrel has its own words and its own levers.
    for t in lib.templates.iter().filter(|t| t.effects.contains(&EffectDef::StartFeud)) { let fd = t.feud.as_ref().unwrap_or_else(|| panic!("{} has no feud levers", t.id)); assert!(fd.mend.is_some() && fd.worsen.is_some() && fd.profit.is_some() && !fd.reward.is_empty(), "{}", t.id); for part in ["cold.say", "open.t", "open.x", "open.say", "reckoning.t", "reckoning.x", "reckoning.say", "settled.t", "settled.x", "mended.t", "mended.x", "worse.x", "profit.t", "profit.x"] { assert!(lib.has(&format!("{}.{part}", t.id)), "{}.{part} is missing", t.id); } }
    assert_eq!(lib.grammar.get("place.root").map(|a| a.len()), Some(grammar::NAME_TABLE)); assert_eq!(lib.grammar.get("place.adj").map(|a| a.len()), Some(grammar::NAME_TABLE));
    for s in ["person.name", "god.name", "storm.name", "feud.profit.t", "feud.profit.x", "war.profit.x", "t.omen", "t.rumour", "t.warning", "t.said", "t.averted", "x.missed", "warn.base", "add.omen", "wrong.cause", "lore.species", "law.storm.name", "law.storm.text", "c.any", "n.any", "place.adj", "place.feature", "epithet.any", "syllable"] { assert!(lib.has(s), "grammar symbol {s} is missing"); }
    for pre in ["feud", "war"] { for st in ["cold", "open", "reckoning", "settled", "mended"] { for part in ["t", "x", "say"] { assert!(lib.has(&format!("{pre}.{st}.{part}")), "{pre}.{st}.{part}"); } } }
    for ch in Channel::ALL { let c = ch.name().to_ascii_lowercase(); for pre in ["c", "n", "title"] { assert!(lib.has(&format!("{pre}.{c}")), "{pre}.{c}"); } }
    assert_eq!(lib.grammar.get("syllable").map(|a| a.len()), Some(24));
    // Every law body survives validation against the shipped registry once bound.
    for l in &lib.laws {
        let mut b = l.clone(); compose::bind_law(&mut b, if l.tags.contains(&sym!("blight")) { sym!("hullgrain_crop") } else { sym!("wolf") }, sym!("longear"));
        let rules = b.rules.len(); assert!(validate::law(&mut b, reg).is_ok(), "law {} is not valid", l.key); assert_eq!(b.rules.len(), rules, "law {} lost a rule in validation", l.key);
        let mut st = LawState::new(&WorldSettings::default()); b.expires = Some(100); assert!(st.enact(b, 1).is_some(), "ws-law refuses {}", l.key);
    }
    for t in &lib.traits { let mut r = t.rule.clone(); assert!(validate::rule(&mut r, ThingKind::Creature, reg).is_ok(), "trait rule for {:?}", t.prop); }
    for s in &lib.structures { let mut c = Creation::Building(s.clone()); assert!(validate::creation(&mut c, reg).is_ok(), "stamp {}", s.key); for k in s.palette.iter().skip(1) { assert!(reg.block_ix.contains_key(k), "stamp {} uses unknown block {k}", s.key); } }
    for r in &lib.recipes { assert!(reg.species_ix.contains_key(&r.fallback), "recipe {} fallback {}", r.key, r.fallback); }
    for t in &lib.templates { for e in t.effects.iter().chain(&t.aftermath) { match e { EffectDef::Scatter { block, .. } if block.as_str() != "sapling" => assert!(reg.block_ix.contains_key(block), "{}: {block}", t.id), EffectDef::BaseDamage { to } => assert!(reg.block_ix.contains_key(to)), _ => {} } } }
}
#[test]
fn every_symbol_expands_within_its_limit() {
    let lib = library(); let mut worst = (0usize, String::new()); let mut long: BTreeMap<String, String> = BTreeMap::new();
    // Long but plausible slot values.
    let s = grammar::Slots { actor: "Brannoc Tull".into(), victim: "Wessa Quill".into(), species: "branchdeer".into(), species_pl: "branchdeer".into(), other: "shorepinchers".into(), place: "Crooked Deepwood".into(), block: "hullgrain".into(), belief: "the moon is a lantern someone forgot to put out".into(), count: 1284, ago: "12 days ago".into(), title: "the Maker of Odd Things".into(), name: "skittish foundling".into(), event: "The winter the branchdeer were eaten".into(), law: "The long frost at Crooked Deepwood".into(), god: "Old Ysmer of the Lamps".into() };
    for sym in lib.grammar.keys() {
        for id in 0..1000u32 {
            for tone in [Tone::Any, Tone::Grim, Tone::Warm] {
                let out = grammar::render(lib, sym, 0xC0FFEE, id, tone, &s); let n = out.chars().count();
                assert!(!out.is_empty() && !out.contains('{') && !out.contains('}'), "{sym}: {out:?}");
                if n > grammar::limit(sym) || out.ends_with('…') { long.insert(sym.clone(), out.clone()); }
                if n * 240 / grammar::limit(sym) > worst.0 { worst = (n * 240 / grammar::limit(sym), format!("{sym} ({n})")); }
            }
        }
    }
    assert!(long.is_empty(), "{} symbols run past their limit:\n{}", long.len(), long.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n"));
    // Same event, same sentence.
    assert_eq!(grammar::render(lib, "o.di_sinkhole.1", 5, 77, Tone::Grim, &s), grammar::render(lib, "o.di_sinkhole.1", 5, 77, Tone::Grim, &s));
    assert_eq!(grammar::plural("wolf"), "wolves"); assert_eq!(grammar::plural("branchdeer"), "branchdeer"); assert_eq!(grammar::plural("dusk sprite"), "dusk sprites");
    println!("grammar: {} symbols, fullest {}", lib.grammar.len(), worst.1);
}
#[test]
fn names_are_stable_and_distinct() {
    let sim = Sim::new(3, DirectorKind::Balanced, Profile::Idle); let lib = library();
    assert_eq!(grammar::place_name(lib, &sim.w, RegionId { x: 0, z: 0 }), "Wrenfold");
    let a = grammar::place_name(lib, &sim.w, RegionId { x: 2, z: -1 }); assert_eq!(a, grammar::place_name(lib, &sim.w, RegionId { x: 2, z: -1 })); assert!(!a.is_empty() && a != "Wrenfold", "{a}");
    let names: std::collections::BTreeSet<String> = (0..40).map(|i| grammar::place_name(lib, &sim.w, RegionId { x: i, z: i * 3 })).collect(); assert!(names.len() >= 34, "only {} distinct place names in 40", names.len());
    // Neighbours never share a name: every 5 x 5 block of regions is distinct.
    for (cx, cz) in [(0, 0), (40, -17), (-300, 9)] { let mut near = std::collections::BTreeSet::new(); for x in -2..=2 { for z in -2..=2 { near.insert(grammar::place_name(lib, &sim.w, RegionId { x: cx + x, z: cz + z })); } } assert_eq!(near.len(), 25, "{near:?}"); }
    let people: std::collections::BTreeSet<String> = (0..200u64).map(|i| grammar::person_name(lib, 3, i)).collect(); assert!(people.len() >= 190, "only {} distinct names in 200", people.len());
    let gods: std::collections::BTreeSet<String> = (0..40).map(|i| grammar::god_name(lib, 3, Sym::new(&format!("topic_{i}")))).collect(); assert!(gods.len() >= 34, "{gods:?}");
    println!("names: e.g. {:?}; {:?}; {:?}", names.iter().take(6).collect::<Vec<_>>(), people.iter().take(6).collect::<Vec<_>>(), gods.iter().take(5).collect::<Vec<_>>());
    let mut taken = vec![];
    for i in 0..30 { let (k, n) = grammar::species_name(lib, 9, i, &[Prop::Nocturnal, Prop::Fearful], "wolf", &|k| taken.contains(&k)); assert!(k.is_some() && !taken.contains(&k), "{n}"); taken.push(k); }
}

// ---------- determinism (1) ----------
#[test]
fn same_seed_same_story() {
    let run = || { let mut s = Sim::new(42, DirectorKind::Balanced, Profile::Life); s.bot.deaths = true; s.run(HOUR); (s.dir.state_hash(), s.law.history.iter().map(|e| (e.tick, e.title.clone(), e.text.clone())).collect::<Vec<_>>(), s.log.fired.iter().map(|f| (f.tick, f.template)).collect::<Vec<_>>()) };
    let (a, b) = (run(), run());
    assert!(a.0 == b.0 && a.1 == b.1 && a.2 == b.2, "two runs of the same seed differ"); assert!(a.2.len() >= 5, "only {} events in an hour", a.2.len());
    // State survives a save and load.
    let mut s = Sim::new(42, DirectorKind::Balanced, Profile::Life); s.run(20_000);
    let bytes = postcard::to_allocvec(&s.dir).unwrap(); let mut back: Director = postcard::from_bytes(&bytes).unwrap(); back.sanitize(); assert_eq!(back.state_hash(), s.dir.state_hash());
    println!("director state: {} bytes after 20000 ticks, {} live events", bytes.len(), s.dir.instances.len());
}

// ---------- pacing (2) and causes (3) ----------
#[test]
fn idle_and_busy_players_both_get_a_story() {
    for profile in [Profile::Idle, Profile::Busy] {
        let mut s = Sim::new(7, DirectorKind::Balanced, profile); s.run(1200);
        assert!(s.story().count() >= 1, "{profile:?}: nothing by tick 1200");
        s.run(12_000);
        let turn = s.log.fired.iter().find(|f| f.tier >= EvTier::T);
        assert!(turn.is_some() || !s.w.laws.is_empty(), "{profile:?}: no Turn or law by tick 13200");
        println!("{profile:?}: first entry at tick {}, first Turn {:?}", s.story().next().unwrap().tick, turn.map(|f| (f.tick, f.template)));
    }
}
fn check_causes(s: &Sim) {
    let ids: std::collections::BTreeSet<u32> = s.law.history.iter().map(|e| e.id.0).collect();
    for e in s.story() {
        assert!(!e.cause.line.is_empty() && !e.cause.line.contains('{'), "entry {:?} has no cause line", e.title);
        assert!(e.cause.counts.iter().any(|c| c.1 > 0 && !c.0.is_empty()) || !e.cause.from.is_empty(), "entry {:?} has no deed, event or law behind it", e.title);
        for f in &e.cause.from { assert!(ids.contains(&f.0) && *f != e.id, "entry {:?} points at a missing entry {}", e.title, f.0); }
        assert!(!e.title.is_empty() && !e.text.is_empty() && !e.title.contains('{') && !e.text.contains('{'));
    }
    for l in &s.log.proposals { assert!(!l.cause.line.is_empty() && (l.cause.counts.iter().any(|c| c.1 > 0) || !l.cause.from.is_empty()), "law {} has no cause", l.key); }
}
#[test]
fn every_event_has_a_cause_that_exists() {
    for (seed, kind) in [(1u64, DirectorKind::Balanced), (2, DirectorKind::Chaotic), (3, DirectorKind::Tragedian)] {
        let mut s = Sim::new(seed, kind, Profile::Life); s.bot.deaths = true; s.run(2 * HOUR); check_causes(&s);
        assert!(s.story().count() >= 10, "{kind:?}: only {} entries", s.story().count());
    }
}

// ---------- the base rail (4) ----------
fn sinkhole(kind: DirectorKind, at_home: bool) -> Sim {
    let mut s = Sim::new(11, kind, Profile::Only(Do::Mine)); s.w.s.change_wildness_pct = 100;
    // A 200-block base right over the diggings.
    s.w.bases = vec![(MINE.offset(20, 24, 0), 10, 200)]; s.bot.stay = Some(MINE.offset(60, 24, 0));
    s.run(8000); assert!(s.dir.press[Channel::Mine.ix()] >= 70, "mine pressure {}", s.dir.press[Channel::Mine.ix()]);
    assert!(s.force("di_sinkhole"), "sinkhole could not be bound");
    if !at_home { s.bot.profile = Profile::Only(Do::Away); s.bot.stay = None; }
    for _ in 0..40_000 { s.step(); if s.log.fired.iter().any(|f| f.template.as_str() == "di_sinkhole") && s.dir.instances.iter().all(|i| i.template.as_str() != "di_sinkhole") { break; } }
    s
}
#[test]
fn a_base_is_never_ruined_while_its_owner_is_away() {
    let s = sinkhole(DirectorKind::Tragedian, false);
    let f = s.log.fired.iter().find(|f| f.template.as_str() == "di_sinkhole").expect("the sinkhole never came");
    assert!(f.faded && f.scale == 25, "an unseen event must fade: {f:?}");
    let base = s.w.bases[0];
    assert_eq!(s.log.blocks.iter().filter(|b| rails::in_base(&s.w.bases, b.1, 0).is_some()).count(), 0, "base blocks changed while the player was away");
    for l in s.log.proposals.iter().filter(|l| l.tags.contains(&sym!("hazard"))) { assert!(!l.scope.contains(base.0) && matches!(l.scope, LawScope::Sphere { .. }), "hazard law covers the base: {:?}", l.scope); assert!(l.expires.is_some() && l.strength <= 15); }
    assert!(s.log.speeches.iter().any(|(_, t)| !t.is_empty()) || s.dir.past.iter().any(|p| p.missed), "nobody told the player what they missed");
}
#[test]
fn a_fully_warned_upheaval_may_only_scratch_a_base() {
    let s = sinkhole(DirectorKind::Tragedian, true);
    let f = s.log.fired.iter().find(|f| f.template.as_str() == "di_sinkhole").expect("the sinkhole never came");
    assert!(!f.faded && f.warned >= rails::BASE_WARNED && f.warned >= f.need, "{f:?}");
    let base = s.w.bases[0]; let hit: Vec<_> = s.log.blocks.iter().filter(|b| rails::in_base(&s.w.bases, b.1, 0).is_some()).collect();
    let cap = (base.2 * persona(DirectorKind::Tragedian).base_dmg as u32 / 100).min(rails::BASE_BLOCKS) as usize;
    assert!(!hit.is_empty() && hit.len() <= cap, "{} base blocks changed, cap {cap}", hit.len());
    for b in &hit { let d = s.w.reg.block(s.w.cell(b.1).block()); assert!(d.role == BlockRole::None && d.key == sym!("plank"), "touched {} in a base", d.key); }
    for l in s.log.proposals.iter().filter(|l| l.tags.contains(&sym!("hazard"))) { assert!(!l.scope.contains(base.0)); }
    // The same event under a storyteller that never touches bases.
    let g = sinkhole(DirectorKind::Warden, true);
    assert!(g.log.fired.iter().any(|f| f.template.as_str() == "di_sinkhole"));
    assert_eq!(g.log.blocks.iter().filter(|b| rails::in_base(&g.w.bases, b.1, 0).is_some()).count(), 0);
    println!("base rail: {} of {} base blocks changed under Tragedian (cap {cap}), 0 under Warden, warned {} of {}", hit.len(), base.2, f.warned, f.need);
}

// ---------- grace (5) and omen minimums (6) ----------
#[test]
fn harm_respects_grace_and_warnings() {
    let (mut harmful, mut turns, mut faded) = (0, 0, 0);
    for seed in 0..20u64 {
        let kind = [DirectorKind::Balanced, DirectorKind::Tragedian, DirectorKind::Chaotic, DirectorKind::Trickster][seed as usize % 4];
        let mut s = Sim::new(100 + seed, kind, if seed % 2 == 0 { Profile::Busy } else { Profile::Life }); s.bot.deaths = true; s.w.s.change_speed_pct = if seed % 5 == 0 { 300 } else { 100 }; s.run(HOUR);
        for f in &s.log.fired {
            if f.harmful { harmful += 1; assert!(f.tick >= rails::GRACE_START, "harm at tick {}: {f:?}", f.tick); assert!(f.since_death.is_none_or(|d| d >= rails::GRACE_DEATH), "harm {} ticks after a death: {f:?}", f.since_death.unwrap()); assert!(f.hp >= rails::GRACE_HP, "harm at {} % health: {f:?}", f.hp); }
            if f.tier >= EvTier::T { turns += 1; if f.faded { faded += 1; assert_eq!(f.scale, 25); } else { assert!(f.warned >= f.need && f.need >= TIER_OMEN[f.tier.ix()], "not warned enough: {f:?}"); } }
        }
        for l in s.log.proposals.iter().filter(|l| l.tags.contains(&sym!("hazard"))) { assert!(l.expires.is_some(), "a hazard that never ends: {}", l.key); }
        check_causes(&s);
    }
    assert!(harmful >= 5 && turns >= 20, "too little happened to prove anything: {harmful} harmful, {turns} turns");
    println!("grace and omens: {harmful} harmful events and {turns} Turns/Upheavals over 20 seeds x 1 h, {faded} faded, none inside grace, none under-warned");
}

// ---------- personalities (7) ----------
fn five_hours(seed: u64, kind: DirectorKind) -> Sim { let mut s = Sim::new(seed, kind, Profile::Life); s.bot.deaths = true; s.run(5 * HOUR); s }
#[test]
fn personalities_differ_the_way_they_should() {
    let seeds: u64 = std::env::var("DIRECTOR_SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(6);
    let mut table = BTreeMap::new();
    for kind in [DirectorKind::Balanced, DirectorKind::Gentle, DirectorKind::Tragedian, DirectorKind::Trickster, DirectorKind::Silent, DirectorKind::Naturalist] {
        let mut sum = [0usize; 6];
        for seed in 0..seeds {
            let s = five_hours(500 + seed, kind);
            for k in EvKind::ALL { sum[k.ix()] += s.count_kind(*k); }
            sum[5] += s.log.blocks.iter().filter(|b| !b.3 && rails::in_base(&s.w.bases, b.1, 0).is_some()).count();
            if kind == DirectorKind::Silent { assert!(s.log.fired.iter().all(|f| f.kind == EvKind::Legend), "Silent fired {:?}", s.log.fired.iter().find(|f| f.kind != EvKind::Legend)); assert!(s.log.spawned == 0 && s.dir.species_made == 0); }
        }
        println!("{:<11} over {seeds} x 5 h: species {:>3}  feuds {:>3}  disasters {:>3}  miracles {:>3}  legends {:>3}  base blocks {}", kind.label(), sum[0], sum[1], sum[2], sum[3], sum[4], sum[5]);
        table.insert(kind.label(), sum);
    }
    let d = |k: &str| table[k][EvKind::Disaster.ix()];
    assert!(d("Gentle") < d("Storyteller") && d("Storyteller") < d("Tragedian"), "disasters: Gentle {} Storyteller {} Tragedian {}", d("Gentle"), d("Storyteller"), d("Tragedian"));
    assert!(table["Naturalist"][EvKind::Species.ix()] > table["Storyteller"][EvKind::Species.ix()]);
    assert!(table["Gentle"][5] == 0 && table["Trickster"][5] == 0 && table["Silent"][5] == 0, "a gentle storyteller damaged a base");
    assert!(table["Silent"][EvKind::Legend.ix()] > 0);
}

// ---------- veto (8) ----------
#[test]
fn the_director_learns_what_the_player_throws_back() {
    // Species in the hour after the third revert, against the same hour of the untouched run, over eight lives.
    let (mut plain_n, mut veto_n) = (0, 0);
    for seed in 21..29u64 {
        let run = |revert: bool| { let mut s = Sim::new(seed, DirectorKind::Balanced, Profile::Life); if revert { s.bot.revert = Some(EvKind::Species); } s.run(5 * HOUR); s };
        let (plain, vetoed) = (run(false), run(true));
        if vetoed.bot.reverted < 3 { continue; }
        let cut = *vetoed.bot.revert_ticks.last().unwrap();
        let count = |s: &Sim| s.log.fired.iter().filter(|f| f.tick > cut && f.tick <= cut + HOUR && f.kind == EvKind::Species).count();
        plain_n += count(&plain); veto_n += count(&vetoed);
        // A reverted (template, binding) pair stays away for 72000 ticks.
        for p in vetoed.dir.past.iter().filter(|p| p.reverted) { for g in &vetoed.log.fired { assert!(!(g.template == p.template && g.key == p.bind_key && g.tick > p.tick && g.tick < p.tick + 72_000), "{} came back {} ticks after it was thrown back", g.template, g.tick - p.tick); } }
    }
    println!("veto: {plain_n} species in the hour after the third revert when nothing was reverted, {veto_n} when three were");
    assert!(plain_n >= 6 && veto_n * 2 <= plain_n, "species after three reverts: {veto_n} against {plain_n} untouched");
}

// ---------- caps and cost (9) ----------
#[test]
fn caps_hold_at_full_speed_and_wildness() {
    let mut s = Sim::new(77, DirectorKind::Chaotic, Profile::Busy); s.w.s.change_speed_pct = 400; s.w.s.change_wildness_pct = 200; s.bot.deaths = true; s.time = true; s.run(5 * HOUR);
    assert!(s.dir.species_made <= rails::SPECIES_MAX && s.log.max_temp <= rails::TEMP_LAWS as usize && s.log.max_inst <= 13, "species {} temp laws {} instances {}", s.dir.species_made, s.log.max_temp, s.log.max_inst);
    let made: Vec<u64> = s.dir.made.iter().map(|m| m.born).collect(); for w in made.windows(2) { assert!(w[1] - w[0] >= rails::SPECIES_GAP, "two species {} ticks apart", w[1] - w[0]); }
    for l in &s.log.proposals { if let Some(e) = l.expires { assert!(e - l.born <= rails::TEMP_TICKS as u64, "{} lasts {}", l.key, e - l.born); } }
    let bytes = postcard::to_allocvec(&s.dir).unwrap().len();
    let mut all = s.nanos.clone(); all.sort_unstable(); let p = |v: &[u32], q: usize| v[(v.len() - 1) * q / 1000];
    let mut beats: Vec<u32> = s.nanos.iter().enumerate().filter(|(i, _)| matches!(*i as u64 % BEAT, 0 | 20 | 40 | 60 | 80)).map(|(_, n)| *n).collect(); beats.sort_unstable();
    println!("caps: {} events in 5 h at speed 400 / wildness 200: {} species, most temp laws at once {}, most live events {}, state {} bytes", s.log.fired.len(), s.dir.species_made, s.log.max_temp, s.log.max_inst, bytes);
    println!("cost per tick: p50 {} ns, p99 {} ns, p99.9 {} ns, max {} us; beat steps only: p50 {} us, p99 {} us", p(&all, 500), p(&all, 990), p(&all, 999), all[all.len() - 1] / 1000, p(&beats, 500) / 1000, p(&beats, 990) / 1000);
    assert!(p(&all, 990) < 300_000, "p99 {} ns", p(&all, 990)); assert!(p(&beats, 990) < 300_000, "beat p99 {} ns", p(&beats, 990));
    check_causes(&s);
}

// ---------- lifecycle details ----------
#[test]
fn a_counter_deed_averts_and_earns_a_stone() {
    let mut s = Sim::new(5, DirectorKind::Balanced, Profile::Only(Do::Mine)); s.run(8000); assert!(s.force("di_sinkhole"));
    s.run(400); assert!(s.law.history.iter().any(|e| e.kind == EntryKind::Omen), "no omen entry before the event");
    // Twelve supports under the place.
    for _ in 0..12 { s.inbox.push(Event { tick: s.w.tick, pos: MINE, actor: EntityId::PLAYER, kind: EventKind::BlockPlaced { block: sym!("stonework") } }); }
    s.run(300);
    assert!(s.log.fired.iter().all(|f| f.template.as_str() != "di_sinkhole"), "the sinkhole still happened");
    assert!(s.law.history.iter().any(|e| e.kind == EntryKind::Disaster && (e.title.starts_with("Turned aside") || e.title.starts_with("It did not happen"))), "the averted event is not in the book");
    assert!(s.dir.past.iter().any(|p| p.outcome == Outcome::Averted) && s.log.proposals.iter().all(|l| !l.tags.contains(&sym!("hazard"))));
    s.bot.profile = Profile::Idle; s.bot.stay = Some(MINE); assert!(s.force("mi_guardian_stone"), "the stone is not eligible after an averted disaster: {:?}", s.dir.past.iter().map(|p| (p.template, p.outcome, p.entry, p.tags.clone())).collect::<Vec<_>>()); s.run(4000);
    assert!(s.log.stamps.iter().any(|x| x.0 == sym!("guardian_stone")) && s.log.proposals.iter().any(|l| l.key.as_str().starts_with("guardian_ward")), "no stone, no ward");
}
#[test]
fn a_new_species_is_composed_validated_registered_and_spawned() {
    let mut s = Sim::new(9, DirectorKind::Naturalist, Profile::Only(Do::Fell)); s.run(9000);
    assert!(s.force("sp_stump_sprite")); let before = s.w.reg.species.len(); s.bot.profile = Profile::Idle; s.bot.stay = Some(FOREST.offset(0, 0, 30)); s.run(12_000);
    assert_eq!(s.w.reg.species.len(), before + 1, "no species registered");
    let m = &s.dir.made[0]; let d = s.w.reg.species(m.key).unwrap(); let parent = s.w.reg.species(m.parent).unwrap();
    assert!(d.origin == Origin::Director && d.name.to_lowercase().ends_with("sprite") && d.props.get(Prop::Breeds) > 0 && d.rules.len() > parent.rules.len().min(6) && d.habitat.weight == 0 && !d.lore.is_empty(), "{d:?}");
    let mut base = parent.props; base.set(Prop::Breeds, d.props.get(Prop::Breeds)); base.set(Prop::Size, d.props.get(Prop::Size)); assert!(d.props.distance(&base) <= 40 + wildness(&s.w.s) && d.props.distance(&base) > 0);
    assert!((4..=6).contains(&s.w.count_species(m.key)), "{} founders", s.w.count_species(m.key));
    let law = s.w.laws.iter().find(|l| l.key == m.law_key).expect("its law was not proposed"); assert!(law.mods.iter().any(|x| x.prop == Prop::Breeds && x.sel.id == m.key) && law.expires.is_none() && m.law == Some(law.id));
    assert!(s.law.history.iter().any(|e| e.kind == EntryKind::Birth && e.cause.counts.iter().any(|c| c.1 >= 100)), "no birth entry with the logs counted");
    println!("species: {} from {} ({}), changed {:?}", d.name, parent.name, d.lore, d.props.iter().filter(|(p, v)| parent.props.get(*p) != *v).collect::<Vec<_>>());
    // Thrown back: the kind is marked as dying out and the Director learns.
    let id = law.id; s.revert(id); s.run(200); assert!(s.dir.made[0].reverted && s.dir.veto[EvKind::Species.ix()] == 25 && s.log.retired == 1, "a thrown-back kind is retired");
}
fn envy() -> Sim {
    let mut s = Sim::new(4, DirectorKind::Trickster, Profile::Only(Do::Gift));
    for _ in 0..6000 { s.step(); if !s.dir.feuds.is_empty() { break; }
    if s.w.tick == 2500 { assert!(s.force("fe_gift_envy")); } }
    assert_eq!(s.dir.feuds.len(), 1, "no feud: {:?}", s.log.fired); s.bot.profile = Profile::Idle; s
}
fn gift(s: &mut Sim, to: EntityId) { s.inbox.push(Event { tick: s.w.tick, pos: VILLAGE, actor: EntityId::PLAYER, kind: EventKind::Gave { to, thing: Thing::item(sym!("bread")), count: 1 } }); }
#[test]
fn a_feud_escalates_until_the_player_mends_it() {
    let mut s = envy(); let (a, b) = (s.dir.feuds[0].a, s.dir.feuds[0].b); assert!(a == EntityId(101) && b != a && !b.is_none());
    s.run(2 * 3600 + 2400);
    assert!(s.dir.feuds[0].stage >= FeudStage::Open && s.law.history.iter().filter(|e| e.kind == EntryKind::Feud).count() >= 2, "stage {:?}", s.dir.feuds[0].stage);
    // Its own words, not the common ones.
    assert!(s.law.history.iter().any(|e| e.kind == EntryKind::Feud && e.title.contains("says it out loud")), "{:?}", s.law.history.iter().filter(|e| e.kind == EntryKind::Feud).map(|e| &e.title).collect::<Vec<_>>());
    // This quarrel ends with a parcel for the one who was passed over, and that makes the harvest eligible.
    gift(&mut s, b); s.run(200);
    assert!(s.dir.feuds.is_empty() && s.law.history.iter().any(|e| e.title.contains("A parcel for")), "not mended");
    assert!(s.force("mi_golden_harvest")); s.run(3000); assert!(s.log.proposals.iter().any(|l| l.key == sym!("golden_harvest")));
    // Peaceful worlds: feuds stop at Cold, disasters never start.
    let mut p = Sim::new(4, DirectorKind::Tragedian, Profile::Only(Do::Gift)); p.w.s.mode = GameMode::Peaceful; p.run(4000); p.force("fe_gift_envy"); p.bot.profile = Profile::Busy; p.run(HOUR);
    assert!(p.dir.feuds.iter().all(|f| f.stage <= FeudStage::Cold) && p.count_kind(EvKind::Disaster) == 0);
}
#[test]
fn a_feud_can_be_worsened_or_turned_to_profit() {
    // Two more gifts to the favourite: the next stage comes at once, in the quarrel's own words.
    let mut s = envy(); let (a, b) = (s.dir.feuds[0].a, s.dir.feuds[0].b); let stage = s.dir.feuds[0].stage;
    gift(&mut s, a); gift(&mut s, a); s.run(200);
    assert!(s.dir.feuds[0].stage > stage, "gifts to the favourite did not worsen it");
    // Trading with the envious one pays, once, and the book says so.
    let before = s.log.gifts;
    for _ in 0..2 { s.inbox.push(Event { tick: s.w.tick, pos: VILLAGE, actor: EntityId::PLAYER, kind: EventKind::Traded { with: b, thing: Thing::item(sym!("bread")) } }); }
    s.run(200); assert!(s.dir.feuds[0].profited && s.log.gifts > before && s.law.history.iter().any(|e| e.title.contains("buys you off")), "no profit");
    for _ in 0..2 { s.inbox.push(Event { tick: s.w.tick, pos: VILLAGE, actor: EntityId::PLAYER, kind: EventKind::Traded { with: b, thing: Thing::item(sym!("bread")) } }); }
    let again = s.log.gifts; s.run(200); assert_eq!(s.log.gifts, again, "profit paid twice");
}
#[test]
fn legends_show_believed_beside_true() {
    let mut s = Sim::new(8, DirectorKind::Silent, Profile::Busy); s.run(HOUR);
    let legends: Vec<_> = s.law.history.iter().filter(|e| e.kind == EntryKind::Legend && !matches!(e.cause.kind, CauseKind::Origin)).collect();
    assert!(legends.len() >= 2, "{} legends in an hour of Silent", legends.len());
    assert!(legends.iter().any(|e| e.believed.is_some() && !e.cause.from.is_empty()), "no legend with a believed text and a source entry");
    assert!(s.w.laws.iter().all(|l| l.tags.contains(&sym!("legend"))), "Silent enacted {:?}", s.w.laws.iter().map(|l| l.key).collect::<Vec<_>>());
}

#[test]
fn tales_are_told_about_laws_the_director_did_not_make() {
    let mut s = Sim::new(8, DirectorKind::Silent, Profile::Idle); s.run(3000);
    let id = s.law.record(HistoryEntry { tick: s.w.tick, kind: EntryKind::Law, title: "Leaves shiver at the axe".into(), text: "Trees in the valley know an axe when they see one.".into(), cause: Cause { kind: CauseKind::Deed, actor: "you".into(), line: "You felled 34 trees by the river.".into(), at: FOREST, counts: vec![("trees felled".into(), 34)], ..Default::default() }, weight: 60, ..Default::default() });
    s.run(12_000);
    let tale = s.law.history.iter().find(|e| e.kind == EntryKind::Legend && e.cause.from.contains(&id)).expect("no tale about the divergence law");
    assert!(tale.title.contains("Leaves shiver") || tale.text.contains("Leaves shiver"), "{tale:?}");
}

/// `DIRECTOR_SEED=3 cargo test --release -p ws-law stories -- --ignored --nocapture` prints one five-hour story per storyteller.
#[test] #[ignore]
fn stories() {
    let seed: u64 = std::env::var("DIRECTOR_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    for kind in DirectorKind::ALL { let s = five_hours(seed, *kind); check_causes(&s); println!("{}", s.print_story(&format!("{} (seed {seed})", kind.label()))); }
}
