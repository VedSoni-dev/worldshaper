//! Column streaming. Which columns are active is a function of where the player has been, never of when a
//! worker finished: a column becomes visible to the sim at the tick it enters R_BLOCK, and leaves beyond R_UNLOAD.
use crate::world::{Parked, World};
use std::sync::Arc;
use ws_types::{limits::*, *};
use ws_voxel::{Column, Section};

/// Columns whose arrival is announced to the rule engine and the creatures per tick after a boot or a jump.
const BOOT_HOOKS_PER_TICK: usize = 48;

#[inline] fn cheb(a: ColumnPos, b: ColumnPos) -> i32 { (a.x - b.x).abs().max((a.z - b.z).abs()) }

impl World {
    #[inline] pub fn player_column(&self) -> ColumnPos { BlockPos::from_vec(self.player.pos).column() }
    /// Active columns within R_TICK of the player, sorted: where blocks get rule, fluid, fire and growth ticks.
    pub fn tick_columns(&self) -> impl Iterator<Item = ColumnPos> + '_ { let pc = self.player_column(); self.cols.order.iter().copied().filter(move |c| cheb(*c, pc) <= R_TICK) }
    /// Inside the ring where blocks tick.
    #[inline] pub fn ticks_at(&self, p: BlockPos) -> bool { cheb(p.column(), self.player_column()) <= R_TICK && self.cols.has(p.column()) }

    /// Columns the sim wants, nearest first: everything it must have before the next tick, then the prefetch ring.
    pub fn wanted(&self, out: &mut Vec<ColumnPos>) {
        out.clear();
        let pc = self.player_column();
        for c in &self.must_have { if !self.cols.has(*c) && !self.cols.staged.contains_key(c) { out.push(*c); } }
        let v = self.player.vel;
        let ahead = ColumnPos::new(pc.x + if v.x > 2.0 { 1 } else if v.x < -2.0 { -1 } else { 0 }, pc.z + if v.z > 2.0 { 1 } else if v.z < -2.0 { -1 } else { 0 });
        for dz in -R_PREFETCH - 1..=R_PREFETCH + 1 { for dx in -R_PREFETCH - 1..=R_PREFETCH + 1 {
            let c = ColumnPos::new(pc.x + dx, pc.z + dz);
            let d = cheb(c, pc);
            if d > R_PREFETCH && cheb(c, ahead) > R_PREFETCH { continue; }
            if self.cols.has(c) || self.cols.staged.contains_key(&c) || self.must_have.contains(&c) { continue; }
            out.push(c);
        } }
        out.sort_by(|a, b| { let (da, db) = (cheb(*a, pc), cheb(*b, pc)); let (ia, ib) = (da > R_BLOCK, db > R_BLOCK); ia.cmp(&ib).then(da.cmp(&db)).then(a.dist2(pc).cmp(&b.dist2(pc))).then(a.cmp(b)) });
    }

    /// Hand in a generated column (blocks, biomes, height and its own light). It stays invisible until the
    /// player's position makes it active.
    pub fn provide(&mut self, c: Column) {
        let pc = self.player_column();
        if self.cols.has(c.pos) { return; }
        if cheb(c.pos, pc) > R_UNLOAD && !self.must_have.contains(&c.pos) { return; }
        // before the first tick (new world or loaded save) the columns the sim will start with go straight in
        // and their light is joined here, a slice per column, so that the first tick has nothing heavy left
        if self.booting && (cheb(c.pos, pc) <= R_BLOCK || self.must_have.contains(&c.pos)) {
            self.boot_new.push(c.pos);
            place(self, c);
            // outside any tick, so generous: the tick that follows should find the light all but settled
            let l = &mut self.lightq; l.engine.run(&mut self.cols, &l.table, LIGHT_NODES_PER_TICK * 4);
            return;
        }
        if self.cols.staged.len() >= MAX_COLUMNS { return; }
        // edits parked for this column go in now, outside the tick (relighting a column costs 0.3 ms)
        let mut c = c; apply_parked(self, &mut c);
        self.lightq.outdated.remove(&c.pos);
        self.cols.staged.insert(c.pos, c);
    }

    /// False while a column inside R_BLOCK (or one that was active when the world was saved) is missing:
    /// do not tick, wait.
    pub fn ready(&self) -> bool {
        let pc = self.player_column();
        for c in &self.must_have { if !self.cols.has(*c) && !self.cols.staged.contains_key(c) { return false; } }
        for dz in -R_BLOCK..=R_BLOCK { for dx in -R_BLOCK..=R_BLOCK { let c = ColumnPos::new(pc.x + dx, pc.z + dz); if !self.cols.has(c) && !self.cols.staged.contains_key(&c) { return false; } } }
        true
    }

