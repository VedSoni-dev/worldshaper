//! OWNER: story agent. Where the mystery, the errands and the echoes (ws-law) meet the world: what they may ask, and what
//! happens to words no `Op` can carry. Notes: docs/build/story.md, docs/build/echoes.md.
use crate::{creature_echo, world::World};
use ws_law::{echo::{Beast, Bond, Gone, MindView, Ref}, story::pages::{leaf_of, page_of, Where}};
use ws_types::*;

/// Once per tick after the Director, with the ops the thinkers are collecting.
pub(crate) fn step(w: &mut World, ops: &mut Vec<Op>) {
    // a crate opened in a place with a name (the strongbox of a Leaf, the inn's ledger)
    if w.player.crate_open != w.story.last_crate {
        w.story.last_crate = w.player.crate_open;
        if let Some(at) = w.player.crate_open && let Some(k) = w.generator.structure_at(at) && let Some(kind) = Sym::try_new(&format!("opened.{k}")) {
            // the torn page itself, once
            let t = Thing::item(page_of(k)); let tick = w.tick; if w.reg.exists(t) && w.story.issue(k, at, tick) && let Some(ch) = w.chests.get_mut(&at) { match ch.slots.iter_mut().find(|s| s.is_empty()) { Some(s) => *s = ItemStack::new(t, 1), None => ch.slots.push(ItemStack::new(t, 1)) } }
            w.emit(at, EntityId::PLAYER, EventKind::Recorded { kind }); }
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
    if w.tick % 20 == 9 && !w.story.pages.is_empty() { pages(w); }
    if w.tick % 200 == 91 { let at = BlockPos::from_vec(w.player.pos); let name = if w.settings.classic_valley && at.x.abs() < 400 && at.z.abs() < 400 { Some("Wrenfold".to_string()) } else { w.settled.values().filter(|s| s.center.dist2(at) < 200 * 200).min_by_key(|s| s.center.dist2(at)).map(|s| s.center).and_then(|c| w.generator.settlements_near(c.x, c.z, 64).iter().find(|s| s.center == c).map(|s| s.name.clone())) }; if let Some(n) = name && w.echo.village != n { w.echo.village = n; } }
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
            lying: &|t| r.ents.list.iter().find(|e| e.alive && e.kind == EntKind::Item && e.stack.thing == t).map(|e| e.block_pos()),
            affinity: &|id| r.mind.relationship(id), grudge: &|id| r.mind.grudge(id, me), about: &|id| r.mind.about(id).map(|a| ws_law::echo::About { name: a.name, job: a.job, age: a.age, secret: a.secret, ties: a.ties }), held,
            pack: &|t| r.inv.count(t).min(u16::MAX as u32) as u16, worth: &|t| ws_create::worth::of_thing(t, &r.reg).total, graves: &graves, beasts: &beasts,
        };
        for s in &r.village.news { if s.by == me { e.rescued(r, s.who, s.species); } }
        tell(r, &mut e);
        e.step(r, &r.law, &view, &r.events, ops); w.echo = e; w.village.news.clear(); w.story.heard = w.story.errands.closed.len() as u32;
    }
    // owning up to a death, to anybody: the one the village blamed goes free
    for i in 0..w.events.len() { if let EventKind::Said { to, words } = &w.events[i].kind && w.events[i].actor == EntityId::PLAYER && !to.is_none() && ws_law::echo::owns_up(words) { let to = *to; let t = w.tick; w.mind.confess(to, t, ops); } }
    for (who, line) in std::mem::take(&mut w.echo.said) { if who == w.player.talk { w.mind.enrich(who, &line); w.hud_dirty = true; } }
    let out = std::mem::take(&mut w.story.out);
    for (text, sub, style) in out.titles { w.render.push(RenderEvent::Title { text, sub, style }); }
    for (who, line) in out.talk { if who == w.player.talk { w.mind.enrich(who, &line); w.hud_dirty = true; } }
    for (topic, _) in out.claims { w.mind.seed_belief(topic.as_str(), 65, 3); }
}

