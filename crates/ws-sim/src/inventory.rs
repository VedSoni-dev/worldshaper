//! The player's slots, crafting through `ws_create::craft_plan`, station jobs, crates and cairns.
use crate::world::{Chest, CraftJob, World};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use ws_types::*;

pub const CRATE_SLOTS: usize = 32;
/// Bag slots a tame pack animal carries for you.
pub const PACK_SLOTS: usize = 16;
/// Saddlebags have no place in the world: the UI addresses them as a crate at this height, x = the animal's id.
pub const PACK_Y: i32 = -4096;
pub fn pack_addr(id: EntityId) -> BlockPos { BlockPos::new(id.0 as i32, PACK_Y, 0) }
pub const JOB_QUEUE: usize = 4;

/// 0..9 hotbar, 9..45 bag, 45..49 armour (head, chest, legs, feet). Every change bumps `ver` (HUD rebuild).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Inventory {
    pub slots: Vec<ItemStack>,
    /// Change counter for the HUD; not part of the saved state.
    #[serde(skip)] pub ver: u32,
    /// Every thing ever held, sorted (recipe discovery).
    pub held: Vec<Thing>,
    pub jobs: Vec<CraftJob>,
    /// Recipes the player can see in the list, sorted by key.
    #[serde(skip)] pub known: Vec<Sym>, #[serde(skip)] pub(crate) known_ver: u32, #[serde(skip)] pub(crate) known_reg: u32,
}
impl Default for Inventory { fn default() -> Self { Inventory { slots: vec![ItemStack::default(); SLOTS], ver: 1, held: Vec::new(), jobs: Vec::new(), known: Vec::new(), known_ver: 0, known_reg: 0 } } }

/// Largest stack of a thing.
pub fn stack_max(reg: &Registry, t: Thing) -> u16 { match t.kind { ThingKind::Item => reg.item(t.key).map(|d| d.stack.max(1)).unwrap_or(64), ThingKind::Block => 99, _ => 1 } }
fn same(a: &ItemStack, b: &ItemStack) -> bool { a.thing == b.thing && a.material == b.material && a.tuned == b.tuned && a.wear == b.wear }