    /// Headless and tests: generate everything `wanted` asks for right now with the world's own generator.
    pub fn pump_sync(&mut self) {
        let mut v = std::mem::take(&mut self.scratch_cols);
        self.wanted(&mut v);
        for c in v.drain(..) { let col = self.generator.column(c); self.provide(col); }
        self.scratch_cols = v;
    }

    /// Sections edited since the last call (never pristine generated ones), for the save thread.
    pub fn take_dirty(&mut self) -> Vec<(SectionPos, Arc<Section>)> {
        let mut out = Vec::new();
        for i in 0..self.cols.order.len() {
            let c = self.cols.order[i];
            let Some(l) = self.cols.get_mut(c) else { continue };
            if l.save_dirty == 0 { continue; }
            for sy in 0..8 { if l.save_dirty & (1 << sy) != 0 { out.push((c.section(sy), l.col.sections[sy as usize].clone())); } }
            l.save_dirty = 0;
        }
        let tick = self.tick;
        for (pos, p) in self.parked.iter_mut() { if p.taken.is_none() { out.push((*pos, p.section.clone())); p.taken = Some(tick); } }
        out
    }

    /// Edited sections of a saved world (headless loads and tests; the app's store applies them when it
    /// generates columns instead). Call before the first `provide`.
    pub fn restore_sections(&mut self, secs: Vec<(SectionPos, Arc<Section>)>) {
        for (pos, s) in secs { if pos.in_height() { self.parked.insert(pos, Parked { section: s, taken: None }); } }
    }
}

/// The player was moved far in one tick (respawn, teleport, waystone): drop what is now out of range at once, in
/// sorted order, and let the columns of the new place go straight in as they are provided, as at world start.
/// The tick after has only the hooks left to run, so no single tick carries the whole move.
pub(crate) fn jumped(w: &mut World) {
    let pc = w.player_column();
    let mut far = std::mem::take(&mut w.scratch_cols); far.clear();
    for c in &w.cols.order { if cheb(*c, pc) > R_UNLOAD { far.push(*c); } }
    for c in far.drain(..) { deactivate(w, c); }
    w.scratch_cols = far;
    w.cols.staged.retain(|c, _| cheb(*c, pc) <= R_UNLOAD + 1);
    // columns that wait in the prefetch ring go in with the rest when the next tick begins (`land`): what the world is after this
    // tick, and what a save of it holds, must not depend on how far ahead the workers happened to be
    w.booting = true;
}

/// Before the tick after a jump: everything the new place needs is here (`ready`), so what was still waiting goes in, all at once.
pub(crate) fn land(w: &mut World) {
    if !w.booting { return; }
    let pc = w.player_column();
    let near: Vec<ColumnPos> = w.cols.staged.keys().copied().filter(|c| cheb(*c, pc) <= R_BLOCK).collect();
    for c in near { if let Some(col) = w.cols.staged.remove(&c) { w.boot_new.push(c); place(w, col); } }
}

/// Start of every tick: activate what the player reached, drop what is far behind.
pub(crate) fn step(w: &mut World) {
    let pc = w.player_column();
    if w.booting {
        // the columns are already in place; the other systems hear of them in sorted order, a batch per tick
        w.booting = false;
        let mut must = std::mem::take(&mut w.must_have); must.sort();
        w.boot_new.sort_by(|a, b| b.cmp(a)); w.boot_new.dedup();
        // a new or loaded world has its light finished before anything reads it. So has a short jump that kept some of the old columns:
        // those stood at the rim, and how bright a rim is depends on neighbours long gone (a loaded world never had them), so grass
        // would live in one and wither in the other. After a long jump everything is new and the light is budgeted
        if !must.is_empty() || w.tick <= 1 || w.cols.order.len() > w.boot_new.len() { crate::light::settle(w); }
        // columns that were active when the world was saved are told of at once (it must continue exactly as it was); those nobody
        // had been told of yet wait their turn below, as they did before
        if !must.is_empty() {
            w.restoring = true;
            let (mut back, wait): (Vec<ColumnPos>, Vec<ColumnPos>) = std::mem::take(&mut w.boot_new).into_iter().partition(|c| must.binary_search(c).is_ok());
            w.boot_new = wait;
            while let Some(c) = back.pop() { if w.cols.has(c) { crate::rules::on_column(w, c, true); crate::spawn::on_column(w, c, true); } }
            w.restoring = false;
        }
    }
    for _ in 0..BOOT_HOOKS_PER_TICK { let Some(c) = w.boot_new.pop() else { break }; if w.cols.has(c) { crate::rules::on_column(w, c, true); crate::spawn::on_column(w, c, true); } }
    // ---- unload beyond R_UNLOAD (all at once: the set must not depend on how fast we got here)
    let mut far = std::mem::take(&mut w.scratch_cols); far.clear();
    for c in &w.cols.order { if cheb(*c, pc) > R_UNLOAD { far.push(*c); } }
    for c in far.drain(..) { deactivate(w, c); }
    w.scratch_cols = far;
    if !w.cols.staged.is_empty() { w.cols.staged.retain(|c, _| cheb(*c, pc) <= R_UNLOAD + 1); }
    // ---- activate inside R_BLOCK, in sorted order
    let must = std::mem::take(&mut w.must_have);
    w.restoring = !must.is_empty();
    for c in &must { if !w.cols.has(*c) && let Some(col) = w.cols.staged.remove(c) { activate(w, col); } }
    let fresh = w.restoring;
    w.restoring = false;
    for dz in -R_BLOCK..=R_BLOCK { for dx in -R_BLOCK..=R_BLOCK {
        let c = ColumnPos::new(pc.x + dx, pc.z + dz);
        if !w.cols.has(c) && let Some(col) = w.cols.staged.remove(&c) { activate(w, col); }
    } }
    // a world that just started or came back from a save gets its light complete before anything reads it
    if fresh { crate::light::settle(w); }
    // ---- parked copies that the save thread has had for a minute are no longer needed here
    if w.tick.is_multiple_of(200) && !w.parked.is_empty() { let t = w.tick; w.parked.retain(|_, p| p.taken.is_none_or(|at| t.saturating_sub(at) < 1200)); }
}

