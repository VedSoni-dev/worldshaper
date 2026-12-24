//! A small world for testing the rule engine alone: flat cell arrays, a list of entities, no meshing, no
//! light propagation. It implements `Sim` the way the real World does, including the change list.
use super::engine::*;
use rustc_hash::FxHashMap;
use std::{collections::BTreeMap, sync::Arc};
use ws_types::{glam::Vec3, *};

pub struct TSec { pub cells: Vec<Cell>, pub counts: BTreeMap<u32, u32> }
#[derive(Clone, Debug)]
pub struct TEnt { pub id: EntityId, pub kind: Kinds, pub def: u16, pub key: Sym, pub pos: Vec3, pub props: Props, pub flags: u8, pub hp: u16, pub hp_max: u16, pub owner: EntityId, pub target: EntityId, pub holding: Thing, pub alive: bool, pub goal: (GoalKind, EntityId, u16), pub vel: Vec3 }

pub struct TestWorld {
    pub engine: Engine,
    pub reg: Arc<Registry>, pub laws: Vec<Law>,
    pub tick: u64, pub seed: u64, pub toggles: RuleToggles, pub weather: WeatherKind, pub day_len: u64,
    /// Sky light everywhere at or above `dark_below`; below it there is none.
    pub sky: u8, pub dark_below: i32,
    pub secs: FxHashMap<SectionPos, Box<TSec>>, pub cols: Vec<ColumnPos>,
    changes: Vec<Change>,
    /// Every change ever made, when `record` is set.
    pub record: bool, pub recorded: Vec<(u64, Change)>,
    pub ents: Vec<TEnt>, next_id: u32,
    pub events: Vec<Event>, pub fired: Vec<Ev>,
    pub history: Vec<String>, pub fx: Vec<(BlockPos, Sym)>, pub drops: Vec<(Thing, u16)>, pub loot: Vec<BlockId>, pub said: Vec<Sym>, pub feels: Vec<(EntityId, Mood, i8)>, pub memories: Vec<(EntityId, Sym)>, pub weather_set: Vec<(WeatherKind, u16)>,
}

pub fn bdef(key: &str, props: &[(Prop, u8)]) -> BlockDef { BlockDef { key: Sym::new(key), name: key.replace('_', " "), props: Props::of(props), ..Default::default() } }
pub fn sdef(key: &str, props: &[(Prop, u8)]) -> SpeciesDef { SpeciesDef { key: Sym::new(key), name: key.replace('_', " "), props: Props::of(props), ..Default::default() } }
pub fn idef(key: &str, props: &[(Prop, u8)]) -> ItemDef { ItemDef { key: Sym::new(key), name: key.replace('_', " "), props: Props::of(props), ..Default::default() } }
/// A registry of exactly these definitions (air is added).
pub fn registry(blocks: Vec<BlockDef>, species: Vec<SpeciesDef>, items: Vec<ItemDef>) -> Registry {
    let mut r = Registry::default();
    r.insert_block_at(BlockId::AIR, BlockDef { key: Sym::new("air"), name: "Air".into(), ..Default::default() });
    for d in blocks { r.insert(Creation::Block(d), false); }
    for d in species { r.insert(Creation::Species(d), false); }
    for d in items { r.insert(Creation::Item(d), false); }
    r.rebuild(&[]);
    r
}

