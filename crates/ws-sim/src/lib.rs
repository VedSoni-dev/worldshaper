//! The deterministic 20 TPS simulation. Nothing in here reads a clock, a file or the network.
//! Shared internals for the three ws-sim agents: docs/build/sim-internals.md.
use std::{collections::BTreeMap, sync::Arc};
use ws_save_parts::*;
use ws_types::*;
use ws_voxel::{LightSection, Section};

pub mod world; pub mod physics; pub mod light; pub mod stream; pub mod time; pub mod player; pub mod inventory; pub mod ops; pub mod commands; pub mod snapshot; pub mod save; pub mod script;
// rule engine agent
pub mod rules; pub mod natives; pub mod fluids; pub mod fire; pub mod growth;
// gifts agent
pub mod gifts;
// guide agent (help for beginners, docs/build/guide.md)
pub mod guide;
// proving agent (docs/build/proving.md)
pub mod proving;
// story agent (docs/build/story.md, docs/build/echoes.md)
pub mod story; pub mod village;
// creatures agent
pub mod entity; pub mod creatures; pub mod path; pub mod spawn; pub mod combat; pub mod villager_body;
pub mod creature_echo;
// moves agent (moves, bosses, the Nemesis, the player's side of a fight: docs/build/moves.md)
pub mod moves; pub mod moves_run; pub mod moves_player; pub mod bosses; pub mod bosses_bot; pub mod nemesis; pub mod casts;
#[cfg(test)] mod tick_trace;

pub use world::{Entity, World};

pub mod ws_save_parts { /// Same shape as ws_save::WorldParts without depending on ws-save.
    #[derive(Default, Clone)] pub struct SimParts { pub settings: ws_types::WorldSettings, pub tick: u64, pub creations: Vec<(u16, ws_types::Creation)>, pub laws: Vec<ws_types::Law>, pub history: Vec<ws_types::HistoryEntry>, pub state: Vec<(String, Vec<u8>)> } }
/// Section changed: remesh it. Lossless.
pub enum VoxelEvent { Section { pos: SectionPos, blocks: Arc<Section>, light: Arc<LightSection>, version: u32, /** edited by hand nearby: remesh first */ urgent: bool }, ColumnGone(ColumnPos) }

/// Optional per-phase timing of a tick: telemetry only, never read by the simulation.
struct Prof { on: bool, last: std::time::Instant }
impl Prof {
    fn start(w: &mut World) -> Prof { let on = w.phase_us.is_some(); if let Some(v) = &mut w.phase_us { v.clear(); } Prof { on, last: std::time::Instant::now() } }
    #[inline] fn mark(&mut self, w: &mut World, name: &'static str) {
        if !self.on { return; }
        let now = std::time::Instant::now();
        if let Some(v) = &mut w.phase_us { v.push((name, (now - self.last).as_micros() as u32)); }
        self.last = now;
    }
}