impl Inventory {
    #[inline] pub fn touch(&mut self) { self.ver = self.ver.wrapping_add(1); }
    pub fn get(&self, slot: u8) -> Option<&ItemStack> { self.slots.get(slot as usize).filter(|s| !s.is_empty()) }
    pub fn count(&self, t: Thing) -> u32 { self.slots[..ARMOR_AT].iter().filter(|s| s.thing == t && !s.is_empty()).map(|s| s.count as u32).sum() }
    fn note_held(&mut self, t: Thing) { if let Err(i) = self.held.binary_search(&t) && self.held.len() < 4096 { self.held.insert(i, t); } }
    /// Add to matching stacks first, then to the first empty slot (hotbar before bag). Returns what did not fit.
    pub fn add(&mut self, reg: &Registry, mut st: ItemStack) -> u16 {
        if st.is_empty() { return 0; }
        let max = stack_max(reg, st.thing);
        self.note_held(st.thing); self.touch();
        if max > 1 { for s in self.slots[..ARMOR_AT].iter_mut() { if st.count == 0 { break; }
        if !s.is_empty() && same(s, &st) && s.count < max { let n = (max - s.count).min(st.count); s.count += n; st.count -= n; } } }
        for s in self.slots[..ARMOR_AT].iter_mut() { if st.count == 0 { break; }
        if s.is_empty() { let n = max.min(st.count); *s = ItemStack { count: n, ..st.clone() }; st.count -= n; } }
        st.count
    }
    /// Remove up to `count` of a thing from hotbar and bag. Returns how many were removed.
    pub fn take(&mut self, t: Thing, mut count: u32) -> u32 {
        let want = count;
        for s in self.slots[..ARMOR_AT].iter_mut().rev() { if count == 0 { break; }
        if !s.is_empty() && s.thing == t { let n = (s.count as u32).min(count); s.count -= n as u16; count -= n; if s.count == 0 { *s = ItemStack::default(); } } }
        if want != count { self.touch(); }
        want - count
    }
    /// Remove from one slot. Returns the removed stack (count 0 when the slot was empty).
    pub fn take_slot(&mut self, slot: u8, count: u16) -> ItemStack {
        let Some(s) = self.slots.get_mut(slot as usize) else { return ItemStack::default() };
        if s.is_empty() || count == 0 { return ItemStack::default(); }
        let n = s.count.min(count); let mut out = s.clone(); out.count = n; s.count -= n; if s.count == 0 { *s = ItemStack::default(); }
        self.touch(); out
    }
    /// Move or swap stacks between two slots (`count` 0 = everything).
    pub fn move_stack(&mut self, reg: &Registry, from: u8, to: u8, count: u16) -> bool {
        let (f, t) = (from as usize, to as usize);
        if f == t || f >= SLOTS || t >= SLOTS || self.slots[f].is_empty() { return false; }
        // armour slots only take the right piece
        let fits = |slot: usize, st: &ItemStack| -> bool { if slot < ARMOR_AT || st.is_empty() { return true; } let want = [ArmorSlot::Head, ArmorSlot::Chest, ArmorSlot::Legs, ArmorSlot::Feet][slot - ARMOR_AT]; st.thing.kind == ThingKind::Item && reg.item(st.thing.key).is_some_and(|d| d.slot == want) };
        if !fits(t, &self.slots[f]) { return false; }
        let n = if count == 0 { self.slots[f].count } else { count.min(self.slots[f].count) };
        if self.slots[t].is_empty() {
            let mut moved = self.slots[f].clone(); moved.count = n; self.slots[f].count -= n; if self.slots[f].count == 0 { self.slots[f] = ItemStack::default(); } self.slots[t] = moved;
        } else if same(&self.slots[t], &self.slots[f]) && t < ARMOR_AT {
            let max = stack_max(reg, self.slots[t].thing); let room = max.saturating_sub(self.slots[t].count); let m = n.min(room); if m == 0 { return false; }
            self.slots[t].count += m; self.slots[f].count -= m; if self.slots[f].count == 0 { self.slots[f] = ItemStack::default(); }
        } else { if !fits(f, &self.slots[t]) { return false; } self.slots.swap(f, t); }
        self.touch(); true
    }
}

/// Stations within reach of the player: Hand plus every station block within 5 m.
pub fn stations(w: &World, out: &mut Vec<StationKind>) {
    out.clear(); out.push(StationKind::Hand);
    let c = BlockPos::from_vec(w.player.pos + Vec3::new(0.0, 1.0, 0.0));
    for dy in -3..=3 { for dz in -5..=5 { for dx in -5..=5 {
        let cell = w.get_cell(c.offset(dx, dy, dz)); if cell.is_air() { continue; }
        let d = w.reg.block(cell.block());
        if d.role == BlockRole::Station && d.station != StationKind::Hand && !out.contains(&d.station) { out.push(d.station); }
    } } }
    out.sort();
}

/// Recipes shown in the list: known from the start, or all exact inputs have been held at some time.
pub fn refresh_known(w: &mut World) {
    if w.inv.known_ver == w.inv.ver && w.inv.known_reg == w.reg.version && w.inv.ver != 0 { return; }
    if w.inv.ver == 0 { w.inv.ver = 1; }
    let reg = w.reg.clone(); let inv = &mut w.inv;
    let mut known: Vec<Sym> = Vec::with_capacity(reg.recipes.len());
    for r in &reg.recipes {
        let seen = r.known || r.inputs.iter().all(|(ing, _)| match ing { Ingredient::Exact(t) => inv.held.binary_search(t).is_ok(), Ingredient::Tag(tag) => inv.held.iter().any(|h| reg.tags(*h).contains(tag)) });
        if seen { known.push(r.key); }
    }
    known.sort();
    inv.known = known; inv.known_ver = inv.ver; inv.known_reg = reg.version;
}

fn fuel_units(reg: &Registry, t: Thing) -> u32 { let p = reg.props(t); if !reg.tags(t).contains(&sym!("fuel")) && p.get(Prop::Fuel) == 0 { 0 } else { (p.get(Prop::Fuel) as u32 / 10).max(1) } }