impl TestWorld {
    pub fn new(reg: Registry) -> TestWorld {
        let reg = Arc::new(reg);
        let mut engine = Engine::new();
        engine.lifecycle_from_events = true;
        engine.compile(reg.clone(), &[]);
        TestWorld { engine, reg, laws: vec![], tick: 0, seed: 0xC0FFEE, toggles: RuleToggles::default(), weather: WeatherKind::Clear, day_len: 24_000, sky: 15, dark_below: i32::MIN,
            secs: FxHashMap::default(), cols: vec![], changes: vec![], record: false, recorded: vec![], ents: vec![], next_id: 2, events: vec![], fired: vec![],
            history: vec![], fx: vec![], drops: vec![], loot: vec![], said: vec![], feels: vec![], memories: vec![], weather_set: vec![] }
    }
    /// Replace definitions and laws: effective properties and the rule index are rebuilt, like the real world does.
    pub fn rebuild(&mut self, reg: Option<Registry>, laws: Vec<Law>) {
        let mut r = reg.unwrap_or_else(|| (*self.reg).clone());
        let mods = super::index::scaled_mods(&laws);
        r.rebuild(&mods.iter().collect::<Vec<_>>());
        self.reg = Arc::new(r); self.laws = laws;
        self.engine.compile(self.reg.clone(), &self.laws);
    }
    pub fn id(&self, key: &str) -> BlockId { self.reg.block_id(Sym::new(key)) }
    /// Empty columns x0..=x1, z0..=z1, all of them ticking.
    pub fn columns(&mut self, x0: i32, z0: i32, x1: i32, z1: i32) {
        for x in x0..=x1 { for z in z0..=z1 {
            let c = ColumnPos::new(x, z);
            if self.cols.contains(&c) { continue; }
            for y in 0..COLUMN_SECTIONS { self.secs.insert(c.section(y), Box::new(TSec { cells: vec![Cell::AIR; SECTION_VOLUME], counts: BTreeMap::from([(0, SECTION_VOLUME as u32)]) })); }
            self.cols.push(c);
        } }
        self.cols.sort();
    }
    /// Write without recording a change (terrain before the engine sees the columns).
    pub fn raw(&mut self, p: BlockPos, c: Cell) {
        let Some(s) = self.secs.get_mut(&p.section()) else { return };
        let i = p.local();
        let old = s.cells[i];
        if old == c { return; }
        if let Some(n) = s.counts.get_mut(&old.0) { *n -= 1; if *n == 0 { s.counts.remove(&old.0); } }
        *s.counts.entry(c.0).or_default() += 1;
        s.cells[i] = c;
    }
    pub fn fill(&mut self, a: BlockPos, b: BlockPos, c: Cell) { for y in a.y..=b.y { for z in a.z..=b.z { for x in a.x..=b.x { self.raw(BlockPos::new(x, y, z), c); } } } }
    /// Tell the engine about every column (after the terrain is in).
    pub fn load_all(&mut self) {
        let mut e = std::mem::take(&mut self.engine);
        for c in self.cols.clone() { e.column(self, c, true, 0); }
        self.engine = e;
    }
    /// Save the engine and load it again in place, as a save and load of the world would.
    pub fn reload_engine(&mut self) {
        let bytes = postcard::to_allocvec(&(&self.engine.sv, &self.engine.queues())).expect("encode");
        let (sv, q): (Saved, Queues) = postcard::from_bytes(&bytes).expect("decode");
        let mut e = Engine::from_saved(sv, q);
        e.lifecycle_from_events = true;
        e.compile(self.reg.clone(), &self.laws);
        for c in self.cols.clone() { e.column(self, c, true, 0); }
        self.engine = e;
    }
    pub fn put(&mut self, p: BlockPos, c: Cell) { self.set_cell(p, c); }
    pub fn count(&self, b: BlockId) -> u32 { self.secs.values().map(|s| s.counts.iter().filter(|(c, _)| Cell(**c).block() == b).map(|x| *x.1).sum::<u32>()).sum() }
    pub fn add_ent(&mut self, kind: Kinds, key: &str, pos: Vec3) -> EntityId {
        let key = Sym::new(key);
        let (def, props) = if kind == Kinds::ITEM { let i = self.reg.item_ix.get(&key).copied().unwrap_or(0); (i, self.reg.eff_items.get(i as usize).copied().unwrap_or_default()) }
            else { let i = self.reg.species_ix.get(&key).copied().unwrap_or(0); (i, self.reg.eff_species.get(i as usize).copied().unwrap_or_default()) };
        let id = if kind == Kinds::PLAYER { EntityId::PLAYER } else { self.next_id += 1; EntityId(self.next_id) };
        let hp = props.get(Prop::Alive).max(1) as u16;
        self.ents.push(TEnt { id, kind, def, key, pos, props, flags: 0, hp, hp_max: hp, owner: EntityId::NONE, target: EntityId::NONE, holding: Thing::default(), alive: true, goal: (GoalKind::Idle, EntityId::NONE, 0), vel: Vec3::ZERO });
        self.ents.sort_by_key(|e| e.id);
        id
    }
    pub fn e(&self, id: EntityId) -> Option<&TEnt> { self.ents.iter().find(|e| e.id == id && e.alive) }
    pub fn e_mut(&mut self, id: EntityId) -> Option<&mut TEnt> { self.ents.iter_mut().find(|e| e.id == id && e.alive) }
    /// One tick: last tick's facts and raised triggers go in, then the five phases in the real order.
    pub fn step(&mut self) {
        self.tick += 1;
        let mut e = std::mem::take(&mut self.engine);
        for ev in std::mem::take(&mut self.events) { e.observe(&ev); }
        for ev in std::mem::take(&mut self.fired) { e.push(ev); }
        e.step_rules(self); e.step_fluids(self); e.step_fire(self); e.step_natives(self); e.step_growth(self);
        self.engine = e;
        if self.ents.iter().any(|x| !x.alive) { self.ents.retain(|x| x.alive); }
    }
    pub fn run(&mut self, ticks: u64) { for _ in 0..ticks { self.step(); } }
    /// Hash of every voxel, entity and the engine's state.
    pub fn hash(&self) -> u64 {
        use ws_types::rng::hash2;
        let mut keys: Vec<&SectionPos> = self.secs.keys().collect();
        keys.sort();
        let mut h = self.engine.state_hash();
        for k in keys { for (c, n) in &self.secs[k].counts { h = hash2(h, (*c as u64) << 32 | *n as u64); } let s = &self.secs[k]; if s.counts.len() > 1 { for (i, c) in s.cells.iter().enumerate() { if c.0 != 0 { h = hash2(h, (i as u64) << 32 | c.0 as u64); } } } }
        for e in &self.ents { h = hash2(h, e.id.0 as u64 | (e.hp as u64) << 32 | (e.flags as u64) << 48); h = hash2(h, (e.pos.x.to_bits() as u64) << 32 | e.pos.z.to_bits() as u64); for c in e.props.0.chunks(8) { h = hash2(h, u64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]])); } }
        h
    }
}

