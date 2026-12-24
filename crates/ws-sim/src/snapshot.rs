//! What leaves the sim: snapshots, the HUD (rebuilt only when it changes), voxel and render events,
//! the `WorldRead` view for the thinking crates, and the state hash.
use crate::{inventory, world::World, VoxelEvent};
use glam::Vec3;
use std::sync::Arc;
use ws_types::*;

impl WorldRead for World {
    fn tick(&self) -> u64 { self.tick }
    fn seed(&self) -> u64 { self.seed }
    fn settings(&self) -> &WorldSettings { &self.settings }
    fn registry(&self) -> &Registry { &self.reg }
    fn cell(&self, p: BlockPos) -> Cell { self.get_cell(p) }
    fn loaded(&self, p: BlockPos) -> bool { self.is_loaded(p) }
    fn light(&self, p: BlockPos) -> u8 { self.light_at(p) }
    fn surface_y(&self, x: i32, z: i32) -> Option<i32> { self.stand_y(x, z) }
    fn biome(&self, x: i32, z: i32) -> Sym { self.biome_at(x, z) }
    fn near(&self, p: Vec3, r: f32, max: usize, out: &mut Vec<EntityInfo>) { self.near_infos(p, r, max, out) }
    fn entity(&self, id: EntityId) -> Option<EntityInfo> { if id == EntityId::PLAYER { Some(self.player_info()) } else { self.ents.get(id).map(|e| self.info_of(e)) } }
    fn time_of_day(&self) -> f32 { self.time.time() }
    fn weather(&self) -> WeatherKind { self.time.weather }
    fn laws(&self) -> &[Law] { &self.laws_view }
    fn dial(&self, d: Dial) -> u32 { self.dials[d as usize] }
    fn bases(&self) -> &[(BlockPos, u16, u32)] { &self.bases }
    fn count_species(&self, s: Sym) -> u32 { self.reg.species_ix.get(&s).and_then(|i| self.ents.census.get(*i as usize)).copied().unwrap_or(0) }
}

pub(crate) fn fill(w: &World, out: &mut Snapshot) {
    let p = &w.player;
    out.tick = w.tick; out.paused = w.paused;
    out.player = PlayerView {
        prev: p.prev, pos: p.pos, eye: p.eye, on_ground: p.on_ground, in_water: p.in_water, flying: p.flying,
        hurt_flash: p.hurt_flash as f32 / 6.0, target: if p.dead { None } else { p.target }, target_entity: if p.dead { EntityId::NONE } else { p.target_entity },
        dig: if p.dig_need > 0 && p.dig_at.is_some() { (p.dig_progress as f32 / p.dig_need as f32).min(1.0) } else { 0.0 },
        swing: p.swing, speed: Vec3::new(p.vel.x, 0.0, p.vel.z).length(), dead: p.dead, glow: (15 * p.eff.get(Prop::Glow) as u32 / 100) as u8,
    };
    out.ents.clear();
    let tick = w.tick;
    for e in &w.ents.list {
        if !e.alive { continue; }
        let since = tick.saturating_sub(e.hurt_at);
        // what it gives off: its own Glow, or that of the thing lying or flying there
        let glow = match e.kind { EntKind::Creature | EntKind::Villager => e.props.get(Prop::Glow), _ if e.stack.is_empty() => 0, _ => w.reg.props(e.stack.thing).get(Prop::Glow) };
        out.ents.push(EntView {
            light: w.light_raw(BlockPos::from_vec(e.pos + Vec3::new(0.0, e.height * 0.5, 0.0))), glow: (15 * glow as u32 / 100) as u8, look_at: e.target,
            id: e.id, def: e.def, kind: e.kind, prev: e.prev, pos: e.pos, yaw_prev: e.yaw_prev, yaw: e.yaw, head_pitch: e.head_pitch, scale: e.scale,
            speed: Vec3::new(e.vel.x, 0.0, e.vel.z).length(), anim: e.anim, mood: e.mood, mood_strength: e.mood_strength, flags: e.flags, tint: e.tint,
            hurt: if e.hurt_at == 0 || since >= 255 { 255 } else { since as u8 }, look: e.look, thing: e.stack.thing,
        });
    }
    out.sky = crate::time::sky(w);
    out.hud = w.hud.clone();
}

