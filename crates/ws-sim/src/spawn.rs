//! OWNER: creatures agent. Natural spawning, despawning, abstract populations.
//!
//! The world is cut into 64 m cells. Each cell holds a small table of animals that exist but are not loaded
//! (`CellPop`), filled from the habitats of the species that fit its biome. Animals are drawn from the table
//! when the player comes near and folded back into it when they are left behind, so hunting a place empty
//! is remembered and it refills slowly.
use crate::{entity::{bit, fire, flush_fires, refresh_body, State, CAT_DARK, CAT_GRAZER, CAT_PREDATOR}, path::{Grid, P_FLUID, P_HARM, P_SOLID}, world::{Entity, World}};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use ws_types::*;

/// Loaded animals allowed per cell at 100 % creature density: grazers, predators, dark (progression.md 13).
pub const CELL_CAPS: [u32; 3] = [12, 3, 8];
/// Loaded animals of one species allowed per 32 m section, and per cell when they breed.
pub const PER_SECTION: u32 = 6;
pub const BRED_PER_CELL: u32 = 8;
/// Backstop only: herds and packs are held by food and territory (creatures::breed) well before this.
pub const BRED_PER_SPECIES: u32 = 44;
pub const SPAWN_MIN: f32 = 24.0;
pub const SPAWN_MAX: f32 = 96.0;
pub const DESPAWN: f32 = 128.0;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PopRow { pub species: Sym, /** not loaded right now */ pub n: u8, /** what the cell carries */ pub cap: u8, /** tick since which none is left here (0 = some are) */ #[serde(default)] pub empty_since: u64 }
/// A kind was wiped out in a cell and another moved into the room it left.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Niche { pub cell: (i32, i32), pub lost: Sym, pub filled: Sym, pub tick: u64 }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CellPop { pub rows: Vec<PopRow>, /** species known when the table was last filled */ pub species_seen: u16 }

/// A pack with a den: a fixed band that lives in its territory from the first tick, is never lost to
/// distance, and grows back slowly (more slowly the more of it the player has killed).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pack { pub species: Sym, pub den: BlockPos, /** middle and radius of the territory */ pub center: BlockPos, pub r: u16, pub want: u8, /** members not loaded right now */ pub virt: u8, /** killed by the player */ pub losses: u16, pub next_birth: u64 }

#[inline] pub fn cell_of(x: i32, z: i32) -> (i32, i32) { (x >> 6, z >> 6) }
#[inline] fn cell_of_pos(p: Vec3) -> (i32, i32) { cell_of(p.x.floor() as i32, p.z.floor() as i32) }

/// Cap of a category after the world option and the law dials.
pub fn cat_cap(w: &World, cat: u8) -> u32 {
    let c = CELL_CAPS[cat.min(2) as usize] * w.settings.creature_pct as u32 * w.dial(Dial::CreatureRate) / 10_000;
    match cat { CAT_PREDATOR => c * w.dial(Dial::PredatorRate) / 100, CAT_DARK => c * w.dial(Dial::DarkRate) / 100, _ => c }
}
/// Room for births in a cell: the spawn cap, or the 100 % cap where natural spawning is turned off.
fn breed_cap(w: &World, cat: u8) -> u32 { if w.settings.creature_pct == 0 { CELL_CAPS[cat.min(2) as usize] } else { cat_cap(w, cat).max(2) } }
/// How much room a herd or pack needs between itself and the next of its kind, in metres, at the world's
/// creature density: 300 % packs them about 2.5 times as tight as 30 % spreads them thin.
pub fn spacing(w: &World, base: f32) -> f32 { (base * (100.0 / w.settings.creature_pct.clamp(10, 400) as f32).sqrt()).clamp(base * 0.5, base * 2.0) }
/// How many of a kind one range feeds, scaled the same way.
/// 0 % means that nothing new walks in, not that there is no room for the young of what is here (same as `breed_cap`).
pub fn range_room(w: &World, group_max: u8) -> u32 { let pct = if w.settings.creature_pct == 0 { 100 } else { w.settings.creature_pct.clamp(30, 300) }; ((group_max.max(2) as u32 + 2) * pct as u32 / 100).max(2) }
/// Loaded creatures of every species.
pub fn creature_total(w: &World) -> u32 { let n = w.creatures.kinds.len(); w.ents.census.iter().take(n).sum() }

/// Make one creature. Checks the hard caps (species, total, per section; per cell when `bred`).
pub(crate) fn make(w: &mut World, def: u16, at: Vec3, baby: bool, bred: bool) -> Option<EntityId> {
    let k = *w.creatures.kinds.get(def as usize)?;
    // nothing is born past the edge of the world (the ground near the edge reaches a little beyond it)
    let lim = w.settings.size.half_extent() as f32 - 1.0; if at.x.abs() > lim || at.z.abs() > lim { return None; }
    if !at.is_finite() || w.ents.census.get(def as usize).copied().unwrap_or(0) >= limits::PER_SPECIES as u32 || creature_total(w) >= limits::CREATURES as u32 { return None; }
    let sec = BlockPos::from_vec(at).section(); let cell = cell_of_pos(at);
    let (mut in_sec, mut in_cell, mut cat_in_cell) = (0, 0, 0);
    {
        let kinds = &w.creatures.kinds;
        w.ents.for_near(at, if bred { 91.0 } else { 48.0 }, |_, o| {
            if o.kind != EntKind::Creature || o.brain.state == State::Dead { return; }
            let same_cell = cell_of_pos(o.pos) == cell;
            if same_cell && kinds.get(o.def as usize).is_some_and(|x| x.cat == k.cat) { cat_in_cell += 1; }
            if o.def == def { if o.block_pos().section() == sec { in_sec += 1; }
                if same_cell { in_cell += 1; } }
        });
    }
    // births stop when the land is full: the same caps that limit spawning limit breeding
    if bred && w.ents.census.get(def as usize).copied().unwrap_or(0) >= if k.cat == CAT_PREDATOR { BRED_PER_SPECIES / 3 } else { BRED_PER_SPECIES } { return None; }
    if in_sec >= PER_SECTION || (bred && (in_cell >= BRED_PER_CELL || cat_in_cell >= breed_cap(w, k.cat))) { return None; }
    let reg = w.reg.clone(); let d = reg.species.get(def as usize)?;
    let mut rng = w.rng(w.ents.next_id as u64, 0x6d6b);
    let mut e = Entity::new(EntKind::Creature, at);
    e.def = def; e.species = d.key; e.props = reg.eff_species.get(def as usize).copied().unwrap_or(d.props);
    e.brain.set(bit::BABY, baby); e.brain.home = BlockPos::from_vec(at); e.brain.air = 300;
    e.hp_max = 0; refresh_body(&mut e, &k); e.hp = e.hp_max;
    // hunters start peckish so that some hunt soon, grazers start fed
    e.brain.food = if baby { 7000 } else if k.cat == CAT_PREDATOR { rng.range(2200, 6500) as u16 } else { rng.range(4500, 9500) as u16 };
    e.hunger_pct = (e.brain.food / 100) as u8;
    e.yaw = rng.frange(-3.1, 3.1);
    // wild animals are met at every age
    let life = if e.props.has(Prop::Aging) { (101 - e.props.get(Prop::Aging).min(100) as u64) * 2400 } else { 0 };
    e.born = if bred || baby || life == 0 { w.tick } else { w.tick.saturating_sub(rng.below((life / 2) as u32) as u64) };
    if !bred && !baby { e.brain.breed_at = w.tick + rng.below((w.settings.ticks_per_day() / 2) as u32) as u64; }
    let id = w.ents.spawn(e)?;
    w.creatures.spawned += 1;
    fire(w, &Trigger::Born, id, BlockPos::from_vec(at), EntityId::NONE);
    Some(id)
}

/// Called by the lead (Op::Spawn, Effect::Spawn, creative): make one creature. None at a cap or unknown species.
pub fn spawn_creature(w: &mut World, species: Sym, at: Vec3) -> Option<EntityId> {
    if !w.creatures.ready { crate::creatures::rebuild(w); }
    let def = *w.reg.species_ix.get(&species)?;
    let id = make(w, def, at, false, false);
    flush_fires(w);
    id
}

/// Called by the lead: a column became active (`loaded`) or is about to be dropped (fold its entities away).
pub fn on_column(w: &mut World, c: ColumnPos, loaded: bool) {
    if loaded { return; }
    for i in 0..w.ents.list.len() {
        let e = &w.ents.list[i];
        if e.alive && e.kind == EntKind::Creature && !e.persist && e.owner.is_none() && e.block_pos().column() == c { fold(w, i); }
        else if e.alive && e.kind == EntKind::Projectile && e.block_pos().column() == c { w.ents.list[i].alive = false; }
    }
}

/// Put a loaded animal back into its cell's table and remove it without a trace.
fn fold(w: &mut World, i: usize) {
    let (species, cell, dead) = { let e = &w.ents.list[i]; (e.species, cell_of_pos(e.pos), e.brain.state == State::Dead) };
    let pk = w.ents.list[i].brain.pack as usize;
    if !dead && pk != 0 && let Some(p) = w.creatures.packs.get_mut(pk - 1) { p.virt = p.virt.saturating_add(1); }
    else if !dead && let Some(p) = w.creatures.pops.get_mut(&cell) && let Some(r) = p.rows.iter_mut().find(|r| r.species == species) && r.n < r.cap.max(1) { r.n += 1; }
    w.ents.list[i].alive = false; w.creatures.folded += 1;
    if w.player.mounted == w.ents.list[i].id { w.player.mounted = EntityId::NONE; }
}

fn habitat_fits(h: &Habitat, biome: Sym) -> bool { h.weight > 0 && (h.biomes.is_empty() || h.biomes.contains(&biome)) }

/// Fill (or top up for species invented since) the table of a cell from the habitats that fit `biome`.
fn ensure_pop(w: &mut World, cell: (i32, i32), biome: Sym) {
    let seen = w.creatures.pops.get(&cell).map(|p| p.species_seen);
    if seen == Some(w.reg.species.len() as u16) || (seen.is_none() && w.creatures.pops.len() >= 4096) { return; }
    let old = w.creatures.pops.remove(&cell);
    let pop = table(w, cell, biome, old);
    w.creatures.pops.insert(cell, pop);
}
/// Gentle giants (no fight belongs to them) each have one home cell in every square of `HAUNT` x `HAUNT` cells, on ground that
/// suits them, so that somebody who crosses their country meets one instead of hearing about it.
const HAUNT: i32 = 8;
fn gentle_giant(d: &SpeciesDef, k: &crate::entity::Kind) -> bool { k.bits & crate::entity::K_GIANT != 0 && d.props.get(Prop::Aggressive) < 40 && d.habitat.weight > 0 && !d.habitat.in_caves && crate::moves::lib().boss_of(d.key).is_none() }
fn haunts(w: &World, i: usize, d: &SpeciesDef, cell: (i32, i32)) -> bool {
    let sq = (cell.0.div_euclid(HAUNT), cell.1.div_euclid(HAUNT));
    for t in 0..16 {
        let h = rng::hash_pos(w.seed ^ 0x6861_756e, sq.0, i as i32 * 32 + t, sq.1);
        let c = (sq.0 * HAUNT + (h % HAUNT as u64) as i32, sq.1 * HAUNT + ((h >> 16) % HAUNT as u64) as i32); let (x, z) = (c.0 * 64 + 32, c.1 * 64 + 32);
        let suits = |x: i32, z: i32| { let s = w.generator.surface(x, z); s.water == d.habitat.in_water && w.reg.biomes.get(s.biome as usize).is_some_and(|b| habitat_fits(&d.habitat, b.key)) };
        // room for something that size: the middle and most of what is round it
        if suits(x, z) && [(20, 0), (-20, 0), (0, 20), (0, -20)].iter().filter(|(dx, dz)| suits(x + dx, z + dz)).count() >= if d.habitat.in_water { 1 } else { 3 } { return c == cell; }
    }
    false
}
/// Who lives in a cell, from the seed, its biome and the species known. `old` = what it held when fewer species were known.
fn table(w: &World, cell: (i32, i32), biome: Sym, old: Option<CellPop>) -> CellPop {
    let n_species = w.reg.species.len() as u16; let seen = old.as_ref().map(|p| p.species_seen);
    let reg = w.reg.clone(); let first = seen.unwrap_or(0) as usize;
    let mut rng = Rng::new(w.seed, first as u64, rng::hash_pos(0x706f, cell.0, first as i32, cell.1), 0x706f70);
    let mut pop = old.unwrap_or_default();
    // the gentle giant of this square comes first, beside the usual neighbours
    if w.settings.creature_pct > 0 { for (i, d) in reg.species.iter().enumerate().skip(first) { if w.creatures.kinds.get(i).is_some_and(|k| gentle_giant(d, k)) && habitat_fits(&d.habitat, biome) && haunts(w, i, d, cell) { pop.rows.push(PopRow { species: d.key, n: 1, cap: 1, empty_since: 0 }); } } }
    for cat in [CAT_GRAZER, CAT_PREDATOR, CAT_DARK] {
        // hunters hold territories: at 100 % density two cells in three have none
        if cat == CAT_PREDATOR && rng::hash_pos(w.seed ^ 0x7072, cell.0, 0, cell.1) % 300 >= w.settings.creature_pct as u64 { continue; }
        let cap = cat_cap(w, cat);
        let mut total: u32 = pop.rows.iter().filter(|r| reg.species_ix.get(&r.species).and_then(|d| w.creatures.kinds.get(*d as usize)).is_some_and(|k| k.cat == cat)).map(|r| r.cap as u32).sum();
        let mut weights: arrayvec::ArrayVec<(u16, u32), 64> = arrayvec::ArrayVec::new();
        for (i, d) in reg.species.iter().enumerate().skip(first) {
            let Some(k) = w.creatures.kinds.get(i) else { continue };
            if k.cat != cat || !habitat_fits(&d.habitat, biome) || weights.is_full() { continue; }
            // every kind has its own ranges: half the cells that would suit it are somebody else's
            // (big herds need more room: the larger the group a kind keeps, the fewer cells it holds)
            if cat != CAT_PREDATOR && rng::hash_pos(w.seed ^ 0x7465, cell.0, i as i32, cell.1) % (4 + d.habitat.group_max.max(1) as u64) * 100 >= 4 * w.settings.creature_pct.max(25) as u64 { continue; }
            // a den's own pack is the only one of its kind around it
            if w.creatures.packs.iter().any(|p| p.species == d.key && (p.center.x - (cell.0 * 64 + 32)).abs().max((p.center.z - (cell.1 * 64 + 32)).abs()) < p.r as i32 + 128) { continue; }
            if gentle_giant(d, k) { continue; }
            // giants and bosses are events: one cell in 48 can hold a given one, and only one of it
            if k.bits & crate::entity::K_GIANT != 0 && !rng::hash_pos(w.seed ^ 0x6769, cell.0, i as i32, cell.1).is_multiple_of(48) { continue; }
            weights.push((i as u16, d.habitat.weight as u32));
        }
        let sum: u32 = weights.iter().map(|x| x.1).sum();
        if sum == 0 { continue; }
        // a species invented later only sometimes settles in a cell that is already full of others
        let picks = if seen.is_some() { 1 } else { 6 };
        for _ in 0..picks {
            if total >= cap { break; }
            if seen.is_some() && rng.below(60) >= sum { break; }
            let mut r = rng.below(sum); let mut def = weights[0].0;
            for &(i, wt) in &weights { if r < wt { def = i; break; } r -= wt; }
            let d = &reg.species[def as usize];
            let giant = w.creatures.kinds.get(def as usize).is_some_and(|k| k.bits & crate::entity::K_GIANT != 0);
            // one group of a kind per cell keeps the land mixed
            if pop.rows.iter().any(|r| r.species == d.key) { continue; }
            let lo = d.habitat.group_min.max(1) as i32; let n = if giant { 1 } else { (rng.range(lo, (d.habitat.group_max as i32).max(lo)) as u32).min(cap - total).min(PER_SECTION) as u8 };
            match pop.rows.iter_mut().find(|r| r.species == d.key) { Some(r) => { r.n = r.n.saturating_add(n); r.cap = r.cap.saturating_add(n); } None => if pop.rows.len() < 12 { pop.rows.push(PopRow { species: d.key, n, cap: n, empty_since: 0 }); } else { break; } }
            total += n as u32;
        }
    }
    pop.species_seen = n_species;
    pop
}
/// How far the nearest cell is that holds each species, in metres from (x, z), looking `r` cells far. Read from the seed alone,
/// nothing is loaded: for tests, tools and anybody who wants to say "I heard there is one to the north".
pub fn nearest_homes(w: &World, x: i32, z: i32, r: i32) -> std::collections::BTreeMap<Sym, (u32, BlockPos)> {
    let mut m: std::collections::BTreeMap<Sym, (u32, BlockPos)> = Default::default(); let o = cell_of(x, z);
    for cz in o.1 - r..=o.1 + r { for cx in o.0 - r..=o.0 + r {
        let (mx, mz) = (cx * 64 + 32, cz * 64 + 32); let s = w.generator.surface(mx, mz); let Some(b) = w.reg.biomes.get(s.biome as usize) else { continue };
        let d = (((mx - x) as f32).powi(2) + ((mz - z) as f32).powi(2)).sqrt() as u32;
        for row in table(w, (cx, cz), b.key, None).rows { let at = BlockPos::new(mx, s.y, mz); m.entry(row.species).and_modify(|e| if d < e.0 { *e = (d, at) }).or_insert((d, at)); }
    } }
    m
}

/// Where a species with this habitat can stand in the column of cells at (x, z).
fn place(w: &World, d: &SpeciesDef, props: &Props, x: i32, z: i32, rng: &mut Rng) -> Option<Vec3> {
    let h = &d.habitat;
    if !habitat_fits(h, w.biome_at(x, z)) { return None; }
    let top = w.stand_y(x, z)?;
    let (y_min, y_max) = (h.y_min as i32, if h.y_max == 0 { WORLD_HEIGHT - 1 } else { h.y_max as i32 });
    let free = |p: BlockPos| w.flags(p) & (P_SOLID | P_FLUID | P_HARM) == 0;
    let y = if h.in_caves {
        let hi = (top - 6).min(y_max); let lo = y_min.max(2); if hi <= lo { return None; }
        let start = rng.range(lo, hi); let mut found = None;
        for dy in 0..24 { let q = BlockPos::new(x, start - dy, z); if q.y < lo { break; }
            if free(q) && free(q.up()) && w.flags(q.down()) & P_SOLID != 0 && !w.sees_sky(q) { found = Some(q.y); break; } }
        found?
    } else if h.in_water {
        if w.flags(BlockPos::new(x, top, z)) & P_FLUID == 0 { return None; }
        let mut depth = 1; while depth < 24 && w.flags(BlockPos::new(x, top + depth, z)) & P_FLUID != 0 { depth += 1; }
        top + rng.range(0, (depth - 2).max(0))
    } else {
        if !free(BlockPos::new(x, top, z)) || w.flags(BlockPos::new(x, top - 1, z)) & P_HARM != 0 { return None; }
        let fly = props.get(Prop::Flying) as i32;
        if fly >= 15 { (top + 1 + fly / 5).max(y_min) } else { top }
    };
    if y < y_min || y > y_max { return None; }
    let p = BlockPos::new(x, y, z);
    if !h.in_water && !free(p.up()) && props.get(Prop::Size) >= 20 { return None; }
    let l = w.light_at(p); let l_max = if h.light_max == 0 { 15 } else { h.light_max };
    if l < h.light_min || l > l_max { return None; }
    Some(Vec3::new(x as f32 + 0.5, y as f32 + if h.in_water { 0.2 } else { 0.0 }, z as f32 + 0.5))
}

/// Before the first dusk nothing that means harm moves in within 260 m of where the player woke.
pub(crate) fn first_day(w: &World, at: Vec3) -> bool { w.time.day == 0 && w.time.permille() < 500 && crate::entity::hdist(at, w.player.spawn) < 260.0 && w.settings.mode == GameMode::Survival }
/// Called by the lead: tick phase "spawn/despawn" (after ops were applied, before dead entities are swept).
pub fn step(w: &mut World) {
    if !w.creatures.ready || !w.tick.is_multiple_of(10) { return; }
    let pp = w.player.pos; let round = w.tick / 10;
    // leave behind what is far away
    let phase = (round % 8) as usize;
    for i in (phase..w.ents.list.len()).step_by(8) {
        let e = &w.ents.list[i];
        if !e.alive || e.kind != EntKind::Creature || e.persist || e.owner.0 != 0 || e.brain.state == State::Dead || e.brain.has(bit::FORCED) { continue; }
        // a pack stays in its territory as long as the land is loaded
        if e.brain.pack != 0 { continue; }
        if (e.pos.x - pp.x).abs().max((e.pos.z - pp.z).abs()) > DESPAWN { fold(w, i); }
    }
    if round.is_multiple_of(60) { regrow(w); }
    if !w.creatures.seeded && w.is_loaded(BlockPos::from_vec(pp)) { w.creatures.seeded = true; seed(w); }
    if round.is_multiple_of(20) { find_village(w); }
    packs_step(w, round);
    if w.settings.creature_pct == 0 { return; }
    for a in 0..2u64 {
        let mut rng = w.rng(0x7370, a);
        let ang = rng.f32() * std::f32::consts::TAU; let dist = rng.frange(SPAWN_MIN, SPAWN_MAX);
        let (x, z) = ((pp.x + ang.cos() * dist).floor() as i32, (pp.z + ang.sin() * dist).floor() as i32);
        if !w.is_loaded(BlockPos::new(x, 0, z)) { continue; }
        let cell = cell_of(x, z);
        ensure_pop(w, cell, w.biome_at(x, z));
        let Some(pop) = w.creatures.pops.get(&cell) else { continue };
        let sum: u32 = pop.rows.iter().map(|r| r.n as u32).sum(); if sum == 0 { continue; }
        let mut r = rng.below(sum); let mut row = 0;
        for (i, x) in pop.rows.iter().enumerate() { if r < x.n as u32 { row = i; break; } r -= x.n as u32; }
        let (species, avail) = (pop.rows[row].species, pop.rows[row].n as u32);
        let Some(&def) = w.reg.species_ix.get(&species) else { continue };
        let reg = w.reg.clone(); let d = &reg.species[def as usize]; let props = reg.eff_species.get(def as usize).copied().unwrap_or(d.props);
        let Some(k) = w.creatures.kinds.get(def as usize).copied() else { continue };
        if k.cat == CAT_DARK && !w.time.is_night() && !d.habitat.in_caves { continue; }
        let Some(at) = place(w, d, &props, x, z, &mut rng) else { continue };
        // fair play: nothing dangerous appears close by or where the player is looking
        let hostile = k.cat != CAT_GRAZER || k.bits & crate::entity::K_GIANT != 0 || props.get(Prop::Aggressive) >= 50;
        if hostile {
            // until the first dusk the country round where you woke is only a country; who goes down a hole has been told by the dark
            if !d.habitat.in_caves && first_day(w, at) { continue; }
            // the first two days belong to the player; and nothing dangerous materialises among the houses
            if k.bits & crate::entity::K_GIANT != 0 && w.time.day < 2 && !gentle_giant(d, &k) { continue; }
            let mut folk = false; w.ents.for_near(at, 40.0, |_, o| { if o.kind == EntKind::Villager { folk = true; } });
            if folk { continue; }
            let eye = w.player.eye_pos(); let to = at + Vec3::Y - eye; let dist = to.length();
            if dist < 32.0 || (dist < 80.0 && w.player.look().dot(to / dist.max(0.01)) > 0.4 && crate::physics::raycast(w, eye, to, dist - 1.0, false).is_none()) { continue; }
        }
        // territory: a herd or pack does not settle on top of another of its kind
        let mut crowded = false; w.ents.for_near(at, spacing(w, if k.cat == CAT_PREDATOR { 96.0 } else { 56.0 }), |_, o| { if o.kind == EntKind::Creature && o.def == def && o.brain.state != State::Dead { crowded = true; } });
        if crowded { continue; }
        // room left in this cell for its category
        let mut loaded = 0;
        { let kinds = &w.creatures.kinds; w.ents.for_near(Vec3::new((cell.0 * 64 + 32) as f32, at.y, (cell.1 * 64 + 32) as f32), 96.0, |_, o| { if o.kind == EntKind::Creature && o.brain.state != State::Dead && cell_of_pos(o.pos) == cell && kinds.get(o.def as usize).is_some_and(|x| x.cat == k.cat) { loaded += 1; } }); }
        let room = cat_cap(w, k.cat).saturating_sub(loaded); if room == 0 { continue; }
        let lo = d.habitat.group_min.max(1) as i32;
        let group = (rng.range(lo, (d.habitat.group_max as i32).max(lo)) as u32).min(avail).min(room).min(PER_SECTION);
        let mut made = 0;
        for g in 0..group {
            let pos = if g == 0 { Some(at) } else { place(w, d, &props, x + rng.range(-4, 4), z + rng.range(-4, 4), &mut rng) };
            if let Some(p) = pos && cell_of_pos(p) == cell && crate::entity::hdist(p, pp) >= SPAWN_MIN && make(w, def, p, false, false).is_some() { made += 1; }
        }
        if made > 0 && let Some(p) = w.creatures.pops.get_mut(&cell) && let Some(r) = p.rows.get_mut(row) { r.n = r.n.saturating_sub(made); }
    }
    flush_fires(w);
}

/// Every 600 ticks: unloaded populations breed back toward what their cell carries, the dark returns at
/// night, and cells far from the player are forgotten (they refill from the seed when visited again).
fn regrow(w: &mut World) {
    let pc = cell_of_pos(w.player.pos); let night = w.time.is_night(); let reg = w.reg.clone();
    let mut pops = std::mem::take(&mut w.creatures.pops);
    pops.retain(|c, _| (c.0 - pc.0).abs() <= 24 && (c.1 - pc.1).abs() <= 24);
    for (cell, pop) in pops.iter_mut() {
        let near = (cell.0 - pc.0).abs() <= 4 && (cell.1 - pc.1).abs() <= 4;
        for (ri, r) in pop.rows.iter_mut().enumerate() {
            let Some(&def) = reg.species_ix.get(&r.species) else { r.n = 0; r.cap = 0; continue };
            let mut loaded = 0u32;
            if near { for e in &w.ents.list { if e.alive && e.kind == EntKind::Creature && e.def == def && cell_of_pos(e.pos) == *cell { loaded += 1; } } }
            let total = r.n as u32 + loaded;
            if total > 0 || r.cap == 0 { r.empty_since = 0; } else if r.empty_since == 0 { r.empty_since = w.tick; }
            // wiped out here for two days: the room does not stay empty. Something else of the same sort moves
            // in, and of hunters it is the fiercer neighbour that comes.
            if total == 0 && r.cap > 0 && r.empty_since != 0 && w.tick > r.empty_since + 2 * w.settings.ticks_per_day() && near {
                let cat = w.creatures.kinds.get(def as usize).map(|k| k.cat).unwrap_or(CAT_GRAZER);
                let biome = w.biome_at(cell.0 * 64 + 32, cell.1 * 64 + 32);
                let mut best: Option<(u32, usize)> = None;
                for (i, d) in reg.species.iter().enumerate() {
                    let Some(k) = w.creatures.kinds.get(i) else { continue };
                    if i == def as usize || k.cat != cat || k.bits & crate::entity::K_GIANT != 0 || !habitat_fits(&d.habitat, biome) || d.habitat.in_water != reg.species[def as usize].habitat.in_water { continue; }
                    let score = if cat == CAT_GRAZER { d.habitat.weight as u32 * 4 + (rng::hash_pos(w.seed, cell.0, i as i32, cell.1) % 16) as u32 } else { d.props.get(Prop::Aggressive) as u32 + d.props.get(Prop::Dread) as u32 + d.damage as u32 };
                    if best.is_none_or(|b| score > b.0) { best = Some((score, i)); }
                }
                if let Some((_, i)) = best {
                    let lost = r.species; r.species = reg.species[i].key; r.n = r.cap.clamp(2, 4); r.cap = r.cap.max(2); r.empty_since = 0;
                    w.creatures.niches.push(Niche { cell: *cell, lost, filled: r.species, tick: w.tick }); if w.creatures.niches.len() > 64 { w.creatures.niches.remove(0); }
                    w.events.push(Event { tick: w.tick, pos: BlockPos::new(cell.0 * 64 + 32, 0, cell.1 * 64 + 32), actor: EntityId::NONE, kind: EventKind::Recorded { kind: sym!("niche_filled") } });
                    continue;
                }
            }
            if total >= r.cap as u32 { continue; }
            if w.creatures.kinds.get(def as usize).is_some_and(|k| k.cat == CAT_DARK) { if night { r.n = (r.cap as u32 - loaded) as u8; } continue; }
            let breeds = reg.eff_species.get(def as usize).map(|p| p.get(Prop::Breeds)).unwrap_or(0) as u32;
            let pct = if total >= 2 { 10 + breeds / 2 } else if total == 1 { 6 } else { 1 };
            let mut rng = Rng::new(w.seed, w.tick, rng::hash_pos(0x7267, cell.0, ri as i32, cell.1), 0x726567);
            if rng.below(100) < pct { r.n += 1; }
        }
    }
    w.creatures.pops = pops;
}

fn find_village(w: &mut World) {
    let (mut sum, mut n) = (Vec3::ZERO, 0u32);
    // one place at a time: the homes round the one nearest to the player, not the middle of two towns
    let p = w.player.pos; let mut near: Option<(f32, Vec3)> = None;
    for e in &w.ents.list { if e.alive && e.kind == EntKind::Villager { let h = e.brain.home.center(); let d = crate::entity::hdist(h, p); if near.is_none_or(|x| d < x.0) { near = Some((d, h)); } } }
    let mid = near.map(|x| x.1).unwrap_or_default(); let here = |e: &crate::world::Entity| e.alive && e.kind == EntKind::Villager && crate::entity::hdist(e.brain.home.center(), mid) < 96.0;
    for e in &w.ents.list { if here(e) { sum += e.brain.home.center(); n += 1; } }
    if n < 3 { w.creatures.village_r = 0.0; return; }
    let c = sum / n as f32; let mut r = 0.0f32;
    for e in &w.ents.list { if here(e) { r = r.max(crate::entity::hdist(e.brain.home.center(), c)); } }
    w.creatures.village = c.into(); w.creatures.village_r = r.clamp(12.0, 60.0);
}

fn ground_at(w: &World, x: i32, z: i32) -> Option<Vec3> {
    let y = w.stand_y(x, z)?; let p = BlockPos::new(x, y, z);
    (w.flags(p) & (P_SOLID | P_FLUID | P_HARM) == 0 && w.flags(p.down()) & P_HARM == 0).then(|| Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5))
}
/// Grass to stand on near height `y0` (under roofs and leaves too, never on top of them).
fn grass_at(w: &World, x: i32, z: i32, y0: i32) -> Option<Vec3> {
    (y0 - 10..=y0 + 8).map(|y| BlockPos::new(x, y, z)).find(|p| w.flags(p.down()) & crate::path::P_FOOD != 0 && w.flags(p.down()) & P_SOLID != 0 && w.flags(*p) & (P_SOLID | P_FLUID | P_HARM) == 0 && w.flags(p.up()) & P_SOLID == 0).map(|p| Vec3::new(x as f32 + 0.5, p.y as f32, z as f32 + 0.5))
}

