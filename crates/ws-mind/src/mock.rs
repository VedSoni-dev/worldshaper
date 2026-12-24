//! A tiny stand-in for the simulation, so minds can be tested, benchmarked and talked to without a world.
//! Bodies walk straight toward their goals; nothing else is simulated.
use crate::MindState;
use ws_types::glam::Vec3;
use ws_types::*;

pub struct MockWorld {
    pub tick: u64, pub settings: WorldSettings, pub registry: Registry, pub ents: Vec<EntityInfo>, pub laws: Vec<Law>, pub weather: WeatherKind,
    /// (who, at, metres per tick)
    goals: Vec<(EntityId, BlockPos, f32)>,
    /// Events for the next step (things the test did, and events the mind asked to emit).
    pub pending: Vec<Event>,
    /// Everything said so far: (tick, speaker body, text, shown in the talk box).
    pub said: Vec<(u64, EntityId, String, bool)>,
    /// Every non-speech op, for assertions.
    pub ops: Vec<Op>,
    /// When false, unloaded: `entity` answers None for villagers (the far tier).
    pub loaded: bool,
}

fn block(key: &str, name: &str, tags: &[&str], props: &[(Prop, u8)]) -> Creation { Creation::Block(BlockDef { key: Sym::new(key), name: name.into(), tags: tags.iter().map(|t| Sym::new(t)).collect(), props: Props::of(props), ..Default::default() }) }
fn item(key: &str, name: &str, tags: &[&str], props: &[(Prop, u8)]) -> Creation { Creation::Item(ItemDef { key: Sym::new(key), name: name.into(), tags: tags.iter().map(|t| Sym::new(t)).collect(), props: Props::of(props), ..Default::default() }) }
fn species(key: &str, name: &str, plural: &str, tags: &[&str], props: &[(Prop, u8)]) -> Creation { Creation::Species(SpeciesDef { key: Sym::new(key), name: name.into(), plural: plural.into(), tags: tags.iter().map(|t| Sym::new(t)).collect(), props: Props::of(props), ..Default::default() }) }