fn mix(h: u64, v: u64) -> u64 { rng::hash2(h, v) }

/// Rebuild the HUD when something it shows changed. Cheap signature every tick, allocation only on change.
pub(crate) fn hud_refresh(w: &mut World) {
    if w.tick.is_multiple_of(10) { let mut st = std::mem::take(&mut w.stations); inventory::stations(w, &mut st); w.stations = st; }
    // the forming page moves slowly: look twice a minute, or at once when a law or a history entry appears
    if w.tick.is_multiple_of(600) || w.pressures_at == 0 || w.pressures_sig != (w.law_sig ^ w.law.history.len() as u64) { w.pressures = w.law.pressures(); w.pressures.truncate(12); w.pressures_at = w.tick.max(1); w.pressures_sig = w.law_sig ^ w.law.history.len() as u64; }
    let (sway, sway_max) = w.magic.sway(EntityId::PLAYER);
    let p = &w.player;
    let mut h = 0x4D5Du64;
    h = mix(h, (p.hp / 1000) as u64 | ((p.food / 1000) as u64) << 8 | ((p.stamina / 2000) as u64) << 16 | (sway as u64) << 24 | (sway_max as u64) << 40 | (p.dead as u64) << 56 | (p.selected as u64) << 57);
    h = mix(h, if p.breath < 300 { (p.breath.max(0) / 10) as u64 + 1 } else { 0 });
    h = mix(h, w.inv.ver as u64 | (w.inv.known_ver as u64) << 32);
    h = mix(h, p.target.map(|t| w.get_cell(t.0).0 as u64 + 1).unwrap_or(0) | (p.target_entity.0 as u64) << 32);
    h = mix(h, w.settings_ver as u64 | (p.spells.len() as u64) << 32 | (p.spell as u64) << 40 | (w.magic.strain(BlockPos::from_vec(p.pos)) as u64 / 5) << 48);
    for s in &w.stations { h = mix(h, *s as u64); }
    if let Some(j) = w.inv.jobs.first() { h = mix(h, j.recipe.stable_hash() ^ ((j.ticks_left as u64 * 20 / j.total.max(1) as u64) << 8) ^ ((j.left as u64) << 16) ^ ((w.inv.jobs.len() as u64) << 24)); }
    h = mix(h, p.crate_open.map(|c| rng::hash_pos(1, c.x, c.y, c.z)).unwrap_or(0) ^ ((p.pack_open.0 as u64) << 20) ^ ((w.signs.len() as u64) << 44));
    h = mix(h, p.talk.0 as u64 | if p.talk.is_none() { 0 } else { (w.tick / 5) << 32 });
    h = mix(h, w.law_sig ^ (w.law.history.len() as u64) << 20 ^ (w.creations.len() as u64) << 44 ^ (w.retired.len() as u64) << 54);
    for pr in &w.pressures { h = mix(h, pr.pct as u64 ^ (pr.title.len() as u64) << 8); }
    h = mix(h, p.biome.stable_hash());
    h = mix(h, crate::gifts::wonder(w) as u64 ^ w.gifts_sig);
    h = mix(h, w.moves.hud_sig); h = mix(h, w.story.sig as u64 ^ w.echo.sig());
    if w.settings.rules.show_coordinates { let b = BlockPos::from_vec(p.pos); h = mix(h, rng::hash_pos(2, b.x, b.y, b.z)); }
    h = mix(h, if p.hint_until > w.tick { p.hint.len() as u64 + 1 } else { 0 });
    if h == w.hud_sig && !w.hud_dirty { return; }
    w.hud_sig = h; w.hud_dirty = false;
    // ---- rebuild
    let reg = w.reg.clone();
    if w.history_len != w.law.history.len() || w.history_sig != w.law_sig { w.history_len = w.law.history.len(); w.history_sig = w.law_sig; w.history_arc = Arc::new(w.law.history.clone()); }
    let (target_name, target_note) = target_text(w);
    let p = &w.player;
    let talk = if p.talk.is_none() { None } else { w.mind.talk_view(&*w, p.talk) };
    let crate_open = p.crate_open.and_then(|c| w.chests.get(&c).map(|ch| (c, ch.slots.clone())).or_else(|| if inventory::chest_at(w, c) { Some((c, vec![ItemStack::default(); inventory::CRATE_SLOTS])) } else { None }));
    let crate_open = if p.pack_open.is_none() { crate_open } else { w.packs.get(&p.pack_open.0).map(|(_, ch)| (inventory::pack_addr(p.pack_open), ch.slots.clone())) };
    let creations: Vec<Thing> = w.creations.iter().map(|c| c.1.thing()).filter(|t| !w.retired.contains(t)).collect();
    let hud = HudView {
        hp: (p.hp.max(0) / 1000) as u16, hp_max: (p.hp_max / 1000) as u16, food: (p.food.max(0) / 1000) as u16, food_max: 100, stamina: (p.stamina.max(0) / 1000) as u16, sway, sway_max,
        breath: if p.breath < 300 { Some((p.breath.max(0) / 3) as u16) } else { None },
        slots: w.inv.slots.clone(), selected: p.selected, target_name, target_note, mode: w.settings.mode, spells: if w.settings.mode == GameMode::Creative { w.all_spells.clone() } else { p.spells.clone() }, spell: p.spell, strain: w.magic.strain(BlockPos::from_vec(p.pos)),
        known_recipes: w.inv.known.clone(), stations: w.stations.clone(),
        crafting: w.inv.jobs.first().map(|j| (j.recipe, 1.0 - j.ticks_left as f32 / j.total.max(1) as f32)),
        crate_open, talk, laws: w.laws_view.clone(), history: w.history_arc.clone(), pressures: w.pressures.clone(), settings: w.settings_arc.clone(),
        biome: reg.biome(p.biome).map(|b| b.name.clone()).unwrap_or_default(), pos: BlockPos::from_vec(p.pos), creations,
        hint: if p.hint_until > w.tick { p.hint.clone() } else { String::new() },
        gifts: crate::gifts::views(w), wonder: crate::gifts::wonder(w), quests: crate::story::quests(w), clues: w.story.clues(&w.settings), boss: crate::bosses::view(w), making: crate::proving::hook::making(&w.proving), ideas: crate::guide::ideas(w), met: if w.hud.met.len() == w.gifts.met.len() { w.hud.met.clone() } else { Arc::new(w.gifts.met.iter().copied().collect()) },
        };
    w.hud = Arc::new(hud);
}