fn activate(w: &mut World, col: Column) {
    let pos = col.pos;
    place(w, col);
    crate::rules::on_column(w, pos, true);
    crate::spawn::on_column(w, pos, true);
}

/// Put the parked (edited, unloaded) sections of this column into it; relight only if something changed.
fn apply_parked(w: &mut World, col: &mut Column) {
    if w.parked.is_empty() { return; }
    let mut changed = false;
    for sy in 0..COLUMN_SECTIONS { if let Some(p) = w.parked.get(&col.pos.section(sy)) && !Arc::ptr_eq(&col.sections[sy as usize], &p.section) { col.sections[sy as usize] = p.section.clone(); changed = true; } }
    if changed { col.recompute_height(); let l = &mut w.lightq; col.light_with(&l.table, &mut l.scratch); }
}

/// Put a column into the world: parked edits, storage, light borders, neighbours' meshes. No hooks.
fn place(w: &mut World, mut col: Column) {
    let pos = col.pos;
    // edits this session that the provider may not have seen yet win (usually already applied at `provide`)
    apply_parked(w, &mut col);
    if w.lightq.outdated.remove(&pos) || w.lightq.lawful { let l = &mut w.lightq; col.light_with(&l.table, &mut l.scratch); }
    let mut edited = 0u8; let mut dirty = 0u8;
    for sy in 0..COLUMN_SECTIONS { if let Some(p) = w.parked.remove(&pos.section(sy)) { edited |= 1 << sy; if p.taken.is_none() { dirty |= 1 << sy; } } }
    // a wrap collision (after a long teleport) evicts the old column properly first
    let slot_mate = w.cols.order.iter().copied().find(|c| *c != pos && (c.x & 31) == (pos.x & 31) && (c.z & 31) == (pos.z & 31));
    if let Some(old) = slot_mate { deactivate(w, old); }
    let tick = w.tick;
    w.cols.insert(col, tick);
    if let Some(l) = w.cols.get_mut(pos) { l.edited = edited; l.save_dirty = dirty; }
    // while booting the light is joined right away (we are outside the tick); otherwise a few columns per tick
    if w.booting { w.lightq.engine.column_added(pos); } else { w.lightq.joining.push_back(pos); }
    // neighbours meshed their border against nothing: they must look again
    for dz in -1..=1 { for dx in -1..=1 { if (dx != 0 || dz != 0) && let Some(n) = w.cols.get_mut(ColumnPos::new(pos.x + dx, pos.z + dz)) { n.mesh_dirty = 0xFF; for v in &mut n.version { *v = v.wrapping_add(1); } } } }
}

fn deactivate(w: &mut World, pos: ColumnPos) {
    if !w.cols.has(pos) { return; }
    // a column nobody was told about yet leaves as quietly as it came
    let unannounced = w.boot_new.iter().position(|c| *c == pos);
    if let Some(i) = unannounced { w.boot_new.remove(i); }
    else { crate::rules::on_column(w, pos, false); crate::spawn::on_column(w, pos, false); }
    // nothing may live in unloaded space, except things that must never vanish (they freeze in place)
    for e in &mut w.ents.list { if e.alive && !e.persist && BlockPos::from_vec(e.pos).column() == pos { e.alive = false; } }
    let Some(mut l) = w.cols.remove(pos) else { return };
    let tick = w.tick;
    for sy in 0..COLUMN_SECTIONS {
        let bit = 1u8 << sy;
        if l.edited & bit == 0 { continue; }
        let sec = std::mem::take(&mut l.col.sections[sy as usize]);
        w.parked.insert(pos.section(sy), Parked { section: sec, taken: if l.save_dirty & bit != 0 { None } else { Some(tick) } });
    }
}
