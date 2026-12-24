//! OWNER: story agent. Where the mystery, the errands and the echoes (ws-law) meet the world: what they may ask, and what
//! happens to words no `Op` can carry. Notes: docs/build/story.md, docs/build/echoes.md.
use crate::{creature_echo, world::World};
use ws_law::echo::{Beast, Bond, Gone, MindView};
use ws_types::*;

/// Once per tick after the Director, with the ops the thinkers are collecting.
pub(crate) fn step(w: &mut World, ops: &mut Vec<Op>) {
    // a crate opened in a place with a name (the strongbox of a Leaf, the inn's ledger)
    if w.player.crate_open != w.story.last_crate {
        w.story.last_crate = w.player.crate_open;
        if let Some(at) = w.player.crate_open && let Some(k) = w.generator.structure_at(at) && let Some(kind) = Sym::try_new(&format!("opened.{k}")) { w.emit(at, EntityId::PLAYER, EventKind::Recorded { kind }); }
    }
    // creatures and people an echo has turned against you
    for i in 0..w.events.len() {
        match &w.events[i].kind {
            EventKind::SignalFired { signal } if *signal == sym!("echo_nemesis") => { let who = w.events[i].actor; if w.moves.nemesis.now.is_none() { crate::nemesis::crown(w, who, 2, true); } }
            EventKind::SignalFired { signal } if *signal == sym!("echo_grudge") => { w.mind.seed_belief("is_dangerous:you", 60, 2); }
            _ => {}
        }
    }
    if w.tick % 200 == 41 { let new: Vec<(Sym, String)> = w.villager_keys.iter().filter(|(_, k)| !w.story.knows_name(**k)).filter_map(|(id, k)| w.mind.name(EntityId(*id)).map(|n| (*k, n.to_string()))).collect(); for (k, n) in new { w.story.set_name(k, &n); } }
    if w.story.act >= 1 && !w.story.placed() { let p = w.generator.story_places(); w.story.set_places(p); }
    { let mut s = std::mem::take(&mut w.story); s.step(&*w, &w.law, &w.events, ops); w.story = s; }
    {
        let mut e = std::mem::take(&mut w.echo); if e.title != w.mind.epithet() { e.title = w.mind.epithet().to_string(); }
        let me = EntityId::PLAYER; let r = &*w; let held = r.inv.get(r.player.selected).map(|s| s.thing).unwrap_or(Thing::item(Sym::NONE));
        let graves = || { let roles = r.mind.roles(); r.mind.graves().iter().filter(|g| g.killed_by_player).map(|g| Gone { who: g.who, at: g.at, seen: g.seen, blamed: g.blamed.unwrap_or_default(), heir: g.heir.unwrap_or_default(), successor: roles.iter().find(|x| x.last == g.who).and_then(|x| x.filled_by).unwrap_or_default() }).collect::<Vec<_>>() };
        let beasts = || {
            let mut v: Vec<Beast> = creature_echo::spared_by(r, me).filter_map(|id| r.ents.get(id)).map(|e| Beast { id: e.id, species: e.species, at: e.block_pos(), bond: Bond::Spared }).collect();
            v.extend(creature_echo::orphans_of(r, me).filter_map(|(id, species, _, _)| r.ents.get(id).map(|e| Beast { id, species, at: e.block_pos(), bond: Bond::Orphan })));
            let mut p = Vec::new(); creature_echo::pets(r, true, &mut p); v.extend(p.iter().filter(|p| p.owner == me).map(|p| Beast { id: p.id, species: p.species, at: BlockPos::from_vec(p.pos), bond: Bond::Waits })); v
        };
        let view = MindView {
            affinity: &|id| r.mind.relationship(id), grudge: &|id| r.mind.grudge(id, me), name: &|id| r.mind.name(id).map(str::to_string), held,
            pack: &|t| r.inv.count(t).min(u16::MAX as u32) as u16, worth: &|t| ws_create::worth::of_thing(t, &r.reg).total, graves: &graves, beasts: &beasts,
        };
        e.step(r, &r.law, &view, &r.events, ops); w.echo = e;
    }
    let out = std::mem::take(&mut w.story.out);
    for (text, sub, style) in out.titles { w.render.push(RenderEvent::Title { text, sub, style }); }
    for (who, line) in out.talk { if who == w.player.talk { w.mind.enrich(who, &line); w.hud_dirty = true; } }
    for (topic, _) in out.claims { w.mind.seed_belief(topic.as_str(), 65, 3); }
}

/// Errands and the mystery's own thread, with whatever has come back to your door on top.
pub(crate) fn quests(w: &World) -> Vec<QuestView> { let mut v = w.story.quests(); if let Some(q) = w.echo.quest(w) { v.insert(0, q); } v }