/// Name of what the crosshair is on, and one line about it.
fn target_text(w: &World) -> (String, String) {
    let p = &w.player; let reg = &w.reg;
    if !p.target_entity.is_none() && let Some(e) = w.ents.get(p.target_entity) {
        let name = if e.kind == EntKind::Villager { w.mind.name(e.id).map(|s| s.to_string()).unwrap_or_else(|| "Villager".into()) } else { reg.species.get(e.def as usize).map(|d| d.name.clone()).unwrap_or_default() };
        let note = if e.kind == EntKind::Villager { "Talk".to_string() } else if e.owner == EntityId::PLAYER { "Yours".to_string() } else { String::new() };
        return (name, note);
    }
    let Some((at, _)) = p.target else { return (String::new(), String::new()) };
    let cell = w.get_cell(at); if cell.is_air() { return (String::new(), String::new()); }
    let d = reg.block(cell.block());
    let held = w.inv.get(p.selected);
    let note = match d.role {
        BlockRole::Sign => w.signs.get(&at).cloned().unwrap_or_default(), BlockRole::Crate => "Open".to_string(), BlockRole::Cairn => "Your things are inside".to_string(), BlockRole::Bed => "Rest".to_string(), BlockRole::Door => "Open or close".to_string(), BlockRole::Bell => "Ring".to_string(), BlockRole::Station => d.station.label().to_string(),
        _ => match crate::player::dig_ticks(w, cell.block(), held) { None => "Cannot be broken".to_string(), Some((_, false)) if w.settings.mode != GameMode::Creative => format!("Needs a better {}", d.tool.label()), _ => String::new() },
    };
    (d.name.clone(), note)
}

impl World {
    pub fn snapshot(&self, out: &mut Snapshot) { fill(self, out) }