/// Enough of the base content for villagers to have something to talk about.
pub fn small_registry() -> Registry {
    use Prop::*;
    let mut r = Registry::default();
    r.insert_block_at(BlockId::AIR, BlockDef { key: Sym::new("air"), name: "Air".into(), ..Default::default() });
    for c in [
        block("meadow_turf", "Meadow turf", &["soil", "grass", "natural"], &[(Solid, 100), (Hard, 10)]), block("stone", "Stone", &["stone", "natural"], &[(Solid, 100), (Hard, 60)]),
        block("paleleaf_log", "Paleleaf log", &["wood", "trunk", "natural"], &[(Solid, 100), (Hard, 30), (Value, 4)]), block("plank", "Plank", &["wood", "built"], &[(Solid, 100), (Hard, 25), (Value, 3)]),
        block("fence", "Fence", &["wood", "built"], &[(Solid, 60), (Hard, 20), (Value, 2)]), block("brick", "Brick", &["built"], &[(Solid, 100), (Hard, 50), (Value, 5)]), block("stonework", "Stonework", &["stone", "built"], &[(Solid, 100), (Hard, 65), (Value, 6)]),
        block("mushroom", "Mushroom", &["fungus", "plant"], &[(Edible, 15), (Toxic, 10)]), block("glowcap", "Glowcap", &["fungus", "plant", "light"], &[(Glow, 40), (Toxic, 70), (Edible, 5)]),
        block("torch", "Torch", &["light", "built"], &[(Glow, 80), (Value, 4)]), block("lantern", "Lantern", &["light", "built"], &[(Glow, 90), (Value, 8)]), block("shrine", "Shrine", &["built", "stone"], &[(Solid, 100), (Sacred, 60)]), block("altar", "Altar", &["built", "stone"], &[(Solid, 100), (Sacred, 40)]),
        block("daisy", "Daisy", &["plant", "flower"], &[(Alive, 20)]), block("poppy", "Poppy", &["plant", "flower"], &[(Alive, 20)]), block("bluebell", "Bluebell", &["plant", "flower"], &[(Alive, 20)]), block("hullgrain_crop", "Hullgrain", &["crop", "plant"], &[(Alive, 40)]), block("bell", "Bell", &["built", "metal"], &[(Solid, 100), (Loud, 90)]),
        item("bread", "Flatbread", &["food"], &[(Edible, 30), (Value, 8)]), item("stew", "Stew", &["food"], &[(Edible, 45), (Value, 14)]), item("raw_meat", "Raw meat", &["food", "raw", "meat"], &[(Edible, 20), (Value, 10)]),
        item("hullgrain", "Hullgrain", &["food", "raw"], &[(Edible, 10), (Value, 3)]), item("knobroot", "Knobroot", &["food"], &[(Edible, 20), (Value, 3)]), item("gourd", "Gourd", &["food"], &[(Edible, 20), (Value, 4)]),
        item("hullgrain_seed", "Hullgrain seed", &["seed"], &[(Value, 2)]), item("honeycomb", "Honeycomb", &["food"], &[(Edible, 25), (Value, 14)]), item("egg", "Egg", &["food"], &[(Edible, 15), (Value, 4)]),
        item("duskberry", "Duskberry", &["food"], &[(Edible, 15), (Value, 3)]), item("wool_tuft", "Wool tuft", &["fiber"], &[(Value, 6)]), item("salt_pinch", "Salt pinch", &["reagent"], &[(Value, 10)]),
        item("feather", "Feather", &["feather"], &[(Value, 3)]), item("cord", "Cord", &["fiber"], &[(Value, 6)]), item("striker", "Striker", &["tool"], &[(Value, 12)]), item("stick", "Stick", &["wood"], &[(Value, 1)]),
        item("resin", "Resin", &["reagent"], &[(Value, 5)]), item("hide", "Hide", &["hide"], &[(Value, 9)]), item("fang", "Fang", &["treasure"], &[(Value, 12)]), item("bone", "Bone", &[], &[(Value, 2)]),
        item("axe", "Axe", &["tool"], &[(Value, 30), (Sharp, 50)]), item("pick", "Pick", &["tool"], &[(Value, 34), (Hard, 50)]), item("spade", "Spade", &["tool"], &[(Value, 24)]), item("blade", "Blade", &["weapon"], &[(Value, 40), (Sharp, 70)]),
        species("wolf", "Wolf", "Wolves", &["predator"], &[(Alive, 40), (Aggressive, 60), (Social, 70), (Size, 40)]), species("woolback", "Woolback", "Woolbacks", &["grazer", "livestock", "prey"], &[(Alive, 40), (Fearful, 70), (Social, 80), (Edible, 30), (Tameable, 70)]),
        species("fenhen", "Fenhen", "Fenhens", &["bird", "livestock", "prey"], &[(Alive, 20), (Fearful, 60), (Edible, 30)]), species("longear", "Longear", "Longears", &["prey", "grazer"], &[(Alive, 20), (Fearful, 90), (Edible, 30)]),
        species("cragcat", "Cragcat", "Cragcats", &["predator"], &[(Alive, 40), (Aggressive, 55), (Stealth, 70)]),
    ] { r.insert(c, false); }
    r.rebuild(&[]);
    r
}