/// Command::Craft. Inputs are taken at once; the output arrives at once for hand recipes or after the
/// station has worked through the job.
pub fn craft(w: &mut World, recipe: Sym, count: u8, material: u8) -> bool {
    let reg = w.reg.clone();
    let Some(r) = reg.recipe(recipe) else { return false };
    let count = count.clamp(1, 64);
    let mut st = Vec::new(); stations(w, &mut st);
    if !st.contains(&r.station) { deny(w, "You need to stand by the right station."); return false; }
    if r.ticks > 0 && w.inv.jobs.len() >= JOB_QUEUE { deny(w, "The station is busy."); return false; }
    let mat = if material == 255 { None } else { Some(material) };
    let creative = w.settings.mode == GameMode::Creative;
    let mut mat_key = Sym::NONE;
    if let Some(m) = mat && let Some(s) = w.inv.get(m) { mat_key = s.thing.key; }
    if !creative {
        let Some(plan) = ws_create::craft_plan(r, count, &w.inv.slots[..ARMOR_AT], mat, &reg) else { deny(w, "Something is missing."); return false };
        // no material named: it is made of whatever the plan took
        if r.material_units > 0 && mat.is_none() && let Some(s) = w.inv.slots[..ARMOR_AT].iter().find(|s| !s.is_empty() && s.count as u32 >= r.material_units as u32 * count as u32 && reg.makes(r, s.thing)) { mat_key = s.thing.key; }
        // fuel comes from whatever is left after the inputs
        let need_fuel = r.fuel as u32 * count as u32;
        if need_fuel > 0 {
            let mut have = 0u32;
            for (i, s) in w.inv.slots[..ARMOR_AT].iter().enumerate() { if s.is_empty() { continue; } let used: u16 = plan.iter().filter(|p| p.0 as usize == i).map(|p| p.1).sum(); have += fuel_units(&reg, s.thing) * s.count.saturating_sub(used) as u32; }
            if have < need_fuel { deny(w, "Not enough fuel."); return false; }
        }
        for (slot, n) in &plan { w.inv.take_slot(*slot, *n); }
        let mut left = need_fuel;
        // cheapest fuel first so char is not wasted on bread
        while left > 0 {
            let mut best: Option<(usize, u32)> = None;
            for (i, s) in w.inv.slots[..ARMOR_AT].iter().enumerate() { if s.is_empty() { continue; } let u = fuel_units(&reg, s.thing); if u > 0 && best.is_none_or(|b| u < b.1) { best = Some((i, u)); } }
            let Some((i, u)) = best else { break };
            w.inv.take_slot(i as u8, 1); left = left.saturating_sub(u);
        }
    }
    if r.ticks == 0 || creative { finish(w, recipe, count, mat_key); }
    else { w.inv.jobs.push(CraftJob { recipe, left: count, ticks_left: r.ticks, total: r.ticks, material: mat_key }); w.inv.touch(); let at = w.player.pos; w.sound(at, sym!("craft"), 0.6, 0.9); }
    true
}

fn finish(w: &mut World, recipe: Sym, count: u8, material: Sym) {
    let reg = w.reg.clone();
    let Some(r) = reg.recipe(recipe) else { return };
    let total = r.output.1 as u32 * count as u32;
    let max = stack_max(&reg, r.output.0) as u32; let mut left = total;
    while left > 0 {
        let n = left.min(max) as u16; left -= n as u32;
        let mut st = ItemStack::new(r.output.0, n); if r.material_units > 0 { st.material = material; }
        w.give_stack(st);
    }
    let at = BlockPos::from_vec(w.player.pos);
    w.emit(at, EntityId::PLAYER, EventKind::Crafted { thing: r.output.0, count: total.min(u16::MAX as u32) as u16 });
    let p = w.player.pos; w.sound(p, sym!("craft"), 0.8, 1.0);
}