    /// Sections whose blocks or light changed, hand edits and nearest first. At most
    /// `limits::DIRTY_SECTIONS_PER_TICK` per call (more while a whole area is arriving); the rest comes next call.
    pub fn voxel_events(&mut self, out: &mut Vec<VoxelEvent>) {
        for c in self.cols.gone.drain(..) { out.push(VoxelEvent::ColumnGone(c)); }
        if !self.cols.any_mesh_dirty { return; }
        let pc = self.player_column();
        let mut cand: Vec<(bool, i64, ColumnPos)> = Vec::new();
        for c in &self.cols.order { if let Some(l) = self.cols.get(*c) && l.mesh_dirty != 0 { cand.push((l.urgent == 0, c.dist2(pc), *c)); } }
        cand.sort();
        let total: u32 = cand.iter().map(|c| self.cols.get(c.2).map(|l| l.mesh_dirty.count_ones()).unwrap_or(0)).sum();
        let cap = if total > 256 { 512 } else { limits::DIRTY_SECTIONS_PER_TICK as u32 };
        let mut sent = 0u32;
        for (_, _, c) in &cand {
            if sent >= cap { break; }
            let Some(l) = self.cols.get_mut(*c) else { continue };
            // urgent sections of this column first
            for pass in 0..2 { for sy in 0..8usize {
                let bit = 1u8 << sy;
                if l.mesh_dirty & bit == 0 || (pass == 0 && l.urgent & bit == 0) || sent >= cap { continue; }
                out.push(VoxelEvent::Section { pos: c.section(sy as i32), blocks: l.col.sections[sy].clone(), light: l.col.light[sy].clone(), version: l.version[sy], urgent: l.urgent & bit != 0 });
                l.mesh_dirty &= !bit; l.urgent &= !bit; sent += 1;
            } }
        }
        self.cols.any_mesh_dirty = total > sent;
    }

    pub fn render_events(&mut self, out: &mut Vec<RenderEvent>) {
        if self.people_dirty { self.people_dirty = false; out.push(RenderEvent::People(Arc::new(self.people.clone()))); }
        out.append(&mut self.render);
    }

    /// Fingerprint of everything that decides the future of the simulation. Light is derived and left out.
    /// Meant for tests and benchmarks: it walks every loaded cell.
    pub fn state_hash(&self) -> u64 {
        let mut h = mix(0x5157_A7E5, self.tick);
        for (name, bytes) in crate::save::blobs(self) { let mut b = rng::hash_str(name); for chunk in bytes.chunks(8) { let mut v = [0u8; 8]; v[..chunk.len()].copy_from_slice(chunk); b = b.rotate_left(5) ^ u64::from_le_bytes(v); b = b.wrapping_mul(0x517C_C1B7_2722_0A95); } h = mix(h, b ^ bytes.len() as u64); }
        for c in &self.cols.order { if let Some(l) = self.cols.get(*c) { for sy in 0..8 { h = mix(h, l.col.sections[sy].content_hash() ^ rng::hash_pos(sy as u64, c.x, sy as i32, c.z)); } } }
        for (pos, p) in &self.parked { h = mix(h, p.section.content_hash() ^ rng::hash_pos(9, pos.x, pos.y, pos.z)); }
        h
    }
    /// Same as `state_hash` but says which part differs: (name, hash) per saved blob plus the voxels.
    pub fn state_hash_parts(&self) -> Vec<(String, u64)> {
        let mut out: Vec<(String, u64)> = crate::save::blobs(self).into_iter().map(|(n, b)| (n.to_string(), b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, x| (h ^ *x as u64).wrapping_mul(0x100_0000_01b3)))).collect();
        let mut v = 0u64; for c in &self.cols.order { if let Some(l) = self.cols.get(*c) { for sy in 0..8 { v = mix(v, l.col.sections[sy].content_hash() ^ rng::hash_pos(sy as u64, c.x, sy as i32, c.z)); } } }
        out.push(("voxels".into(), v)); out.push(("columns".into(), self.cols.order.len() as u64));
        out
    }

    pub fn signature(&self) -> ws_law::Signature { self.law.signature(self) }
}