impl MockWorld {
    pub fn new(registry: Registry) -> MockWorld {
        let player = EntityInfo { id: EntityId::PLAYER, kind: Kinds::PLAYER, species: Sym::NONE, pos: Vec3::new(0.5, 109.0, 0.5), hp_pct: 100, hunger_pct: 100, goal: GoalKind::Idle, target: EntityId::NONE, props: Props::EMPTY, flags: 0, owner: EntityId::NONE };
        MockWorld { tick: 0, settings: WorldSettings { ai_enabled: false, ..Default::default() }, registry, ents: vec![player], laws: vec![], weather: WeatherKind::Clear, goals: vec![], pending: vec![], said: vec![], ops: vec![], loaded: true }
    }
    /// The Classic twelve standing at home at dawn of day one, and the player on the knoll.
    pub fn wrenfold() -> (MockWorld, MindState) {
        let mut w = MockWorld::new(small_registry());
        let mut m = MindState::new(&w.settings);
        let mut errs = Vec::new();
        let people: Vec<AuthoredVillager> = ws_content::load_folder("villagers", &mut errs);
        for (i, v) in people.iter().enumerate() { let id = EntityId(100 + i as u32); w.spawn_villager(id, BlockPos::new(v.home.0, v.home.1, v.home.2)); m.add(id, v); }
        (w, m)
    }
    /// A village of invented people, for load tests.
    pub fn crowd(n: u32) -> (MockWorld, MindState) {
        let mut w = MockWorld::new(small_registry());
        let mut m = MindState::new(&w.settings);
        for i in 0..n { let v = MindState::invent(w.settings.seed, i, BlockPos::new(0, 100, -78)); let id = EntityId(100 + i); w.spawn_villager(id, BlockPos::new(v.home.0, v.home.1, v.home.2)); m.add(id, &v); }
        (w, m)
    }
    pub fn spawn_villager(&mut self, id: EntityId, at: BlockPos) {
        self.ents.push(EntityInfo { id, kind: Kinds::VILLAGER, species: Sym::NONE, pos: at.center(), hp_pct: 100, hunger_pct: 100, goal: GoalKind::Idle, target: EntityId::NONE, props: Props::EMPTY, flags: 0, owner: EntityId::NONE });
    }
    pub fn spawn_creature(&mut self, id: EntityId, species: &str, at: Vec3) {
        let s = Sym::new(species);
        self.ents.push(EntityInfo { id, kind: Kinds::CREATURE, species: s, pos: at, hp_pct: 100, hunger_pct: 100, goal: GoalKind::Idle, target: EntityId::NONE, props: self.registry.props(Thing::creature(s)), flags: 0, owner: EntityId::NONE });
    }
    pub fn remove(&mut self, id: EntityId) { self.ents.retain(|e| e.id != id); }
    pub fn pos(&self, id: EntityId) -> Vec3 { self.ents.iter().find(|e| e.id == id).map(|e| e.pos).unwrap_or(Vec3::ZERO) }
    pub fn place(&mut self, id: EntityId, at: Vec3) { if let Some(e) = self.ents.iter_mut().find(|e| e.id == id) { e.pos = at; } self.goals.retain(|g| g.0 != id || id == EntityId::PLAYER); }
    /// Hour of day 0..24 (6 = sunrise).
    pub fn hour(&self) -> f32 { (6.0 + 24.0 * self.time_of_day()).rem_euclid(24.0) }
    /// Jump the clock forward to the next time it is this hour.
    pub fn skip_to_hour(&mut self, h: f32) {
        let tpd = self.settings.ticks_per_day(); let now = self.tick % tpd;
        let want = (((h - 6.0).rem_euclid(24.0)) / 24.0 * tpd as f32) as u64;
        self.tick += (want + tpd - now) % tpd;
    }
    /// Something happens: the mind hears of it on the next step.
    pub fn event(&mut self, actor: EntityId, pos: BlockPos, kind: EventKind) { self.pending.push(Event { tick: self.tick, pos, actor, kind }); }