/// Once, when the world starts: dens become packs, and there is life in view of where the player stands.
fn seed(w: &mut World) {
    if w.settings.creature_pct == 0 { return; }
    let pp = w.player.pos; let (px, pz) = (pp.x.floor() as i32, pp.z.floor() as i32);
    let marks = w.generator.landmarks(px, pz, 600);
    // `<species>_den` is a den of that species; `<species>_wood` (if there is one) is its territory
    for m in &marks {
        let Some(name) = m.key.as_str().strip_suffix("_den") else { continue };
        let species = Sym::new(name); let Some(d) = w.reg.species(species) else { continue };
        let wood = marks.iter().find(|x| x.key.as_str().strip_suffix("_wood") == Some(name));
        let (center, r) = wood.map(|x| (x.at, x.r.clamp(24, 96))).unwrap_or((m.at, 48));
        let want = (d.habitat.group_max.max(d.habitat.group_min) as u32 + 1).clamp(4, 7) as u8;
        if w.creatures.packs.len() < 16 && !w.creatures.packs.iter().any(|p| p.den == m.at) { w.creatures.packs.push(Pack { species, den: m.at, center, r, want, virt: want, losses: 0, next_birth: 0 }); }
    }
    // tables near a den must not hold more of its kind
    let packs = w.creatures.packs.clone();
    for p in &packs { for (c, pop) in w.creatures.pops.iter_mut() { if (p.center.x - (c.0 * 64 + 32)).abs().max((p.center.z - (c.1 * 64 + 32)).abs()) < p.r as i32 + 128 { pop.rows.retain(|r| r.species != p.species); } } }
    // life in view at the first moment: a herd grazing close by, hens at the water, a deer at the trees.
    // Each is skipped where the world has no such animal or no such place.
    let f = crate::entity::dir_of(w.player.yaw); let mut rng = Rng::new(w.seed, 0, 0x73656564, 1); let y0 = pp.y.floor() as i32;
    if let Some(&def) = w.reg.species_ix.get(&sym!("woolback")) {
        'herd: for dist in [17.0f32, 23.0, 29.0, 36.0] { for a in [0.0f32, 0.45, -0.45, 0.9, -0.9, 1.5, -1.5, 2.3, -2.3, 3.1] { let c = pp + crate::entity::rot(f, a) * dist; let mut n = 0;
            for _ in 0..14 { if let Some(p) = grass_at(w, c.x as i32 + rng.range(-5, 5), c.z as i32 + rng.range(-5, 5), y0) && w.sees_sky(BlockPos::from_vec(p)) && make(w, def, p, false, false).is_some() { n += 1; if n >= 5 { break 'herd; } } }
            if n >= 2 { break 'herd; } } }
    }
    if let Some(&def) = w.reg.species_ix.get(&sym!("fenhen")) {
        'water: for ring in [10, 16, 22, 30, 40, 52, 64] { for i in 0..16 { let a = (i as f32 * 2.4 + ring as f32) * 0.39; let (x, z) = (px + (a.cos() * ring as f32) as i32, pz + (a.sin() * ring as f32) as i32);
            let Some(p) = ground_at(w, x, z) else { continue };
            let wet = [(2, 0), (-2, 0), (0, 2), (0, -2)].iter().any(|(dx, dz)| w.stand_y(x + dx, z + dz).is_some_and(|y| w.flags(BlockPos::new(x + dx, y, z + dz)) & P_FLUID != 0));
            if !wet { continue; }
            let mut n = 0; for _ in 0..10 { if let Some(q) = ground_at(w, x + rng.range(-3, 3), z + rng.range(-3, 3)) && (q.y - p.y).abs() < 3.0 && make(w, def, q, false, false).is_some() { n += 1; if n >= 3 { break; } } }
            if n > 0 { break 'water; } } }
    }
    if let Some(&def) = w.reg.species_ix.get(&sym!("branchdeer")) {
        'trees: for ring in [22, 28, 34, 42, 52, 64, 78, 90] { for i in 0..24 { let a = (i as f32 + ring as f32 * 0.37) * 0.262; let (x, z) = (px + (a.cos() * ring as f32) as i32, pz + (a.sin() * ring as f32) as i32);
            let Some(p) = grass_at(w, x, z, y0) else { continue }; let b = BlockPos::from_vec(p);
            // under leaves, with open sky a few steps toward the player: the treeline
            let o = p + (pp - p).normalize_or_zero() * 5.0;
            if w.sees_sky(b) || !grass_at(w, o.x.floor() as i32, o.z.floor() as i32, b.y).is_some_and(|q| w.sees_sky(BlockPos::from_vec(q))) { continue; }
            if make(w, def, p, false, false).is_some() { if let Some(q) = grass_at(w, x + 2, z + 1, b.y) { make(w, def, q, false, false); } break 'trees; } } }
    }
}

/// Dens put their members into the world when their land is loaded, keep prey in the territory, and breed
/// back one at a time.
fn packs_step(w: &mut World, round: u64) {
    if w.creatures.packs.is_empty() { return; }
    let pp = w.player.pos; let day = w.settings.ticks_per_day();
    for i in 0..w.creatures.packs.len() {
        let pk = w.creatures.packs[i].clone();
        let Some(&def) = w.reg.species_ix.get(&pk.species) else { continue };
        let den = pk.den.center();
        if !w.is_loaded(pk.den) || !w.is_loaded(pk.center) { continue; }
        if pk.virt > 0 && (w.tick < 40 || crate::entity::hdist(den, pp) > 40.0) {
            let mut rng = w.rng(0x7061 + i as u64, pk.virt as u64);
            for _ in 0..if w.tick < 40 { 12 } else { 1 } {
                if w.creatures.packs[i].virt == 0 { break; }
                let (x, z) = (pk.den.x + rng.range(-7, 7), pk.den.z + rng.range(-7, 7));
                let at = crate::path::settle(w, BlockPos::new(x, pk.den.y + 1, z), &crate::path::Caps::BEAST).map(|q| Vec3::new(q.x as f32 + 0.5, q.y as f32, q.z as f32 + 0.5)).or_else(|| ground_at(w, x, z));
                if let Some(at) = at && let Some(id) = make(w, def, at, false, false) {
                    w.creatures.packs[i].virt -= 1;
                    if let Some(e) = w.ents.get_mut(id) { e.brain.pack = i as u8 + 1; e.brain.home = pk.center; e.brain.food = e.brain.food.max(3500); }
                }
            }
        }
        if round.is_multiple_of(20) {
            // prey in the territory: drawn from the tables of its cells, never near the player
            let c = pk.center.center(); let (mut prey, mut members) = (0, 0);
            w.ents.for_near(c, pk.r as f32, |_, o| { if o.kind == EntKind::Creature && o.brain.state != State::Dead { if o.brain.pack as usize == i + 1 { members += 1; } else if o.props.get(Prop::Edible) >= 30 { prey += 1; } } });
            if prey < 8 {
                let mut rng = w.rng(0x7072 + i as u64, round);
                let a = rng.f32() * std::f32::consts::TAU; let d = rng.frange(8.0, pk.r as f32 * 0.9);
                let (x, z) = ((c.x + a.cos() * d).floor() as i32, (c.z + a.sin() * d).floor() as i32);
                if w.is_loaded(BlockPos::new(x, 0, z)) && crate::entity::hdist(Vec3::new(x as f32, 0.0, z as f32), pp) > SPAWN_MIN {
                    let cell = cell_of(x, z); ensure_pop(w, cell, w.biome_at(x, z));
                    let reg = w.reg.clone();
                    let pick = w.creatures.pops.get(&cell).and_then(|p| p.rows.iter().position(|r| r.n > 0 && reg.species(r.species).is_some_and(|d| d.props.get(Prop::Edible) >= 30 && !d.habitat.in_water)));
                    if let Some(row) = pick {
                        let sp = w.creatures.pops[&cell].rows[row].species; let sdef = reg.species_ix[&sp]; let d = &reg.species[sdef as usize];
                        let props = reg.eff_species.get(sdef as usize).copied().unwrap_or(d.props); let mut made = 0;
                        for _ in 0..(w.creatures.pops[&cell].rows[row].n.min(4)) { if let Some(p) = place(w, d, &props, x + rng.range(-3, 3), z + rng.range(-3, 3), &mut rng) && make(w, sdef, p, false, false).is_some() { made += 1; } }
                        if let Some(p) = w.creatures.pops.get_mut(&cell) && let Some(r) = p.rows.get_mut(row) { r.n = r.n.saturating_sub(made); }
                    }
                }
            }
            let p = &mut w.creatures.packs[i];
            if round.is_multiple_of(60) && (members as u32 + p.virt as u32) < p.want as u32 && w.tick >= p.next_birth { p.virt += 1; p.next_birth = w.tick + day * (1 + p.losses.min(6) as u64); }
        }
    }
    flush_fires(w);
}

/// Group spawn for tests, the bench and creative tools: up to `count` of a species around `at`.
pub fn spawn_group(w: &mut World, species: Sym, at: Vec3, count: u32, r: i32) -> u32 {
    if !w.creatures.ready { crate::creatures::rebuild(w); }
    let Some(&def) = w.reg.species_ix.get(&species) else { return 0 };
    let mut rng = w.rng(w.ents.next_id as u64, 0x6772); let mut n = 0;
    for _ in 0..count {
        let (x, z) = ((at.x.floor() as i32) + rng.range(-r, r), (at.z.floor() as i32) + rng.range(-r, r));
        let y = entity_stand(w, x, at.y.floor() as i32, z);
        if make(w, def, Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5), false, false).is_some() { n += 1; }
    }
    flush_fires(w);
    n
}
fn entity_stand(w: &World, x: i32, y: i32, z: i32) -> i32 { crate::path::settle(w, BlockPos::new(x, y, z), &crate::path::Caps::BEAST).map(|p| p.y).unwrap_or(y) }
