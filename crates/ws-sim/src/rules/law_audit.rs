//! A report, not a check: every shipped law template and every Director law body is enacted alone in a real
//! World, its hosts are put in front of it, its triggers are raised, the hour and the weather go round, and
//! what each rule then did is counted. Run it with
//! `scripts/cargo-lock.sh test --release -p ws-sim --lib law_audit -- --ignored --nocapture`.
//! The findings are written up in docs/build/rules-engine.md.
use super::{world_tests::my_phases, Ev, Fire, Host, Subject, Trig};
use crate::world::World;
use glam::Vec3;
use std::sync::Arc;
use ws_types::*;

fn settle(w: &mut World) { while !w.ready() { w.pump_sync(); } }
fn fresh() -> World {
    let s = WorldSettings { villager_count: 0, creature_pct: 0, ai_enabled: false, weather: WeatherMode::Off, ..Default::default() };
    let mut w = World::new(s, &PlayerProfile::default());
    for _ in 0..12 { settle(&mut w); w.advance(&[]); }
    w
}
struct RuleRow { on: String, hosts: usize, hits: [u32; 3], conds: String }
struct Row { key: Sym, src: &'static str, text: String, props: u32, dials: usize, rules: Vec<RuleRow> }

fn trig_name(t: &Trigger) -> String { let s = format!("{t:?}"); s.split([' ', '(', '{']).next().unwrap_or("").to_string() }

fn audit(law: &Law, src: &'static str) -> Row {
    let mut law = law.clone();
    (law.scope, law.status, law.strength, law.id) = (LawScope::World, LawStatus::Active, 100, LawId(1));
    let mut w = fresh();
    let base = w.reg.clone();
    let mods = super::scaled_mods(std::slice::from_ref(&law));
    let mut r = (*base).clone();
    r.rebuild(&mods.iter().collect::<Vec<_>>());
    let diff = |a: &[Props], b: &[Props]| a.iter().zip(b).map(|(x, y)| x.0.iter().zip(&y.0).filter(|(p, q)| p != q).count() as u32).sum::<u32>();
    let props = diff(&base.eff_blocks, &r.eff_blocks) + diff(&base.eff_species, &r.eff_species) + diff(&base.eff_items, &r.eff_items);
    let reg = Arc::new(r);
    w.reg = reg.clone();
    crate::creatures::rebuild(&mut w);
    w.rules.0.audit = true;
    w.rules.0.compile(reg.clone(), std::slice::from_ref(&law));
    let (px, pz) = (w.player.pos.x.floor() as i32, w.player.pos.z.floor() as i32);
    let (mut cells, mut beasts, mut items, mut hosts) = (Vec::new(), Vec::new(), Vec::new(), vec![0usize; law.rules.len()]);
    let mut spot = 0;
    for (j, lr) in law.rules.iter().enumerate() {
        let h = &lr.host;
        if h.kinds.matches(Kinds::BLOCK) {
            for (i, d) in reg.blocks.iter().enumerate().skip(1) {
                if d.key.is_none() || !h.matches(Kinds::BLOCK, d.key, &d.tags, &reg.eff_blocks[i]) { continue; }
                hosts[j] += 1;
                if hosts[j] > 3 { continue; }
                // a patch of it standing on the ground near the player
                let (ox, oz) = (px + 5 + (spot % 5) * 9, pz + 5 + (spot / 5) * 9); spot += 1;
                for dx in 0..7 { for dz in 0..7 { if let Some(y) = w.stand_y(ox + dx, oz + dz) { let p = BlockPos::new(ox + dx, y, oz + dz); w.set_cell(p, Cell::new(BlockId(i as u16))); if (dx + dz) % 5 == 0 { cells.push((j, p)); } } } }
            }
        }
        if h.kinds.0 == 0 || h.kinds.0 & Kinds::CREATURE.0 != 0 {
            let mut n = 0;
            for (i, d) in reg.species.iter().enumerate() {
                if !h.matches(Kinds::CREATURE, d.key, &d.tags, &reg.eff_species[i]) { continue; }
                hosts[j] += 1; n += 1;
                if n > 3 { continue; }
                for k in 0..2 { let (x, z) = (px - 6 - (beasts.len() as i32 % 8) * 3, pz - 6 - k * 3 - (beasts.len() as i32 / 8) * 6); if let Some(y) = w.stand_y(x, z) && let Some(id) = crate::spawn::spawn_creature(&mut w, d.key, Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5)) { beasts.push((j, id)); } }
            }
        }
        let ix = w.rules.0.ix.clone();
        let attached = |slot: u32| ix.rules_of(slot, lr.rule.on.index()).iter().any(|ri| ix.rules[*ri as usize].from_law && ix.rules.iter().filter(|r| r.from_law).position(|r| r.uid == ix.rules[*ri as usize].uid) == Some(j));
        if attached(ix.slot_player()) { hosts[j] += 1; beasts.push((j, EntityId::PLAYER)); }
        if attached(ix.slot_villager()) {
            hosts[j] += 1;
            for k in 0..2 { let (x, z) = (px - 4 - k * 2, pz + 6 + (j as i32 % 6) * 2); if let Some(y) = w.stand_y(x, z) { let mut v = ws_mind::MindState::invent(7, (j * 2) as u32 + k as u32, BlockPos::new(x, y, z)); v.home = (x, y, z); if let Some(id) = crate::ops::spawn_villager(&mut w, &v) { if let Some(e) = w.ents.get_mut(id) { e.pos = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5); e.prev = e.pos; } beasts.push((j, id)); } } }
        }
        if h.kinds.0 & Kinds::ITEM.0 != 0 { for (i, d) in reg.items.iter().enumerate() { if h.matches(Kinds::ITEM, d.key, &d.tags, &reg.eff_items[i]) { hosts[j] += 1; if items.iter().filter(|x: &&(usize, Sym)| x.0 == j).count() < 2 { items.push((j, d.key)); } } } }
    }
    // what a trigger names besides its host: a creature of that kind to be the other one, or a patch of that
    // block (a dropped thing of that kind) beside the hosts for them to see
    let mut partner: Vec<Option<EntityId>> = vec![None; law.rules.len()];
    let mut seen_cells: Vec<(usize, BlockPos)> = Vec::new();
    for (j, lr) in law.rules.iter().enumerate() {
        let (Trigger::Sees { what: sel } | Trigger::Killed { what: sel } | Trigger::Ate { what: sel } | Trigger::Strikes { what: sel } | Trigger::Died { by: sel } | Trigger::Hit { by: sel } | Trigger::Touched { by: sel } | Trigger::Broken { by: sel }) = &lr.rule.on else { continue };
        if sel.kinds.0 == 0 && sel.id.is_none() && sel.tag.is_none() && sel.need.is_empty() { continue; }
        let near: Vec<Vec3> = beasts.iter().filter(|b| b.0 == j).filter_map(|b| w.pos_of(b.1)).collect();
        let Some(&home) = near.first().or(Some(&(w.player.pos + Vec3::new(-3.0, 0.0, -3.0)))) else { continue };
        if let Some((i, d)) = reg.species.iter().enumerate().find(|(i, d)| sel.matches(Kinds::CREATURE, d.key, &d.tags, &reg.eff_species[*i])) { let _ = i; partner[j] = crate::spawn::spawn_creature(&mut w, d.key, home + Vec3::new(1.5, 0.0, 1.5)); }
        else if sel.kinds.0 & Kinds::PLAYER.0 != 0 { partner[j] = Some(EntityId::PLAYER); }
        else if let Some((i, _)) = reg.blocks.iter().enumerate().skip(1).find(|(i, d)| d.key.is_some() && sel.matches(Kinds::BLOCK, d.key, &d.tags, &reg.eff_blocks[*i])) {
            for p in &near { let c = BlockPos::from_vec(*p); for (dx, dz) in [(2, 0), (0, 2), (-2, 0), (0, -2), (2, 2)] { if let Some(y) = w.stand_y(c.x + dx, c.z + dz) { let q = BlockPos::new(c.x + dx, y, c.z + dz); w.set_cell(q, Cell::new(BlockId(i as u16))); seen_cells.push((j, q)); } } }
        }
        else if let Some((_, d)) = reg.items.iter().enumerate().find(|(i, d)| sel.matches(Kinds::ITEM, d.key, &d.tags, &reg.eff_items[*i])) { partner[j] = w.drop_item(home + Vec3::new(1.0, 0.5, 0.0), ItemStack::new(Thing::item(d.key), 1), Vec3::ZERO); }
    }
    // conditions that can be arranged are arranged: what must be near is put near, what must be beside is put beside
    for (j, lr) in law.rules.iter().enumerate() {
        for c in lr.rule.conds.iter().filter(|c| !c.not) {
            let spots: Vec<BlockPos> = cells.iter().filter(|x| x.0 == j).map(|x| x.1).chain(beasts.iter().filter(|b| b.0 == j).filter_map(|b| w.pos_of(b.1)).map(BlockPos::from_vec)).collect();
            match &c.c {
                Cond::Near { what, cmp: Cmp::Ge | Cmp::Gt, n, .. } => {
                    let want = (*n as usize + 1).min(4);
                    if let Some((_, d)) = reg.species.iter().enumerate().find(|(i, d)| what.kinds.0 & Kinds::BLOCK.0 == 0 && what.matches(Kinds::CREATURE, d.key, &d.tags, &reg.eff_species[*i])) {
                        for p in spots.iter().take(3) { for k in 0..want { crate::spawn::spawn_creature(&mut w, d.key, p.center() + Vec3::new(1.0 + k as f32 * 0.5, 0.0, -1.0)); } }
                    } else if let Some((i, _)) = reg.blocks.iter().enumerate().skip(1).find(|(i, d)| d.key.is_some() && what.matches(Kinds::BLOCK, d.key, &d.tags, &reg.eff_blocks[*i])) {
                        for p in &spots { for (dx, dz) in [(1, 1), (-1, 1), (1, -1), (-1, -1)].into_iter().take(want) { if let Some(y) = w.stand_y(p.x + dx, p.z + dz) { w.set_cell(BlockPos::new(p.x + dx, y.max(p.y), p.z + dz), Cell::new(BlockId(i as u16))); } } }
                    } else if what.kinds.0 & Kinds::PLAYER.0 != 0 && let Some(p) = spots.first() { w.player.pos = p.center() + Vec3::new(2.0, 0.5, 2.0); w.player.prev = w.player.pos; }
                }
                Cond::Adjacent { what, dirs } => {
                    let f = Face::ALL.into_iter().find(|f| *dirs == 0 || dirs & 1 << *f as u8 != 0).unwrap_or(Face::PosX);
                    let b = if what.id == Sym::new("air") { Some(BlockId::AIR) } else { reg.blocks.iter().enumerate().skip(1).find(|(i, d)| d.key.is_some() && what.matches(Kinds::BLOCK, d.key, &d.tags, &reg.eff_blocks[*i])).map(|(i, _)| BlockId(i as u16)) };
                    if let Some(b) = b { for p in cells.iter().filter(|x| x.0 == j).map(|x| x.1).collect::<Vec<_>>() { w.set_cell(p.step(f), Cell::new(b)); } }
                }
                _ => {}
            }
        }
    }
    for e in &mut w.ents.list { e.hp = 60_000; e.hp_max = 60_000; e.persist = true; }
    w.ents.rebuild_grid(w.player.pos);
    let others: Vec<EntityId> = w.ents.list.iter().filter(|e| e.is_being()).map(|e| e.id).collect();
    let me = EntityId::PLAYER;
    for t in 0..1600u64 {
        if t % 100 == 0 {
            // the hour and the weather go round, and each change is announced
            let k = t / 100;
            let len = w.time.day_len();
            crate::time::set_clock(&mut w, [len / 4, len / 2 + 5, len * 3 / 4, len * 58 / 100, 5, len * 26 / 100, len * 76 / 100, len / 8][(k % 8) as usize]);
            w.time.weather = [WeatherKind::Clear, WeatherKind::Rain, WeatherKind::Storm, WeatherKind::Snow, WeatherKind::Fog, WeatherKind::Ash, WeatherKind::Cloudy, WeatherKind::Clear][((k / 2) % 8) as usize];
            for p in [Phase::Dawn, Phase::Day, Phase::Dusk, Phase::Night, Phase::Noon, Phase::Midnight, Phase::Moonrise] { if w.time.is_phase(p) { w.events_prev.push(Event { tick: w.tick, pos: BlockPos::default(), actor: EntityId::NONE, kind: EventKind::DayPhase(p) }); } }
            w.events_prev.push(Event { tick: w.tick, pos: BlockPos::default(), actor: EntityId::NONE, kind: EventKind::WeatherStarted(w.time.weather) });
            w.carry_prev = 0;
        }
        // flags, levels, counters and wounds that a condition asks for come and go
        if t % 200 == 120 || t % 200 == 190 || t == 350 {
            let on = t % 200 == 120;
            for (j, lr) in law.rules.iter().enumerate() {
                for c in lr.rule.conds.iter().filter(|c| !c.not) {
                    match &c.c {
                        Cond::Flag { who: Who::Me, flag } if t != 350 => {
                            for p in cells.iter().filter(|x| x.0 == j).map(|x| x.1).collect::<Vec<_>>() { let cur = w.get_cell(p); if !cur.is_air() { w.set_cell(p, cur.set_flag(*flag, on)); } }
                            for id in beasts.iter().filter(|b| b.0 == j).map(|b| b.1) { if id == me { w.player.flags = if on { w.player.flags | *flag as u8 } else { w.player.flags & !(*flag as u8) }; } else if let Some(e) = w.ents.get_mut(id) { e.flags = if on { e.flags | *flag as u8 } else { e.flags & !(*flag as u8) }; } }
                        }
                        Cond::Level { who: Who::Me, cmp: Cmp::Ge | Cmp::Gt | Cmp::Eq, v } if on => for p in cells.iter().filter(|x| x.0 == j).map(|x| x.1).collect::<Vec<_>>() { let cur = w.get_cell(p); if !cur.is_air() { w.set_cell(p, cur.set_level((*v + 1).min(15))); } },
                        Cond::Health { who: Who::Me, cmp: Cmp::Le | Cmp::Lt, pct } if t != 350 => for id in beasts.iter().filter(|b| b.0 == j).map(|b| b.1) { if let Some(e) = w.ents.get_mut(id) { e.hp = if on { ((e.hp_max as u32 * *pct as u32 / 100) as u16).saturating_sub(1).max(1) } else { e.hp_max }; } },
                        Cond::Counter { key, cmp: Cmp::Ge | Cmp::Gt, v } if t == 350 => { let at = cells.iter().find(|x| x.0 == j).map(|x| x.1).unwrap_or(BlockPos::from_vec(w.player.pos)); w.rules.count(*key, at, v.saturating_mul(2).saturating_add(5)); }
                        _ => {}
                    }
                }
            }
        }
        if t % 7 == 0 {
            let other = |k: usize| others.get((t as usize / 7 + k) % others.len().max(1)).copied().unwrap_or(me);
            for (k, &(j, p)) in cells.iter().enumerate() {
                let on = &law.rules[j].rule.on;
                match on {
                    Trigger::Touched { .. } | Trigger::Hit { .. } | Trigger::Broken { .. } => crate::rules::fire(&mut w, Fire::new(on, Host::Cell(p), p).by(if (t / 7 + k as u64) % 2 == 0 { me } else { other(k) })),
                    Trigger::Used | Trigger::Placed | Trigger::Eaten => crate::rules::fire(&mut w, Fire::new(on, Host::Cell(p), p).by(me)),
                    Trigger::Signal(s) => w.rules.0.push(Ev::area(Trig::Signal(*s), p, 2).by(Subject::Ent(me))),
                    Trigger::Counter { key, v, .. } if t == 350 => { w.rules.count(*key, p, v.saturating_mul(2).saturating_add(5)); }
                    Trigger::FlagSet(f) if t % 70 == 0 => { let c = w.get_cell(p); w.set_cell(p, c.set_flag(*f, true)); }
                    Trigger::FlagCleared(f) if t % 70 == 35 => { let c = w.get_cell(p); w.set_cell(p, c.set_flag(*f, false)); }
                    _ => {}
                }
            }
            for (k, &(j, id)) in beasts.iter().enumerate() {
                let on = &law.rules[j].rule.on;
                let at = w.pos_of(id).map(BlockPos::from_vec).unwrap_or_default();
                let by = match partner[j] { Some(p) if p != id => p, _ if id == me || (t / 7 + k as u64) % 2 == 1 => other(k + 1), _ => me };
                // a block it could see stands beside it: sometimes it is pointed out, the rest is the engine's own looking
                if matches!(on, Trigger::Sees { .. }) && t % 70 == 0 && let Some(&(_, q)) = seen_cells.iter().find(|c| c.0 == j) { w.rules.0.push(Ev::on(Trig::Sees, Subject::Ent(id), at).by(Subject::Cell(q))); }
                match on {
                    Trigger::Hears { .. } => { let mut f = Fire::new(on, Host::Entity(id), at).by(by); f.flag = [0, 3, 8, 20][(t / 7 % 4) as usize]; crate::rules::fire(&mut w, f); }
                    Trigger::Hurt | Trigger::Hit { .. } | Trigger::Sees { .. } | Trigger::Ate { .. } | Trigger::Killed { .. } | Trigger::Died { .. } | Trigger::Strikes { .. } | Trigger::Touched { .. } | Trigger::Used | Trigger::Eaten | Trigger::Born => crate::rules::fire(&mut w, Fire::new(on, Host::Entity(id), at).by(by)),
                    Trigger::Signal(s) => w.rules.0.push(Ev::area(Trig::Signal(*s), at, 2).by(Subject::Ent(by))),
                    Trigger::Spoken { topic } => w.rules.0.push(Ev::area(Trig::Spoken(*topic), at, 2).by(Subject::Ent(by))),
                    Trigger::Counter { key, v, .. } if t == 350 => { w.rules.count(*key, at, v.saturating_mul(2).saturating_add(5)); }
                    _ => {}
                }
            }
            for &(j, item) in &items {
                let on = &law.rules[j].rule.on;
                let at = BlockPos::from_vec(w.player.pos);
                if matches!(on, Trigger::Used | Trigger::Eaten | Trigger::Strikes { .. }) { crate::rules::fire(&mut w, Fire::new(on, Host::Item { holder: me, item }, at).by(other(0)).aim(other(1), at)); }
            }
        }
        my_phases(&mut w);
    }
    let ix = w.rules.0.ix.clone();
    let rules = ix.rules.iter().filter(|r| r.from_law).zip(&law.rules).enumerate().map(|(j, (cr, lr))| RuleRow { on: trig_name(&lr.rule.on), hosts: hosts[j], hits: w.rules.0.hits.get(&cr.uid).copied().unwrap_or([0; 3]), conds: format!("on {:?} when {:?} chance {} cd {}", lr.rule.on, lr.rule.conds.iter().map(|c| (c.not, &c.c)).collect::<Vec<_>>(), lr.rule.chance, lr.rule.cooldown).replace("Condition", "") }).collect();
    Row { key: law.key, src, text: law.text.clone(), props, dials: law.dials.len(), rules }
}

