//! Every `Command`: the only way anything outside the simulation changes it.
use crate::{creatures, inventory, ops, player, world::World};
use glam::Vec3;
use std::sync::Arc;
use ws_types::*;

pub(crate) fn run(w: &mut World, cmds: &[Command]) { for c in cmds.iter().take(256) { one(w, c); } }

fn fin(v: f32, lo: f32, hi: f32) -> f32 { if v.is_finite() { v.clamp(lo, hi) } else { 0.0 } }

fn one(w: &mut World, c: &Command) {
    let dead = w.player.dead;
    // powers: Creative has them all, Survival earns them (gifts.rs answers for every command)
    if let Err(line) = crate::gifts::allow(w, c) {
        let title = crate::gifts::needs(w, c).map(|n| n.0.label()).unwrap_or("Not here");
        if matches!(c, Command::SetFly(_)) { w.player.flying = false; }
        ops::refuse_line(w, title, line); return;
    }
    match c {
        Command::WriteSign { .. } => {} // bridge: sim lead
        Command::NudgeLaw { law, up } => crate::gifts::nudge_law(w, *law, *up),
        Command::Dismantle { slot } => if !dead { crate::gifts::take_apart(w, *slot) },
        Command::AskHelp => crate::guide::ask(w),
        Command::PinQuest(_) | Command::DropQuest(_) | Command::LinkClues { .. } => {} // bridge: story agent (docs/PEAK.md) hooks in here
        Command::Tweak { thing, words } => crate::proving::with(w, |w, st| crate::proving::hook::tweak(w, st, *thing, words)),
        Command::Untweak { thing } => crate::proving::with(w, |w, st| crate::proving::hook::untweak(w, st, *thing)),
        Command::Move(m) => {
            let yaw = if m.yaw.is_finite() { m.yaw.rem_euclid(std::f32::consts::TAU) } else { w.player.yaw };
            w.player.input = MoveInput { dir: [fin(m.dir[0], -1.0, 1.0), fin(m.dir[1], -1.0, 1.0)], yaw, pitch: fin(m.pitch, -1.55, 1.55), jump: m.jump, sprint: m.sprint, crouch: m.crouch, rise: fin(m.rise, -1.0, 1.0) };
        }
        Command::Dig(on) => { w.player.digging = *on && !dead; if !*on { w.player.hold_ticks = 0; } }
        Command::Attack => { if !dead && w.player.attack_cd == 0 { let t = w.player.target_entity; if t.is_none() || w.ents.get(t).is_none() { w.player.swing = w.player.swing.wrapping_add(1); w.player.attack_cd = 6; } else { player::attack(w, t); } } }
        Command::Use => if !dead { player::use_action(w, true) },
        Command::Place => if !dead {
            let block = w.inv.get(w.player.selected).is_some_and(|s| s.thing.kind == ThingKind::Block);
            if block { if w.player.use_cd == 0 { w.player.use_cd = 4; player::place(w, None); } } else { player::use_action(w, false); }
        },
        Command::Pick => pick(w),
        Command::SelectSlot(s) => { if (*s as usize) < HOTBAR && *s != w.player.selected { let p = &mut w.player; p.selected = *s; p.eating = None; p.dig_at = None; p.dig_progress = 0; p.hold_ticks = 0; } }
        Command::MoveStack { from, to, count } => { let reg = w.reg.clone(); w.inv.move_stack(&reg, *from, *to, *count); }
        Command::DropSlot { slot, all } => {
            if dead || *slot as usize >= SLOTS { return; }
            let st = w.inv.take_slot(*slot, if *all { u16::MAX } else { 1 }); if st.is_empty() { return; }
            let (eye, dir) = (w.player.eye_pos(), w.player.look());
            let t = w.tick;
            if let Some(id) = w.drop_item(eye + dir * 0.4 - Vec3::Y * 0.3, st, dir * 5.0 + Vec3::Y * 1.5 + w.player.vel) && let Some(e) = w.ents.get_mut(id) { e.cool[0] = (t + 40) as u32; }
        }
        Command::Equip { slot } => {
            let reg = w.reg.clone(); let s = *slot as usize; if s >= SLOTS { return; }
            if s >= ARMOR_AT { if let Some(free) = (HOTBAR..ARMOR_AT).chain(0..HOTBAR).find(|i| w.inv.slots[*i].is_empty()) { w.inv.move_stack(&reg, *slot, free as u8, 0); } }
            else if let Some(st) = w.inv.get(*slot) && st.thing.kind == ThingKind::Item && let Some(d) = reg.item(st.thing.key) {
                let ix = match d.slot { ArmorSlot::Head => 0, ArmorSlot::Chest => 1, ArmorSlot::Legs => 2, ArmorSlot::Feet => 3, ArmorSlot::None => return };
                w.inv.move_stack(&reg, *slot, (ARMOR_AT + ix) as u8, 0);
            }
        }
        Command::Eat { slot } => if !dead { player::eat(w, *slot) },
        Command::SetFly(on) => { if !*on { w.player.flying = false; } else { w.player.flying = *on; if *on { w.player.vel.y = w.player.vel.y.max(0.0); } } }
        Command::Craft { recipe, count, material } => if !dead { inventory::craft(w, *recipe, *count, *material); },
        Command::Fuse { a, b, binder } => if !dead { fuse(w, *a, *b, *binder) },
        Command::Describe { words } => if !dead {
            let words = ws_types::text::clean(words, limits::DESCRIBE_LEN); if words.is_empty() { return; }
            let reg = w.reg.clone();
            // words for things never met are heard as their nearest known cousin
            let (heard, notes) = crate::gifts::hear(w, &words);
            match ws_create::describe_parts(&heard, &reg) {
                Ok((mut made, parts)) => {
                    made.notes.extend(notes.iter().cloned());
                    if let Some(n) = notes.first() { w.render.push(RenderEvent::Toast { title: "The world guesses".into(), text: n.clone(), icon: sym!("page"), entry: EntryId(0) }); }
                    let parts = parts.into_iter().take(4).map(|p| p.creation).collect();
                    ops::make(w, made, Verb::Describe, words, Vec::new(), Vec::new(), parts);
                }
                Err(e) => inventory::deny(w, &e),
            }
        },
        Command::CreativeGive { thing, count } => {
            if w.settings.mode != GameMode::Creative || !w.reg.exists(*thing) { return; }
            match thing.kind {
                ThingKind::Block | ThingKind::Item => w.give(EntityId::PLAYER, *thing, (*count).clamp(1, 999)),
                ThingKind::Creature => { let at = BlockPos::from_vec(w.player.eye_pos() + w.player.look() * 3.0); w.ops.push(Op::Spawn { species: thing.key, at, count: (*count).clamp(1, 4) as u8, r: 1 }); }
                ThingKind::Spell => { if let Some(mut s) = w.reg.spell(thing.key).cloned() { ws_create::magic::compile(&mut s); ops::learn_spell(w, s); } }
                ThingKind::Building => {}
            }
        }
        Command::CrateMove { crate_at, from_crate, slot, count } => if !dead { inventory::crate_move(w, *crate_at, *from_crate, *slot, *count) },
        Command::Say { to, words } => if !dead {
            let words = ws_types::text::clean(words, limits::SAY_LEN); if words.is_empty() { return; }
            let me = BlockPos::from_vec(w.player.pos);
            let near = to.is_none() || w.ents.get(*to).is_some_and(|e| e.pos.distance(w.player.pos) <= 16.0);
            if !near { return; }
            if !to.is_none() && w.ents.get(*to).is_some_and(|e| e.kind == EntKind::Villager) { w.player.talk = *to; }
            w.render.push(RenderEvent::Bubble { who: EntityId::PLAYER, text: words.clone(), mood: Mood::Content });
            w.emit(me, EntityId::PLAYER, EventKind::Said { to: *to, words });
            w.hud_dirty = true;
        },
        Command::Give { to, slot, count } => if !dead {
            let Some((kind, pos)) = w.ents.get(*to).map(|e| (e.kind, e.pos)) else { return };
            if pos.distance(w.player.pos) > 6.0 { return; }
            if kind != EntKind::Villager { creatures::use_on(w, *to, *slot); return; }
            let st = w.inv.take_slot(*slot, (*count).max(1)); if st.is_empty() { return; }
            w.emit(BlockPos::from_vec(pos), EntityId::PLAYER, EventKind::Gave { to: *to, thing: st.thing, count: st.count });
            w.sound(pos, sym!("pickup"), 0.6, 0.9); w.hud_dirty = true;
        },
        Command::Trade { with, offer, count, want } => if !dead { trade(w, *with, *offer, *count, *want) },
        Command::RingBell { at } => if !dead { player::ring_bell(w, *at) },
        Command::Mount { target } => if !dead {
            if w.ents.get(*target).is_none_or(|e| e.pos.distance(w.player.pos) > 5.0) { return; }
            if creatures::mount(w, *target) { w.player.flying = false; } else { inventory::deny(w, "It will not carry you."); }
        },
        Command::Sleep { at } => if !dead { player::sleep(w, *at) },
        Command::Cast { spell } => ops::cast(w, *spell),
        Command::LearnSpell { spell } => {
            let mut c = Creation::Spell(spell.clone());
            if validate::creation(&mut c, &w.reg).is_err() { return; }
            let Creation::Spell(mut s) = c else { return };
            ws_create::magic::compile(&mut s);
            if ops::learn_spell(w, s.clone()) && !w.reg.exists(Thing::spell(s.key)) { ops::register(w, Creation::Spell(s), Origin::Player { parents: vec![], words: String::new() }); }
        }
        Command::Respawn => player::respawn(w),
        Command::LawStatus { law, status } => { if w.law.set_status(*law, *status, "you", w.tick) { let at = BlockPos::from_vec(w.player.pos); w.emit(at, EntityId::PLAYER, EventKind::LawChanged { law: *law, status: *status }); w.hud_dirty = true; } }
        Command::SetOptions(s) => set_options(w, s),
        Command::SetLook(p) => { let mut p = (**p).clone(); p.name = ws_types::text::clean(&p.name, 24); if p.name.is_empty() { p.name = "Wanderer".into(); } w.profile = p; }
        Command::RetireCreation(t) => ops::retire(w, *t),
        Command::PlaceBuilding { key, at, turn } => if !dead { ops::place_building(w, *key, *at, *turn) },
        Command::Import(c) => crate::proving::with(w, |w, st| crate::proving::hook::import(w, st, c)),
        Command::SaveBuilding { a, b, name } => ops::save_building(w, *a, *b, name),
        Command::Ai(r) => if !crate::proving::with(w, |w, st| crate::proving::hook::reply(w, st, r)) { ai(w, r) },
        Command::Teleport { x, y, z } => {
            if !(x.is_finite() && y.is_finite() && z.is_finite()) { return; }
            let lim = w.settings.size.half_extent() as f32 - 2.0;
            let p = &mut w.player; p.pos = Vec3::new(x.clamp(-lim, lim), y.clamp(-16.0, 380.0), z.clamp(-lim, lim)); p.prev = p.pos; p.vel = Vec3::ZERO; p.air_peak = p.pos.y; p.mounted = EntityId::NONE; p.dig_at = None; p.dig_progress = 0; p.sleeping = false;
            w.time.lapse = 1;
        }
        Command::SkipTicks(n) => { w.skip = w.skip.saturating_add(*n).min(200_000); }
        Command::SetTime(t) => crate::time::set_clock(w, *t),
        Command::SetWeather(k) => { crate::time::set_weather(w, *k, 6000); let p = w.player.pos; w.sound(p, sym!("wind"), 0.8, 1.0); }
        Command::WriteLaw { words } => {
            let words = ws_types::text::clean(words, limits::DESCRIBE_LEN); if words.is_empty() { return; }
            match ws_create::truth_to_law(&words, &w.reg) {
                Some(mut law) => {
                    // the gift, the rest between laws and the Wonder it costs
                    if let Err(line) = crate::gifts::write_law(w) { ops::refuse_line(w, Gift::Lawspeaking.label(), line); return; }
                    let at = BlockPos::from_vec(w.player.pos);
                    law.cause = Cause { kind: CauseKind::Words, actor: "you".into(), actor_id: EntityId::PLAYER, line: format!("Your word: {words}"), at, ..Default::default() };
                    w.ops.push(Op::ProposeLaw(Box::new(law)));
                }
                None => inventory::deny(w, "The world does not know how to make that true."),
            }
        }
    }
}