impl Sim for TestWorld {
    fn tick(&self) -> u64 { self.tick }
    fn seed(&self) -> u64 { self.seed }
    fn toggles(&self) -> RuleToggles { self.toggles.clone() }
    fn dial(&self, _d: Dial) -> u32 { 100 }
    fn is_phase(&self, p: Phase) -> bool {
        let t = self.tick % self.day_len * 1000 / self.day_len;
        match p { Phase::Dawn => !(50..970).contains(&t), Phase::Day => (50..450).contains(&t), Phase::Noon => (250..280).contains(&t), Phase::Dusk => (450..550).contains(&t), Phase::Night => (550..970).contains(&t), Phase::Moonrise => (580..610).contains(&t), Phase::Midnight => (750..780).contains(&t) }
    }
    fn weather(&self) -> WeatherKind { self.weather }
    fn biome(&self, _x: i32, _z: i32) -> Sym { Sym::new("home_valley") }
    fn light(&self, p: BlockPos) -> u8 { let r = self.light_raw(p); let day = self.tick % self.day_len < self.day_len / 2; ((r >> 4) * if day { 15 } else { 4 } / 15).max(r & 15) }
    fn light_raw(&self, p: BlockPos) -> u8 { if p.y >= self.dark_below { self.sky << 4 } else { 0 } }
    fn scopes(&self, out: &mut Vec<LawScope>) { out.extend(self.laws.iter().filter(|w| w.scope != LawScope::World && !w.mods.is_empty() && matches!(w.status, LawStatus::Active | LawStatus::Locked)).map(|w| w.scope)); }
    fn scoped_props(&self, at: BlockPos, b: BlockId, props: &mut Props) {
        let (d, base) = (self.reg.block(b), *props);
        for w in &self.laws {
            if w.scope == LawScope::World || !matches!(w.status, LawStatus::Active | LawStatus::Locked) || !w.scope.contains(at) { continue; }
            for m in &w.mods { if m.sel.matches(Kinds::BLOCK, d.key, &d.tags, &base) { props.apply(m.prop, m.op, m.v); } }
        }
    }
    fn cell(&self, p: BlockPos) -> Cell { self.secs.get(&p.section()).map(|s| s.cells[p.local()]).unwrap_or(Cell::AIR) }
    fn loaded(&self, p: BlockPos) -> bool { self.secs.contains_key(&p.section()) }
    fn set_cell(&mut self, p: BlockPos, c: Cell) -> bool {
        let old = self.cell(p);
        if old == c || !self.loaded(p) { return false; }
        self.raw(p, c);
        let ch = Change { pos: p, old, new: c };
        self.changes.push(ch);
        if self.record { self.recorded.push((self.tick, ch)); }
        true
    }
    fn drain_changes(&mut self, out: &mut Vec<Change>) { out.append(&mut self.changes); }
    fn section_cells(&self, s: SectionPos, idx: &[u16], out: &mut [Cell]) -> bool {
        let Some(sec) = self.secs.get(&s) else { return false };
        for (o, i) in out.iter_mut().zip(idx) { *o = sec.cells[*i as usize]; }
        true
    }
    fn section_palette(&self, s: SectionPos, out: &mut Vec<(Cell, u32)>) -> bool {
        let Some(sec) = self.secs.get(&s) else { return false };
        out.extend(sec.counts.iter().map(|(c, n)| (Cell(*c), *n)));
        true
    }
    fn section_count(&self, s: SectionPos, b: BlockId) -> u32 { self.secs.get(&s).map(|sec| sec.counts.iter().filter(|(c, _)| Cell(**c).block() == b).map(|x| *x.1).sum()).unwrap_or(0) }
    fn section_unpack(&self, s: SectionPos, out: &mut [Cell]) -> bool { match self.secs.get(&s) { Some(sec) => { out.copy_from_slice(&sec.cells); true } None => false } }
    fn tick_columns(&self, out: &mut Vec<ColumnPos>) { out.extend_from_slice(&self.cols); }

