//! OWNER: creatures agent. Read-only questions about what animals remember, carry and have become, for the
//! echo engine (ws-law/src/echo*.rs) and anyone else. ws-law cannot call ws-sim, so the lead passes these
//! through; the moments themselves also arrive as `EventKind::Recorded` (see docs/build/creatures.md).
use crate::{entity::{bit, State, M_FED, M_HURT, M_KIN, M_SPARED, PET_WITH}, spawn::Niche, world::World};
use glam::Vec3;
use ws_types::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Remembering { pub who: EntityId, pub species: Sym, pub pos: Vec3, /** `entity::M_*` */ pub what: u8, pub since: u64, pub trusts: bool, pub resents: bool }
/// Every living creature that remembers `about` (hurt it, fed it, spared it, killed its kin).
pub fn remembering(w: &World, about: EntityId, out: &mut Vec<Remembering>) {
    out.clear();
    for e in &w.ents.list { if !e.alive || e.kind != EntKind::Creature || e.brain.state == State::Dead { continue; }
        for m in &e.brain.memo { if m.who == about { out.push(Remembering { who: e.id, species: e.species, pos: e.pos, what: m.what, since: m.at, trusts: e.brain.trusts(about), resents: e.brain.resents(about) }); } } }
}
/// Creatures `about` spared that are still alive (they may shield `about` from their own kind).
pub fn spared_by(w: &World, about: EntityId) -> impl Iterator<Item = EntityId> + '_ { w.ents.list.iter().filter(move |e| e.alive && e.kind == EntKind::Creature && e.brain.recalls(about, M_SPARED).is_some() && e.brain.trusts(about)).map(|e| e.id) }
/// Orphans made by `about`: (id, species, where it happened, still young).
pub fn orphans_of(w: &World, about: EntityId) -> impl Iterator<Item = (EntityId, Sym, BlockPos, bool)> + '_ { w.ents.list.iter().filter(move |e| e.alive && e.kind == EntKind::Creature && e.brain.has(bit::ORPHAN) && e.brain.recalls(about, M_KIN).is_some()).map(|e| (e.id, e.species, e.brain.home, e.brain.has(bit::BABY))) }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pet { pub id: EntityId, pub species: Sym, pub owner: EntityId, pub pos: Vec3, /** `entity::PET_*` */ pub phase: u8, /** where it waits or mourns */ pub place: BlockPos, pub owner_seen: u64 }
/// Tame animals; `away_only` = just the ones waiting, searching or mourning.
pub fn pets(w: &World, away_only: bool, out: &mut Vec<Pet>) {
    out.clear();
    for e in &w.ents.list { if e.alive && e.kind == EntKind::Creature && e.owner.0 != 0 && e.brain.state != State::Dead && (!away_only || e.brain.pet != PET_WITH) { out.push(Pet { id: e.id, species: e.species, owner: e.owner, pos: e.pos, phase: e.brain.pet, place: e.brain.home, owner_seen: e.brain.owner_seen }); } }
}
/// Creatures carrying something they picked up: (id, species, what, where).
pub fn holders(w: &World) -> impl Iterator<Item = (EntityId, Sym, Thing, Vec3)> + '_ { w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Creature && !e.stack.is_empty()).map(|e| (e.id, e.species, e.stack.thing, e.pos)) }
/// Who carries this thing now, if a creature does.
pub fn holder_of(w: &World, thing: Thing) -> Option<EntityId> { holders(w).find(|h| h.2 == thing).map(|h| h.0) }

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Line { pub alive: u32, /** how many carry a resistance to each `DamageKind` (index = kind as usize) */ pub resistant: [u32; 10], pub fear_item: Sym, pub fearing: u32, pub generations: u8, /** mean drift of Fearful and Aggressive from the species, in points */ pub fear_drift: i32, pub aggr_drift: i32 }
/// What a species has become around here through what it lived through and inherited.
pub fn lineage(w: &World, species: Sym) -> Line {
    let mut l = Line::default(); let Some(&def) = w.reg.species_ix.get(&species) else { return l };
    let base = w.reg.eff_species.get(def as usize).copied().unwrap_or_default(); let mut items: Vec<(Sym, u32)> = Vec::new();
    for e in &w.ents.list { if !e.alive || e.kind != EntKind::Creature || e.def != def || e.brain.state == State::Dead { continue; }
        l.alive += 1; l.generations = l.generations.max(e.brain.generation);
        for k in 0..10 { if e.brain.resist & (1 << k) != 0 { l.resistant[k] += 1; } }
        if e.brain.fear_item.is_some() { l.fearing += 1; match items.iter_mut().find(|x| x.0 == e.brain.fear_item) { Some(x) => x.1 += 1, None => items.push((e.brain.fear_item, 1)) } }
        l.fear_drift += e.props.get(Prop::Fearful) as i32 - base.get(Prop::Fearful) as i32; l.aggr_drift += e.props.get(Prop::Aggressive) as i32 - base.get(Prop::Aggressive) as i32;
    }
    if l.alive > 0 { l.fear_drift /= l.alive as i32; l.aggr_drift /= l.alive as i32; }
    items.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0))); l.fear_item = items.first().map(|x| x.0).unwrap_or(Sym::NONE);
    l
}
/// Closure-shaped lookups, for a `MindView`-style struct in ws-law:
/// what `creature` remembers about `about` (0 = nothing, else the latest `entity::M_*`).
pub fn memory_of(w: &World, creature: EntityId, about: EntityId) -> u8 { w.ents.get(creature).and_then(|e| e.brain.memo.iter().filter(|m| m.who == about).max_by_key(|m| m.at).map(|m| m.what)).unwrap_or(0) }
/// `entity::PET_*` of a tame animal (0 = with its owner or not a pet).
pub fn pet_phase(w: &World, id: EntityId) -> u8 { w.ents.get(id).filter(|e| e.owner.0 != 0).map(|e| e.brain.pet).unwrap_or(0) }
/// One line about a kind: (alive, how many resent `about`, how many trust `about`, bits of resisted damage kinds, the item most feared, generations).
pub fn kind_state(w: &World, species: Sym, about: EntityId) -> (u32, u32, u32, u16, Sym, u8) {
    let l = lineage(w, species); let (mut bad, mut good, mut bits) = (0, 0, 0u16);
    for e in &w.ents.list { if e.alive && e.kind == EntKind::Creature && e.species == species && e.brain.state != State::Dead { if e.brain.resents(about) { bad += 1; } if e.brain.trusts(about) { good += 1; } bits |= e.brain.resist; } }
    (l.alive, bad, good, bits, l.fear_item, l.generations)
}
/// Kinds wiped out somewhere and what moved in, oldest first.
pub fn niches(w: &World) -> &[Niche] { &w.creatures.niches }
/// Packs: (species, den, members wanted, killed by the player so far).
pub fn packs(w: &World) -> impl Iterator<Item = (Sym, BlockPos, u8, u16)> + '_ { w.creatures.packs.iter().map(|p| (p.species, p.den, p.want, p.losses)) }
#[allow(unused_imports)] use {M_FED as _, M_HURT as _};