fn pick(w: &mut World) {
    let Some((at, _)) = w.player.target else { return };
    let cell = w.get_cell(at); if cell.is_air() { return; }
    let thing = Thing::block(w.reg.block(cell.block()).key);
    let sel = w.player.selected; let reg = w.reg.clone();
    if let Some(i) = w.inv.slots[..ARMOR_AT].iter().position(|s| !s.is_empty() && s.thing == thing) {
        if i < HOTBAR { w.player.selected = i as u8; } else { w.inv.slots.swap(i, sel as usize); w.inv.touch(); }
    } else if w.settings.mode == GameMode::Creative {
        let slot = if w.inv.slots[sel as usize].is_empty() { sel as usize } else { (0..HOTBAR).find(|i| w.inv.slots[*i].is_empty()).unwrap_or(sel as usize) };
        w.inv.slots[slot] = ItemStack::new(thing, inventory::stack_max(&reg, thing)); w.inv.touch(); w.player.selected = slot as u8;
    }
}

fn fuse(w: &mut World, a: u8, b: u8, binder: u8) {
    let (Some(sa), Some(sb)) = (w.inv.get(a).cloned(), w.inv.get(b).cloned()) else { return };
    if a == b && sa.count < 2 { inventory::deny(w, "Fusing needs two things."); return; }
    let bind = if binder == 255 || binder == a || binder == b { None } else { w.inv.get(binder).cloned() };
    let reg = w.reg.clone();
    match ws_create::fuse(sa.thing, sb.thing, bind.as_ref().map(|s| s.thing), &reg) {
        Ok(made) => {
            let living = [&sa, &sb].iter().any(|s| s.thing.kind == ThingKind::Item && reg.item(s.thing.key).is_some_and(|d| d.role == ItemRole::Essence));
            let need = if living { 3 } else if sa.thing.kind == ThingKind::Item || sb.thing.kind == ThingKind::Item { 2 } else { 1 };
            if crate::gifts::level(w, Gift::Joining) < need { ops::refuse(w, Gift::Joining, need); return; }
            let mut inputs = Vec::new();
            if w.settings.mode != GameMode::Creative { inputs.push(w.inv.take_slot(a, 1)); inputs.push(w.inv.take_slot(b, 1)); if bind.is_some() { inputs.push(w.inv.take_slot(binder, 1)); } }
            let words = format!("{} + {}", reg.name(sa.thing), reg.name(sb.thing));
            ops::make(w, made, Verb::Fuse, words, inputs, vec![sa.thing, sb.thing], Vec::new());
        }
        Err(e) => inventory::deny(w, &e),
    }
}