    fn ent(&self, id: EntityId) -> Option<EntRef> {
        self.e(id).map(|e| EntRef { id, kind: e.kind, def: e.def, key: e.key, pos: e.pos, facing: Vec3::X, props: e.props, flags: e.flags, hp: e.hp, hp_max: e.hp_max, owner: e.owner, target: e.target, holding: e.holding })
    }
    fn ents(&self, out: &mut Vec<(EntityId, Kinds, u16)>) { out.extend(self.ents.iter().filter(|e| e.alive).map(|e| (e.id, e.kind, e.def))); }
    fn near(&self, at: Vec3, r: f32, max: usize, out: &mut Vec<EntityId>) {
        let n = out.len();
        out.extend(self.ents.iter().filter(|e| e.alive && e.pos.distance_squared(at) <= r * r).map(|e| e.id));
        out.truncate(n + max);
    }
    fn species_count(&self, def: u16) -> u32 { self.ents.iter().filter(|e| e.alive && e.kind == Kinds::CREATURE && e.def == def).count() as u32 }
    fn creature_count(&self) -> u32 { self.ents.iter().filter(|e| e.alive && e.kind == Kinds::CREATURE).count() as u32 }
    fn set_ent_flag(&mut self, id: EntityId, f: Flag, on: bool) -> bool {
        let Some(e) = self.e_mut(id) else { return false };
        let old = e.flags;
        e.flags = if on { old | f as u8 } else { old & !(f as u8) };
        old != e.flags
    }
    fn set_ent_prop(&mut self, id: EntityId, p: Prop, v: u8) { if let Some(e) = self.e_mut(id) { e.props.set(p, v); } }
    fn hurt(&mut self, id: EntityId, amount: u16, kind: DamageKind, by: EntityId) {
        let tick = self.tick;
        let Some(e) = self.e_mut(id) else { return };
        e.hp = e.hp.saturating_sub(amount);
        let (pos, key, dead) = (BlockPos::from_vec(e.pos), e.key, e.hp == 0);
        if dead { e.alive = false; }
        let other = if by.is_none() { Subject::None } else { Subject::Ent(by) };
        self.fired.push(Ev::on(Trig::Hurt, Subject::Ent(id), pos).by(other));
        self.events.push(Event { tick, pos, actor: by, kind: EventKind::Hurt { who: id, species: key, amount, kind } });
        if dead { self.events.push(Event { tick, pos, actor: by, kind: EventKind::Killed { who: id, species: key } }); }
    }
    fn heal(&mut self, id: EntityId, amount: u16) { if let Some(e) = self.e_mut(id) { e.hp = (e.hp + amount).min(e.hp_max); } }
    fn push(&mut self, id: EntityId, impulse: Vec3) { if let Some(e) = self.e_mut(id) { e.vel += impulse; } }
    fn teleport(&mut self, id: EntityId, to: Vec3) { if let Some(e) = self.e_mut(id) { e.pos = to; } }
    fn goal(&mut self, id: EntityId, goal: GoalKind, target: EntityId, _at: BlockPos, ticks: u16) { if let Some(e) = self.e_mut(id) { e.goal = (goal, target, ticks); } }
    fn remove(&mut self, id: EntityId) { if let Some(e) = self.e_mut(id) { e.alive = false; } }
    fn transform(&mut self, id: EntityId, into: Sym) -> bool {
        let Some(&def) = self.reg.species_ix.get(&into) else { return false };
        let props = self.reg.eff_species[def as usize];
        let Some(e) = self.e_mut(id) else { return false };
        e.def = def; e.key = into; e.props = props;
        true
    }
    fn spawn(&mut self, species: Sym, at: Vec3, parent: EntityId) -> Option<EntityId> {
        if !self.reg.species_ix.contains_key(&species) { return None; }
        let id = self.add_ent(Kinds::CREATURE, species.as_str(), at);
        self.events.push(Event { tick: self.tick, pos: BlockPos::from_vec(at), actor: parent, kind: EventKind::Born { who: id, species } });
        Some(id)
    }
    fn drop_item(&mut self, _at: Vec3, thing: Thing, count: u16) { self.drops.push((thing, count)); }
    fn drop_loot(&mut self, _at: BlockPos, block: BlockId) { self.loot.push(block); }
    fn take_held(&mut self, holder: EntityId, _item: Sym) -> bool { match self.e_mut(holder) { Some(e) => { e.holding = Thing::default(); true } None => false } }
    fn feel(&mut self, who: EntityId, mood: Mood, delta: i8) { self.feels.push((who, mood, delta)); }
    fn remember(&mut self, who: EntityId, fact: Sym, _about: Subject, _at: BlockPos) { self.memories.push((who, fact)); }
    fn set_weather(&mut self, kind: WeatherKind, ticks: u16) { self.weather = kind; self.weather_set.push((kind, ticks)); }
    fn fx(&mut self, at: BlockPos, fx: Sym, _sound: Sym) { if self.fx.len() < 4096 { self.fx.push((at, fx)); } }
    fn say(&mut self, _who: Subject, _at: BlockPos, line: Sym) { self.said.push(line); }
    fn emit(&mut self, at: BlockPos, actor: EntityId, kind: EventKind) { if self.events.len() < 4096 { self.events.push(Event { tick: self.tick, pos: at, actor, kind }); } }
    fn history(&mut self, _title: String, text: String, _at: BlockPos, _thing: Sym) { self.history.push(text); }
    fn tree(&self, tree: u16, at: BlockPos, out: &mut Vec<(BlockPos, BlockId)>) {
        let Some(t) = self.reg.trees.get(tree as usize) else { return };
        let (trunk, leaf) = (self.reg.block_id(t.trunk), self.reg.block_id(t.leaf));
        let h = t.h_min.max(3) as i32;
        for y in 0..h { out.push((at.offset(0, y, 0), trunk)); }
        for dy in -1..=1i32 { for dz in -2..=2i32 { for dx in -2..=2i32 { if (dx != 0 || dz != 0 || dy == 1) && dx.abs() + dz.abs() + dy.abs() < 4 { out.push((at.offset(dx, h - 1 + dy, dz), leaf)); } } } }
    }
}