/// Tick phase "inventory/crafting": station jobs run one at a time, also while the player is elsewhere.
pub fn step(w: &mut World) {
    if let Some(j) = w.inv.jobs.first_mut() {
        let speed = w.time.lapse.clamp(1, 600) as u16;
        j.ticks_left = j.ticks_left.saturating_sub(speed);
        if j.ticks_left == 0 {
            let (recipe, material) = (j.recipe, j.material);
            j.left -= 1; j.ticks_left = j.total;
            if j.left == 0 { w.inv.jobs.remove(0); }
            w.inv.touch();
            finish(w, recipe, 1, material);
        }
    }
    if w.tick.is_multiple_of(10) { refresh_known(w); }
}

pub(crate) fn deny(w: &mut World, why: &str) { let p = w.player.pos; w.sound(p, sym!("deny"), 0.6, 1.0); w.player.hint.clear(); w.player.hint.push_str(why); w.player.hint_until = w.tick + 60; w.hud_dirty = true; }

/// A crate nobody has opened yet that stands in a generated structure holds that structure's loot: the same
/// world and place always give the same things. Pages of spells in it are learned on the spot.
pub fn first_open(w: &mut World, at: BlockPos) {
    if w.chests.contains_key(&at) || w.def_at(at).role != BlockRole::Crate { return; }
    let reg = w.reg.clone();
    let mut slots = vec![ItemStack::default(); CRATE_SLOTS]; let mut n = 0;
    // each place pays out once, whatever is put there afterwards
    if w.looted.len() < 8192 && w.looted.insert(at) {
        for mut st in w.generator.crate_loot(at) {
            if st.is_empty() || !reg.exists(st.thing) || !matches!(st.thing.kind, ThingKind::Block | ThingKind::Item | ThingKind::Spell) || n >= CRATE_SLOTS { continue; }
            st.count = if st.thing.kind == ThingKind::Spell { 1 } else { st.count.min(stack_max(&reg, st.thing)) };
            slots[n] = st; n += 1;
        }
        // a find worth a line in the book: what this place was
        if n > 0 && let Some(d) = w.generator.structure_at(at).and_then(|k| reg.structure(k)) && !d.lore.is_empty() {
            let line = format!("You opened a crate in {}.", d.name);
            w.law.record(HistoryEntry { id: EntryId(0), tick: w.tick, kind: EntryKind::Discovery, title: d.name.clone(), text: d.lore.clone(), cause: Cause { kind: CauseKind::Deed, actor: "you".into(), actor_id: EntityId::PLAYER, line, at, ..Default::default() }, law: None, believed: None, weight: 20 });
        }
    }
    w.chests.insert(at, Chest { slots, cairn: false, made: w.tick });
}

/// Is this block a container the player may open from where they stand?
pub fn chest_at(w: &World, at: BlockPos) -> bool {
    let c = w.get_cell(at); if c.is_air() { return false; }
    matches!(w.reg.block(c.block()).role, BlockRole::Crate | BlockRole::Cairn) && at.center().distance(w.player.pos + Vec3::new(0.0, 1.0, 0.0)) <= 6.5
}