impl World {
    /// Turn per-phase timing of ticks on or off (benches and soak runs). Off by default: then no clock is read.
    pub fn set_profile(&mut self, on: bool) { self.phase_us = if on { Some(Vec::with_capacity(24)) } else { None }; }
    /// Microseconds each phase of the last tick took, in tick order. Empty unless `set_profile(true)`.
    pub fn phase_times(&self) -> &[(&'static str, u32)] { self.phase_us.as_deref().unwrap_or(&[]) }

    /// A world with shipped content only, the player at the start, nothing loaded yet.
    pub(crate) fn fresh(settings: WorldSettings, profile: &PlayerProfile) -> World { World::fresh_with(settings, profile, Arc::new(ws_content::content().registry.clone())) }
    /// The same around a registry that is already there (pocket worlds share the real one until they change it).
    pub(crate) fn fresh_with(mut settings: WorldSettings, profile: &PlayerProfile, reg: Arc<Registry>) -> World {
        settings.sanitize();
        let generator = ws_gen::Generator::new(&settings, reg.clone());
        let (sp, yaw) = generator.spawn();
        let mut player = player::Player::default();
        let pos = glam::Vec3::new(sp.x as f32 + 0.5, sp.y as f32, sp.z as f32 + 0.5);
        player.pos = pos; player.prev = pos; player.spawn = pos; player.yaw = yaw; player.spawn_yaw = yaw; player.input.yaw = yaw;
        let mut w = World {
            seed: settings.seed, profile: profile.clone(), tick: 0, creations: Vec::new(), ids: world::Ids::default(), generator,
            cols: world::ColumnMap::default(), changes: Vec::new(), edits_this_tick: 0, lightq: light::Light::new(&reg), parked: BTreeMap::new(), must_have: Vec::new(), restoring: false, booting: true, boot_new: Vec::new(),
            ents: world::Entities::default(), player, inv: inventory::Inventory::default(),
            events: Vec::new(), events_prev: Vec::new(), carry: 0, carry_prev: 0, think_mark: 0, ops: Vec::new(), render: Vec::new(),
            time: time::TimeState::default(),
            law: ws_law::LawState::new(&settings), mind: ws_mind::MindState::new(&settings), magic: ws_create::magic::MagicState::new(&settings), director: ws_law::director::Director::new(&settings),
            rules: Default::default(), creatures: Default::default(), gifts: Default::default(), guide: Default::default(), moves: Default::default(), proving: Default::default(), story: ws_law::story::Story::new(&settings), echo: ws_law::echo::EchoState::new(&settings), village: Default::default(),
            dials: [100; Dial::ALL.len()], laws_view: Vec::new(), law_sig: 0, gifts_sig: 0, all_spells: Vec::new(), has_scoped: false, bases: Vec::new(),
            forming: Vec::new(), forming_serial: 0, stamps: Vec::new(), chests: BTreeMap::new(), packs: BTreeMap::new(), signs: BTreeMap::new(), villager_keys: BTreeMap::new(), looted: Default::default(), settled: BTreeMap::new(), settled_at: BlockPos::new(WORLD_LIMIT - 1, 0, WORLD_LIMIT - 1), retired: Vec::new(), skip: 0,
            stations: vec![StationKind::Hand], pressures: Vec::new(), pressures_at: 0, pressures_sig: 0, settings_ver: 1, settings_arc: Arc::new(settings.clone()),
            history_arc: Arc::new(Vec::new()), history_len: 0, history_sig: 0,
            people: Vec::new(), people_dirty: true, hud: Arc::new(HudView::default()), hud_dirty: true, hud_sig: 0, registry_dirty: false, paused: false, pocket: false,
            scratch_cols: Vec::new(), phase_us: None,
            reg, settings,
        };
        for d in [Dial::SkyTint, Dial::GrassTint, Dial::WaterTint] { w.dials[d as usize] = 0; }
        time::init(&mut w);
        w
    }

    pub fn new(settings: WorldSettings, profile: &PlayerProfile) -> World {
        let mut w = World::fresh(settings, profile);
        player::give_kit(&mut w);
        ops::refresh_laws(&mut w, true);
        w.render.clear();
        w.render.push(RenderEvent::Registry(w.reg.clone()));
        w
    }
    pub fn load(p: SimParts) -> Result<World, String> { save::load(p) }
    /// State blobs, laws, history. Sections come from `take_dirty`.
    pub fn save(&self) -> SimParts { save::save(self) }
    pub fn registry(&self) -> &Arc<Registry> { &self.reg }
    pub fn settings(&self) -> &WorldSettings { &self.settings }

    /// One simulation step. Call only when `ready()`; otherwise nothing happens (the commands are not
    /// consumed: send them again). `Command::SkipTicks` makes later calls run extra steps without input.
    pub fn tick(&mut self, cmds: &[Command]) {
        if !self.ready() { return; }
        self.step(cmds);
        let mut extra = 0;
        while self.skip > 0 && extra < 100 && !self.booting && self.ready() { self.skip -= 1; extra += 1; self.step(&[]); }
    }

    /// Same as `tick`. With `ws_types::WorldRead` in scope, `world.tick(cmds)` resolves to the trait's
    /// `tick() -> u64` instead; call this, or `World::tick(&mut world, cmds)`.
    pub fn advance(&mut self, cmds: &[Command]) { World::tick(self, cmds) }

    fn step(&mut self, cmds: &[Command]) {
        stream::land(self);
        self.tick += 1;
        let mut prof = Prof::start(self);
        stream::step(self);
        prof.mark(self, "stream");
        // facts: last tick's events go to the rule engine; what the thinkers have not seen yet stays in front
        std::mem::swap(&mut self.events, &mut self.events_prev);
        self.carry_prev = self.carry;
        self.events.clear();
        let from = self.think_mark.min(self.events_prev.len());
        self.events.extend(self.events_prev[from..].iter().cloned());
        self.carry = self.events.len(); self.think_mark = 0;
        self.edits_this_tick = 0;
        let col_before = self.player_column();
        if !self.player.populated { ops::populate(self); }

        // bodies were swept since the last count; whoever asks "what is near" before the creatures move needs a fresh one
        self.ents.rebuild_grid(self.player.pos);
        commands::run(self, cmds);
        prof.mark(self, "commands");
        if self.is_loaded(BlockPos::from_vec(self.player.pos)) { player::step(self); } else { self.player.prev = self.player.pos; }
        prof.mark(self, "player");
        self.ents.rebuild_grid(self.player.pos);
        creatures::step(self);
        moves::step(self);
        village::step(self);
        prof.mark(self, "creatures");
        ops::items_step(self);
        prof.mark(self, "items");
        rules::step(self);
        prof.mark(self, "rules");
        if self.settings.rules.water_flows { fluids::step(self); }
        prof.mark(self, "fluids");
        fire::step(self);
        prof.mark(self, "fire");
        natives::step(self);
        prof.mark(self, "natives");
        if self.settings.rules.plants_grow { growth::step(self); }
        prof.mark(self, "growth");
        light::step(self);
        prof.mark(self, "light");
        gifts::step(self);
        if !self.pocket { guide::step(self); }
        prof.mark(self, "gifts");
        inventory::step(self);
        proving::step(self);
        ops::forming_step(self);
        ops::stamp_step(self);
        prof.mark(self, "craft+forming");

        // the thinking crates read the world and ask for changes
        let mut ops = std::mem::take(&mut self.ops);
        { let mut m = std::mem::take(&mut self.mind); m.step(&*self, &self.events, &mut ops); self.mind = m; }
        prof.mark(self, "mind");
        { let mut m = std::mem::take(&mut self.magic); m.step(&*self, &self.events, &mut ops); self.magic = m; }
        prof.mark(self, "magic");
        if self.settings.rules.laws_enabled { let mut l = std::mem::take(&mut self.law); l.step(&*self, &self.events, &mut ops); self.law = l; } else { self.law.idle(&self.settings, &mut ops); }
        prof.mark(self, "law");
        { let mut d = std::mem::take(&mut self.director); d.step(&*self, &self.law, &self.events, &mut ops); self.director = d; }
        story::step(self, &mut ops);
        prof.mark(self, "director");
        self.think_mark = self.events.len();
        // anything queued while they ran keeps its place behind theirs
        if !self.ops.is_empty() { ops.append(&mut self.ops); }
        self.ops = ops;
        ops::npc_casts(self);
        // spells the player just came by (watching, a page, a lucky sentence)
        for sp in self.magic.take_learned() { ops::learn_spell(self, sp); }
        ops::apply_ops(self);
        ops::refresh_laws(self, false);
        prof.mark(self, "ops");

        spawn::step(self);
        prof.mark(self, "spawn");
        ops::fallen(self);
        self.ents.sweep();
        ops::settle_step(self);
        if self.tick.is_multiple_of(1200) && !self.villager_keys.is_empty() { let (ents, settled) = (&self.ents, &self.settled); self.villager_keys.retain(|id, _| ents.get(EntityId(*id)).is_some() || settled.values().any(|s| s.stored.iter().any(|e| e.id.0 == *id))); }
        // nobody is draining the render queue (headless): keep only the newest
        if self.render.len() > 8192 { let cut = self.render.len() - 4096; self.render.drain(..cut); }
        time::step(self);
        snapshot::hud_refresh(self);
        prof.mark(self, "settle+time+hud");
        // moved more than a column in one tick: hand the heavy part of the move to the gap between ticks
        let col_now = self.player_column();
        if (col_now.x - col_before.x).abs().max((col_now.z - col_before.z).abs()) > 1 { stream::jumped(self); }
    }
}