/// Where each Leaf is now. One of each exists, so the first place it is seen in is the place.
fn pages(w: &mut World) {
    for i in 0..w.story.pages.len() {
        let p = w.story.pages[i]; if matches!(p.place, Where::With(..) | Where::Tray) { continue; } let t = Thing::item(page_of(p.leaf)); let here = BlockPos::from_vec(w.player.pos);
        let (place, at) = if w.inv.count(t) > 0 { (Where::Pack, here) }
            else if w.tick % 100 != 9 && p.place != Where::Pack { continue }
            else if let Some(e) = w.ents.list.iter_mut().find(|e| e.alive && e.stack.thing == t && !e.stack.is_empty()) { let at = e.block_pos(); if e.kind == EntKind::Item { e.persist = true; (Where::Ground, at) } else { (Where::Beast(e.species), at) } }
            else if let Some((at, _)) = w.chests.iter().find(|(_, c)| c.slots.iter().any(|s| s.thing == t && !s.is_empty())) { (Where::Crate, *at) }
            else if !w.is_loaded(p.at) && p.place != Where::Lost { continue } // left somewhere far off; it will still be there
            else { (Where::Lost, p.at) };
        let mut s = std::mem::take(&mut w.story); s.set_page(&*w, p.leaf, place, at); w.story = s;
        // lost things come ashore after a day: on the islet of Glasswater, or back where the page was first kept
        if place == Where::Lost && w.tick > p.since + w.settings.ticks_per_day() {
            let shore = if w.settings.classic_valley { w.stand_y(128, 41).map(|y| BlockPos::new(128, y, 41)) } else { w.generator.story_place(p.leaf).and_then(|q| w.stand_y(q.x, q.z).map(|y| BlockPos::new(q.x, y, q.z))) };
            if let Some(q) = shore && let Some(id) = w.drop_item(q.center(), ItemStack::new(t, 1), glam::Vec3::ZERO) && let Some(e) = w.ents.get_mut(id) { e.persist = true; }
        }
    }
}
/// Things worth a neighbour's breath that did not come through an echo.
fn tell(w: &World, e: &mut ws_law::echo::EchoState) {
    let me = EntityId::PLAYER; let nobody = Ref::default(); let at = BlockPos::from_vec(w.player.pos); let here = Ref { at, alive: true, ..nobody };
    for ev in &w.events {
        if ev.actor != me { continue; }
        match &ev.kind {
            EventKind::Recorded { kind } => { let s = kind.as_str(); let (pool, key) = if let Some(k) = s.strip_prefix("boss_felled:") { ("boss_felled", k) } else if let Some(k) = s.strip_prefix("boss_spared:") { ("boss_spared", k) } else if s == "left_to_die" { ("left_to_die", "") } else { continue }; let name = crate::moves::lib().boss(Sym::new(key)).map(|b| b.name.clone()).unwrap_or_default(); e.remark(w, pool, &name, Ref { at: ev.pos, ..here }); }
            EventKind::Tamed { species, .. } => { let n = w.reg.species(*species).map(|d| d.name.to_lowercase()).unwrap_or_default(); if w.reg.species(*species).is_some_and(|d| d.tags.iter().any(|t| matches!(t.as_str(), "predator" | "giant" | "deep"))) { e.remark(w, "tamed_wild", &n, here); } }
            EventKind::Gave { to, thing, .. } if leaf_of(thing.key).is_some() => { let k = w.villager_keys.get(&to.0).copied().unwrap_or_default(); e.remark(w, "gave_leaf", "", Ref { id: *to, key: k, ..here }); }
            _ => {}
        }
    }
    for c in w.story.errands.closed.iter().skip(w.story.heard as usize) { if c.who.is_some() && c.way < 255 { let id = w.villager_keys.iter().find(|v| *v.1 == c.who).map(|v| EntityId(*v.0)).unwrap_or_default(); e.remark(w, if c.way < 254 { "errand_done" } else { "errand_dropped" }, &c.title, Ref { id, key: c.who, ..here }); } }
    if w.story.ending.is_some() && w.story.ended + 1 >= w.tick { e.remark(w, &format!("ending_{}", w.story.ending), "", here); }
}

/// Errands and the mystery's own thread, with whatever has come back to your door on top.
pub(crate) fn quests(w: &World) -> Vec<QuestView> { let mut v = w.story.quests(); if let Some(q) = w.echo.quest(w) { v.insert(0, q); } v }