/// Command::CrateMove.
pub fn crate_move(w: &mut World, at: BlockPos, from_crate: bool, slot: u8, count: u16) {
    if at.y == PACK_Y { pack_move(w, EntityId(at.x as u32), from_crate, slot, count); return; }
    if !chest_at(w, at) { return; }
    let reg = w.reg.clone();
    first_open(w, at);
    let cairn = w.reg.block(w.block(at)).role == BlockRole::Cairn;
    let chest = w.chests.entry(at).or_insert_with(|| Chest { slots: vec![ItemStack::default(); CRATE_SLOTS], cairn, made: 0 });
    if from_crate {
        let Some(s) = chest.slots.get_mut(slot as usize) else { return }; if s.is_empty() { return; }
        if s.thing.kind == ThingKind::Spell {
            // a page: it is read, not carried
            let key = s.thing.key; *s = ItemStack::default();
            if let Some(mut sp) = reg.spell(key).cloned() { ws_create::magic::compile(&mut sp); let name = sp.name.clone(); if crate::ops::learn_spell(w, sp) { w.toast(&name, "A page you can read. You know it now.", sym!("page")); } }
            w.inv.touch(); return;
        }
        let n = if count == 0 { s.count } else { count.min(s.count) };
        let mut moved = s.clone(); moved.count = n;
        let thing = moved.thing;
        let left = w.inv.add(&reg, moved);
        // helping yourself from a crate in somebody's house is theft, if somebody is there to own it
        if n > left && !cairn && w.looted.contains(&at) && w.generator.structure_at(at).is_some() {
            let mut owner: Option<(EntityId, f32)> = None; let c = at.center();
            w.ents.for_near(c, 24.0, |_, e| if e.kind == EntKind::Villager { let d = e.pos.distance_squared(c); if owner.is_none_or(|o| d < o.1 || (d == o.1 && e.id < o.0)) { owner = Some((e.id, d)); } });
            if let Some((from, _)) = owner { w.emit(at, EntityId::PLAYER, EventKind::Stole { from, thing }); }
        }
        let s = &mut w.chests.get_mut(&at).expect("chest").slots[slot as usize];
        s.count -= n - left; if s.count == 0 { *s = ItemStack::default(); }
    } else {
        if cairn { return; } // cairns only give back
        let Some(src) = w.inv.get(slot).cloned() else { return };
        let n = if count == 0 { src.count } else { count.min(src.count) };
        let max = stack_max(&reg, src.thing); let mut left = n;
        for s in chest.slots.iter_mut() { if left == 0 { break; }
        if !s.is_empty() && same(s, &src) && s.count < max { let m = (max - s.count).min(left); s.count += m; left -= m; } }
        for s in chest.slots.iter_mut() { if left == 0 { break; }
        if s.is_empty() { let m = max.min(left); *s = ItemStack { count: m, ..src.clone() }; left -= m; } }
        w.inv.take_slot(slot, n - left);
    }
    w.inv.touch();
    // an emptied cairn crumbles
    if cairn && w.chests.get(&at).is_some_and(|c| c.slots.iter().all(|s| s.is_empty())) {
        w.chests.remove(&at); w.set_cell_urgent(at, Cell::AIR);
        w.player.cairns.retain(|c| *c != at);
        if w.player.crate_open == Some(at) { w.player.crate_open = None; }
        w.fx(at.center(), sym!("crumble"), 0x9A9488, 10);
    }
}

/// A container block was broken or replaced: its contents fall out.
pub fn spill(w: &mut World, at: BlockPos) {
    let Some(ch) = w.chests.remove(&at) else { return };
    let mut r = w.rng(at.x as u32 as u64 ^ ((at.z as u32 as u64) << 32), 0x5B11);
    for s in ch.slots { if !s.is_empty() { let v = Vec3::new(r.frange(-1.5, 1.5), 3.0, r.frange(-1.5, 1.5)); if let Some(id) = w.drop_item(at.center(), s, v) && ch.cairn && let Some(e) = w.ents.get_mut(id) { e.persist = true; } } }
    w.player.cairns.retain(|c| *c != at);
    if w.player.crate_open == Some(at) { w.player.crate_open = None; }
}

// ------------------------------------------------------------------ pack animals