    /// One tick: advance the clock, walk the bodies, step the mind, apply what it asked for.
    pub fn step(&mut self, m: &mut MindState) {
        self.tick += 1;
        for (id, at, speed) in &self.goals {
            if let Some(e) = self.ents.iter_mut().find(|e| e.id == *id) { let to = at.center(); let d = to - e.pos; let l = d.length(); if l > 0.6 { e.pos += d / l * speed.min(l); } }
        }
        let events = std::mem::take(&mut self.pending);
        let mut ops = Vec::new();
        m.step(self, &events, &mut ops);
        for op in ops {
            match op {
                Op::Speech { who, text, reply, .. } => self.said.push((self.tick, who, text, reply)),
                Op::Goal { who, at, speed_pct, target, goal, .. } => {
                    let at = if goal == GoalKind::Follow && target == EntityId::PLAYER { BlockPos::from_vec(self.pos(EntityId::PLAYER)) } else { at };
                    self.goals.retain(|g| g.0 != who); self.goals.push((who, at, 0.215 * speed_pct as f32 / 100.0));
                    if let Some(e) = self.ents.iter_mut().find(|e| e.id == who) { e.goal = goal; e.target = target; }
                    self.ops.push(Op::Goal { who, goal, target, at, ticks: 0, speed_pct });
                }
                Op::Emit(e) => self.pending.push(*e),
                other => self.ops.push(other),
            }
        }
    }
    pub fn run(&mut self, m: &mut MindState, ticks: u64) { for _ in 0..ticks { self.step(m); } }
    /// The player says something to a villager; returns what was said back in the talk box.
    pub fn say(&mut self, m: &mut MindState, to: EntityId, words: &str) -> Vec<String> {
        let at = BlockPos::from_vec(self.pos(to));
        self.event(EntityId::PLAYER, at, EventKind::Said { to, words: words.to_string() });
        let from = self.said.len();
        self.step(m);
        self.said[from..].iter().filter(|s| s.1 == to && s.3).map(|s| s.2.clone()).collect()
    }
    /// Everything said aloud since `from` (an index into `said`), with names.
    pub fn heard_since(&self, m: &MindState, from: usize) -> Vec<String> { self.said[from..].iter().map(|s| format!("{}: {}", m.name(s.1).unwrap_or("?"), s.2)).collect() }
}

impl WorldRead for MockWorld {
    fn tick(&self) -> u64 { self.tick }
    fn seed(&self) -> u64 { self.settings.seed }
    fn settings(&self) -> &WorldSettings { &self.settings }
    fn registry(&self) -> &Registry { &self.registry }
    fn cell(&self, _p: BlockPos) -> Cell { Cell::AIR }
    fn loaded(&self, _p: BlockPos) -> bool { self.loaded }
    fn light(&self, _p: BlockPos) -> u8 { 15 }
    fn surface_y(&self, _x: i32, _z: i32) -> Option<i32> { Some(100) }
    fn biome(&self, _x: i32, _z: i32) -> Sym { Sym::NONE }
    fn near(&self, p: Vec3, r: f32, max: usize, out: &mut Vec<EntityInfo>) {
        let start = out.len();
        for e in &self.ents { if (self.loaded || e.kind == Kinds::PLAYER) && e.pos.distance_squared(p) <= r * r { out.push(*e); } }
        out[start..].sort_unstable_by(|a, b| a.pos.distance_squared(p).total_cmp(&b.pos.distance_squared(p)).then(a.id.cmp(&b.id)));
        out.truncate(start + max);
    }
    fn entity(&self, id: EntityId) -> Option<EntityInfo> { if !self.loaded && id != EntityId::PLAYER { return None; } self.ents.iter().find(|e| e.id == id).copied() }
    fn time_of_day(&self) -> f32 { let tpd = self.settings.ticks_per_day(); (self.tick % tpd) as f32 / tpd as f32 }
    fn weather(&self) -> WeatherKind { self.weather }
    fn laws(&self) -> &[Law] { &self.laws }
    fn dial(&self, _d: Dial) -> u32 { 100 }
    fn bases(&self) -> &[(BlockPos, u16, u32)] { &[] }
    fn count_species(&self, s: Sym) -> u32 { self.ents.iter().filter(|e| e.species == s).count() as u32 }
}