fn trade(w: &mut World, with: EntityId, offer: u8, count: u16, want: Thing) {
    // a spell as the thing wanted is a lesson; with no offer slot (255) it is a hire: the magician casts it on
    // what you look at, or on you
    if want.kind == ThingKind::Spell {
        if w.ents.get(with).is_none_or(|e| e.pos.distance(w.player.pos) > 8.0) { return; }
        let fee = w.magic.lessons(&*w, with).first().map(|l| l.price.0).unwrap_or(Thing::item(sym!("essence")));
        let has = w.inv.count(fee).min(u16::MAX as u32) as u16;
        let mut magic = std::mem::take(&mut w.magic); let mut ops = std::mem::take(&mut w.ops);
        let line = if offer == 255 { let t = if w.player.target_entity.is_none() || w.player.target_entity == with { EntityId::PLAYER } else { w.player.target_entity }; magic.hire(&*w, with, want.key, t, has, &mut ops).err() }
            else { match magic.buy_lesson(&*w, with, want.key, has, &mut ops) { Ok(sp) => { w.magic = std::mem::take(&mut magic); w.ops = std::mem::take(&mut ops); ops::learn_spell(w, sp); magic = std::mem::take(&mut w.magic); ops = std::mem::take(&mut w.ops); None } Err(e) => Some(e) } };
        w.magic = magic; w.ops = ops;
        if let Some(e) = line { inventory::deny(w, &e); } else { w.hud_dirty = true; }
        return;
    }
    let Some(pos) = w.ents.get(with).filter(|e| e.kind == EntKind::Villager).map(|e| e.pos) else { return };
    if pos.distance(w.player.pos) > 8.0 || !w.reg.exists(want) || !matches!(want.kind, ThingKind::Block | ThingKind::Item) { return; }
    let Some(st) = w.inv.get(offer).cloned() else { return };
    let n = count.clamp(1, st.count);
    // what they would give for yours, and what they ask for theirs (None = they do not sell that)
    let (po, pw) = (w.mind.offer_worth(&*w, with, st.thing), w.mind.asking(&*w, with, want));
    let (Some(po), Some(pw)) = (po, pw) else { inventory::deny(w, "They will not trade that."); return };
    let cost = (pw as u32 * w.dial(Dial::TradePrice) / 100).max(1);
    if po as u32 * n as u32 >= cost {
        w.inv.take_slot(offer, n); w.give(EntityId::PLAYER, want, 1);
        let at = BlockPos::from_vec(pos);
        w.emit(at, EntityId::PLAYER, EventKind::Gave { to: with, thing: st.thing, count: n });
        w.emit(at, EntityId::PLAYER, EventKind::Traded { with, thing: want });
        w.sound(pos, sym!("pickup"), 0.7, 1.1); w.hud_dirty = true;
    } else { inventory::deny(w, "They want more for that."); }
}