fn is_pack(w: &World, id: EntityId) -> bool {
    w.ents.get(id).is_some_and(|e| e.owner == EntityId::PLAYER && e.kind == EntKind::Creature && e.pos.distance(w.player.pos) <= 8.0 && w.reg.species.get(e.def as usize).is_some_and(|d| d.tags.contains(&sym!("pack"))))
}
/// Your nearest tame pack animal within 8 m.
pub fn pack_near(w: &World) -> Option<EntityId> {
    let mut best: Option<(EntityId, f32)> = None;
    w.ents.for_near(w.player.pos, 8.0, |_, e| { if e.owner == EntityId::PLAYER && e.kind == EntKind::Creature && w.reg.species.get(e.def as usize).is_some_and(|d| d.tags.contains(&sym!("pack"))) { let d = e.pos.distance_squared(w.player.pos); if best.is_none_or(|b| d < b.1 || (d == b.1 && e.id < b.0)) { best = Some((e.id, d)); } } });
    best.map(|b| b.0)
}
pub fn open_pack(w: &mut World, id: EntityId) {
    if !is_pack(w, id) { return; }
    let at = w.ents.get(id).map(|e| e.block_pos()).unwrap_or_default();
    w.packs.entry(id.0).or_insert_with(|| (at, Chest { slots: vec![ItemStack::default(); PACK_SLOTS], cairn: false, made: 0 }));
    w.player.pack_open = id; w.player.crate_open = None; w.hud_dirty = true;
    let p = at.center(); w.sound(p, sym!("open"), 0.6, 1.1);
}
/// Put a stack into the bags of a pack animal near you. Returns what did not fit.
pub fn pack_add(w: &mut World, st: ItemStack) -> u16 {
    let Some(id) = pack_near(w) else { return st.count };
    let reg = w.reg.clone(); let at = w.ents.get(id).map(|e| e.block_pos()).unwrap_or_default();
    let (_, chest) = w.packs.entry(id.0).or_insert_with(|| (at, Chest { slots: vec![ItemStack::default(); PACK_SLOTS], cairn: false, made: 0 }));
    let max = stack_max(&reg, st.thing); let mut left = st.count;
    for s in chest.slots.iter_mut() {
        if left == 0 { break; }
        if !s.is_empty() && same(s, &st) && s.count < max { let m = (max - s.count).min(left); s.count += m; left -= m; }
    }
    for s in chest.slots.iter_mut() {
        if left == 0 { break; }
        if s.is_empty() { let m = max.min(left); *s = ItemStack { count: m, ..st.clone() }; left -= m; }
    }
    if left != st.count { w.inv.touch(); }
    left
}
/// Keep track of where the animals are; bags of one that died or is gone fall where it last stood.
pub fn packs_check(w: &mut World) {
    if !w.player.pack_open.is_none() && !is_pack(w, w.player.pack_open) { w.player.pack_open = EntityId::NONE; w.hud_dirty = true; }
    if w.packs.is_empty() { return; }
    let mut gone: ArrayVec<u32, 8> = ArrayVec::new();
    for (id, (at, _)) in w.packs.iter_mut() { match w.ents.get(EntityId(*id)) { Some(e) if e.owner == EntityId::PLAYER => *at = e.block_pos(), _ => { let _ = gone.try_push(*id); } } }
    for id in gone {
        let Some((at, ch)) = w.packs.remove(&id) else { continue };
        for s in ch.slots { if !s.is_empty() && let Some(e) = w.drop_item(at.center(), s, Vec3::new(0.0, 2.0, 0.0)) && let Some(e) = w.ents.get_mut(e) { e.persist = true; } }
    }
}
fn pack_move(w: &mut World, id: EntityId, from_pack: bool, slot: u8, count: u16) {
    if !is_pack(w, id) { return; }
    let reg = w.reg.clone();
    let Some((_, chest)) = w.packs.get_mut(&id.0) else { return };
    if from_pack {
        let Some(s) = chest.slots.get_mut(slot as usize) else { return }; if s.is_empty() { return; }
        let n = if count == 0 { s.count } else { count.min(s.count) };
        let mut moved = s.clone(); moved.count = n;
        let left = w.inv.add(&reg, moved);
        if let Some((_, c)) = w.packs.get_mut(&id.0) { let s = &mut c.slots[slot as usize]; s.count -= n - left; if s.count == 0 { *s = ItemStack::default(); } }
    } else {
        let Some(src) = w.inv.get(slot).cloned() else { return };
        let n = if count == 0 { src.count } else { count.min(src.count) };
        let max = stack_max(&reg, src.thing); let mut left = n;
        for s in chest.slots.iter_mut() {
            if left == 0 { break; }
            if !s.is_empty() && same(s, &src) && s.count < max { let m = (max - s.count).min(left); s.count += m; left -= m; }
        }
        for s in chest.slots.iter_mut() {
            if left == 0 { break; }
            if s.is_empty() { let m = max.min(left); *s = ItemStack { count: m, ..src.clone() }; left -= m; }
        }
        w.inv.take_slot(slot, n - left);
    }
    w.inv.touch();
}