#[test] #[ignore = "a report: run with --ignored --nocapture"]
fn law_audit() {
    let reg = ws_content::content().registry.clone();
    let mut laws: Vec<(Law, &'static str)> = Vec::new();
    // templates of content/laws, bound to the first thing they accept
    let ls = ws_law::LawState::new(&WorldSettings::default());
    let binds: Vec<Thing> = ["wolf", "woolback", "branchdeer", "fenhen", "hum_bee", "driftfish"].map(|k| Thing::creature(Sym::new(k))).into_iter()
        .chain(["paleleaf_log", "meadow_turf", "hullgrain_crop", "stone", "water", "tall_grass", "paleleaf_sapling", "torch", "char_seam", "mushroom"].map(|k| Thing::block(Sym::new(k))))
        .chain(["raw_meat", "bread", "stick"].map(|k| Thing::item(Sym::new(k)))).collect();
    for key in ls.template_keys() {
        // the binding under which most of the law's rules find a host
        let reach = |l: &Law| l.rules.iter().filter(|r| reg.blocks.iter().enumerate().skip(1).any(|(i, d)| r.host.matches(Kinds::BLOCK, d.key, &d.tags, &reg.eff_blocks[i])) || reg.species.iter().enumerate().any(|(i, d)| r.host.matches(Kinds::CREATURE, d.key, &d.tags, &reg.eff_species[i])) || r.host.kinds.0 & (Kinds::PLAYER.0 | Kinds::VILLAGER.0 | Kinds::ITEM.0) != 0).count() * 4 + l.mods.len() + l.dials.len();
        match binds.iter().filter_map(|b| ls.preview(key, *b, &reg)).max_by_key(|l| reach(l)) { Some(l) => laws.push((l, "law")), None => println!("{key} | law | NOTHING: no binding makes a law of this template") }
    }
    // law bodies of the Director
    for body in &ws_law::director::defs::library().laws {
        let mut best: Option<Law> = None;
        for (a, b) in [("wolf", "woolback"), ("hullgrain_crop", "meadow_turf"), ("paleleaf_log", "stone"), ("branchdeer", "wolf"), ("hullgrain_crop", "wolf"), ("wolf", "hullgrain_crop")] {
            let mut l = body.clone();
            ws_law::director::compose::bind_law(&mut l, Sym::new(a), Sym::new(b));
            let reach = |l: &Law| l.rules.iter().filter(|r| reg.blocks.iter().enumerate().skip(1).any(|(i, d)| d.key.is_some() && r.host.matches(Kinds::BLOCK, d.key, &d.tags, &reg.eff_blocks[i])) || reg.species.iter().enumerate().any(|(i, d)| r.host.matches(Kinds::CREATURE, d.key, &d.tags, &reg.eff_species[i])) || r.host.kinds.0 & (Kinds::PLAYER.0 | Kinds::VILLAGER.0 | Kinds::ITEM.0) != 0).count() * 4 + l.mods.len() + l.dials.len();
            if validate::law(&mut l, &reg).is_ok() && best.as_ref().is_none_or(|x| reach(&l) > reach(x)) { best = Some(l); }
        }
        match best { Some(l) => laws.push((l, "director")), None => println!("{} | director | NOTHING: does not validate under any binding", body.key) }
    }
    let only = std::env::var("LAW").ok();
    let list: Option<Vec<String>> = std::env::var("LAWS_FILE").ok().and_then(|f| std::fs::read_to_string(f).ok()).map(|t| t.split(',').map(|k| k.trim().to_string()).filter(|k| !k.is_empty()).collect());
    let (mut nothing, mut partial) = (Vec::new(), Vec::new());
    for (law, src) in &laws {
        if only.as_ref().is_some_and(|k| !law.key.as_str().contains(k.as_str())) || list.as_ref().is_some_and(|l| !l.iter().any(|k| k == law.key.as_str())) { continue; }
        let row = audit(law, src);
        let done = row.rules.iter().filter(|r| r.hits[2] > 0).count();
        let mut notes = Vec::new();
        for (j, r) in row.rules.iter().enumerate() {
            if r.hits[2] > 0 { continue; }
            notes.push(format!("#{j} {} {} [{}]", r.on, if r.hosts == 0 { "has no host".to_string() } else if r.hits[0] == 0 { "was never triggered or its trigger did not match".to_string() } else if r.hits[1] == 0 { format!("got {} triggers but its chance, cooldown or conditions never held", r.hits[0]) } else { format!("fired {} times with no effect", r.hits[1]) }, r.conds));
        }
        let verdict = if done == 0 && row.props == 0 && row.dials == 0 { nothing.push(row.key); "NOTHING" } else if done < row.rules.len() { partial.push(row.key); "partly" } else { "ok" };
        println!("{} | {} | {verdict} | props {} dials {} rules {done}/{} | {} | {}", row.key, row.src, row.props, row.dials, row.rules.len(), notes.join("; "), row.text.chars().take(110).collect::<String>());
    }
    println!("\n{} laws audited: {} do nothing, {} work in part", laws.len(), nothing.len(), partial.len());
    println!("nothing: {}", nothing.iter().map(|k| k.as_str()).collect::<Vec<_>>().join(", "));
}