fn ai(w: &mut World, r: &AiReply) {
    match r {
        AiReply::Enriched { id, creation } => ops::enrich_forming(w, *id, Some(creation.clone())),
        AiReply::Failed { id } => ops::enrich_forming(w, *id, None),
        // a small mod around the thing that is forming: the best draft refines it, its other pieces become parts.
        // Laws in a pack are not taken here: they need their own test run before they may touch the world.
        AiReply::Pack { id, drafts, .. } => {
            let Some(draft) = drafts.first() else { ops::enrich_forming(w, *id, None); return };
            let reg = w.reg.clone();
            let Some(j) = w.forming.iter_mut().find(|j| j.id == *id && j.waiting_ai) else { return };
            let main = draft.iter().find(|c| std::mem::discriminant(*c) == std::mem::discriminant(&j.creation)).cloned();
            for c in draft.iter().filter(|c| std::mem::discriminant(*c) != std::mem::discriminant(&j.creation)).take(4) { let mut c = c.clone(); if j.parts.len() < 4 && validate::creation(&mut c, &reg).is_ok() && !reg.exists(c.thing()) { j.parts.push(c); } }
            ops::enrich_forming(w, *id, main);
        }
        AiReply::Dialogue { villager, line, .. } => { let line = ws_types::text::clean(line, limits::SAY_LEN); if !line.is_empty() { w.mind.enrich(*villager, &line); w.hud_dirty = true; } }
        AiReply::Flavor { entry, title, text, .. } => {
            let (title, text) = (ws_types::text::clean(title, limits::NAME_LEN * 2), ws_types::text::clean(text, limits::LORE_LEN * 2));
            if let Some(e) = w.law.history.iter_mut().find(|e| e.id == *entry) { if !title.is_empty() { e.title = title; }
            if !text.is_empty() { e.text = text; } w.history_len = usize::MAX; w.hud_dirty = true; }
        }
        AiReply::World { .. } => {}
    }
}

fn set_options(w: &mut World, s: &WorldSettings) {
    let mut s = s.clone(); s.sanitize();
    let o = &w.settings;
    // fixed when the world was made
    s.seed = o.seed; s.classic_valley = o.classic_valley; s.size = o.size; s.terrain = o.terrain; s.biomes = o.biomes; s.single_biome = o.single_biome; s.sea_level = o.sea_level; s.strange_truth.clone_from(&o.strange_truth);
    if s == *o { return; }
    let mut what: Vec<&str> = Vec::new();
    if s.mode != o.mode { what.push("how you play"); }
    if s.difficulty != o.difficulty { what.push("difficulty"); }
    if s.gravity_pct != o.gravity_pct { what.push("gravity"); }
    if s.day_minutes != o.day_minutes { what.push("the length of a day"); }
    if s.weather != o.weather || s.seasons != o.seasons { what.push("the weather"); }
    if s.creature_pct != o.creature_pct || s.villager_count != o.villager_count { what.push("who lives here"); }
    if s.magic_pct != o.magic_pct { what.push("magic"); }
    if s.change_speed_pct != o.change_speed_pct || s.change_wildness_pct != o.change_wildness_pct || s.director != o.director { what.push("how the world changes"); }
    if s.rules != o.rules { what.push("the rules"); }
    let text = if what.is_empty() { "You changed a world option.".to_string() } else { format!("You changed {}.", what.join(", ")) };
    w.settings = s;
    w.settings_ver = w.settings_ver.wrapping_add(1); w.settings_arc = Arc::new(w.settings.clone());
    if w.settings.mode != GameMode::Creative && w.player.eff.get(Prop::Flying) == 0 { w.player.flying = false; }
    let at = BlockPos::from_vec(w.player.pos);
    w.law.record(HistoryEntry { id: EntryId(0), tick: w.tick, kind: EntryKind::Setting, title: "World options".into(), text: text.clone(), cause: Cause { kind: CauseKind::Setting, actor: "you".into(), actor_id: EntityId::PLAYER, line: text, at, ..Default::default() }, law: None, believed: None, weight: 10 });
    w.hud_dirty = true;
}
