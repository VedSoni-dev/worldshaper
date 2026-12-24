//! Is it fair to a person? Encounters and lives of an ordinary beginner: how long they last, what warned them, what the page says.
//! `cargo-lock.sh test --release -p ws-sim --test fair -- --ignored --nocapture`; `LIVES=12 DAYS=3`.
use glam::Vec3;
use std::collections::BTreeMap;
use ws_sim::{spawn, World};
use ws_types::*;

const S: u64 = 20;
fn world(seed: u64) -> World {
    let s = WorldSettings { seed: if seed == 0 { CLASSIC_SEED } else { 9000 + seed }, classic_valley: seed == 0, ai_enabled: false, ..Default::default() };
    let mut w = World::new(s, &PlayerProfile { kit: 1, ..Default::default() }); settle(&mut w); w.advance(&[]); w
}
fn settle(w: &mut World) { while !w.ready() { w.pump_sync(); } }

/// Who hurt the player, when, and for how long that somebody could be noticed before: a sound or a sign at its place, or plain sight.
#[derive(Default)]
struct Watch { first: BTreeMap<u32, u64>, last_near: BTreeMap<u32, u64>, seen: BTreeMap<u32, u64>, hits: Vec<Hit>, deaths: Vec<Death> }
#[derive(Clone, Debug)]
struct Hit { tick: u64, by: String, kind: DamageKind, amount: u16, warn: Option<u64>, first: bool }
#[derive(Clone, Debug)]
struct Death { tick: u64, by: String, kind: DamageKind, warn: Option<u64>, took: u64, line: String }
impl Watch {
    fn look(&mut self, w: &mut World) {
        let t = w.tick; let eye = w.player.eye_pos(); let look = w.player.look();
        let mut heard: Vec<Vec3> = Vec::new();
        for r in w.render.drain(..) { match r { RenderEvent::Sound { at, gain, .. } if at.distance(eye) < 32.0 * gain => heard.push(at), RenderEvent::Telegraph { by, at, .. } => { self.first.entry(by.0).or_insert(t); heard.push(at); } RenderEvent::Fx { at, fx, .. } if fx.as_str() == "anger" => heard.push(at), _ => {} } }
        let near: Vec<(u32, Vec3, bool)> = w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Creature && e.pos.distance(eye) < 40.0).map(|e| (e.id.0, e.center(), e.target == EntityId::PLAYER)).collect();
        for (id, c, after) in near {
            let d = c.distance(eye); let v = (c - eye) / d.max(0.01);
            let light = w.light_at(BlockPos::from_vec(c)) as f32; let far = 4.0 + light * 3.0;
            let sees = d < far && look.dot(v) > 0.45 && ws_sim::physics::raycast(w, eye, v, d - 0.3, false).is_none();
            if sees { self.seen.insert(id, t); }
            if after || sees { self.last_near.insert(id, t); if sees || heard.iter().any(|h| h.distance(c) < 2.5) { self.first.entry(id).or_insert(t); } }
        }
        let gone: Vec<u32> = self.last_near.iter().filter(|(_, l)| t - **l > 400).map(|(i, _)| *i).collect(); for i in gone { self.last_near.remove(&i); self.first.remove(&i); }
        let ev: Vec<Event> = w.events_this_tick().to_vec();
        for e in ev { match e.kind {
            EventKind::Hurt { who, amount, kind, .. } if who == EntityId::PLAYER => {
                let by = w.ents.get(e.actor).map(|x| x.species.to_string()).unwrap_or(if e.actor.is_none() { String::new() } else { "gone".into() });
                let warn = self.first.get(&e.actor.0).map(|f| t - *f); let first = !self.hits.iter().any(|h| h.by == by && t - h.tick < 400);
                if first && std::env::var("TRACE").is_ok() { if let Some(x) = w.ents.get(e.actor) { println!("  {t} first bite by {} at {:?}: aggr {} hp {}/{} forced {} foe {:?} tier {} moves {:?}", by, x.pos, x.props.get(Prop::Aggressive), x.hp, x.hp_max, x.brain.has(ws_sim::entity::bit::FORCED), x.brain.foe, x.tier, w.moves.mover(e.actor).map(|m| (m.cur, m.elite, m.flags))); } else if by.is_empty() { let f = BlockPos::from_vec(w.player.pos); println!("  {t} {kind:?} {amount} by nobody at {f:?} in {} on {} beside {:?}", w.registry().block(w.block(f)).key, w.registry().block(w.block(f.down())).key, [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|d| w.registry().block(w.block(f.offset(d.0, 0, d.1))).key)); } }
                self.hits.push(Hit { tick: t, by, kind, amount, warn, first });
            }
            EventKind::PlayerDied { kind } => {
                let by = w.ents.get(e.actor).map(|x| x.species.to_string()).unwrap_or_default();
                let mut start = t; let mut warn = None; for h in self.hits.iter().rev() { if start - h.tick > 300 { break; } start = h.tick; warn = h.warn; }
                let line = w.law.history.iter().rev().take(8).find(|h| h.kind == EntryKind::Death && h.cause.actor_id == EntityId::PLAYER).map(|h| h.cause.line.clone()).unwrap_or_default();
                self.deaths.push(Death { tick: t, by, kind, warn, took: t - start, line });
            }
            _ => {}
        } }
    }
}

/// An ordinary beginner. Wanders by day, swings back when bitten, runs when it goes badly; `sense` = lights a torch and shuts itself in at night.
struct Beginner { rng: Rng, head: f32, turn_at: u64, foe: EntityId, hurt_at: u64, sense: bool, hut: Option<BlockPos>, stand: bool, pen: Option<Vec3> }
impl Beginner {
    fn new(seed: u64, sense: bool) -> Self { Beginner { rng: Rng::new(seed, 0xBE6, 1, 2), head: 0.0, turn_at: 0, foe: EntityId::NONE, hurt_at: 0, sense, hut: None, stand: false, pen: None } }
    fn act(&mut self, w: &World, hits: &[Hit], out: &mut Vec<Command>) {
        out.clear(); let t = w.tick; let p = &w.player;
        if p.dead { if t.is_multiple_of(60) { out.push(Command::Respawn); } self.hut = None; self.foe = EntityId::NONE; return; }
        if let Some(h) = hits.last() && h.tick == t && !h.by.is_empty() { self.hurt_at = t; self.foe = w.ents.list.iter().filter(|e| e.species.as_str() == h.by).min_by(|a, b| a.pos.distance(p.pos).total_cmp(&b.pos.distance(p.pos))).map(|e| e.id).unwrap_or(EntityId::NONE); }
        let look = |h: f32, n: f32| { let q = p.pos + ws_sim::entity::dir_of(h) * n; w.stand_y(q.x.floor() as i32, q.z.floor() as i32).map(|y| y as f32 - p.pos.y) };
        let cliff = |h: f32| [1.0f32, 2.0, 3.0].iter().any(|n| look(h, *n).is_none_or(|dy| dy < -3.5));
        if let Some(h) = hits.last() && h.tick == t && h.by.is_empty() { self.head += 2.6; self.turn_at = t + 40; }
        let foe = w.ents.get(self.foe).filter(|e| e.alive && e.pos.distance(p.pos) < 24.0).map(|e| e.center());
        let mut mv = MoveInput::default();
        if self.stand { out.push(Command::Move(MoveInput { yaw: p.yaw, ..mv })); return; }
        if let Some(c) = foe {
            let d = c - p.eye_pos(); let hp = p.hp * 100 / p.hp_max; let away = hp < 55; let to = if away { -d } else { d };
            let to = match self.pen { Some(c) if away && (p.pos - c).with_y(0.0).length() > 20.0 => Vec3::new(-(p.pos - c).z, 0.0, (p.pos - c).x) - (p.pos - c).with_y(0.0) * 0.5, _ => to };
            mv.yaw = ws_sim::entity::yaw_of(to);
            if away { for i in 0..8 { let a = mv.yaw + [0.0, 0.5, -0.5, 1.0, -1.0, 1.6, -1.6, 2.4][i]; if !cliff(a) { mv.yaw = a; break; } } } else if cliff(mv.yaw) && d.length() > 2.2 { mv.dir = [0.0, 0.0]; self.foe = EntityId::NONE; }
            if !away { mv.pitch = (d.y / d.length().max(0.1)).asin(); }
            mv.dir = [0.0, if away || d.length() > 2.2 { 1.0 } else { 0.0 }]; mv.sprint = away; mv.jump = (t % 12 < 3 && away) || p.in_water; out.push(Command::Move(mv));
            // a person takes a third of a second and misses some
            if !away && t - self.hurt_at > 7 && t.is_multiple_of(14) && self.rng.below(10) < 7 { out.push(Command::Attack); }
            return;
        }
        if t > self.turn_at { self.turn_at = t + 60 + self.rng.below(200) as u64; self.head += self.rng.frange(-1.3, 1.3); }
        // a person does not walk off a cliff or into deep water on purpose, most of the time
        let bad = cliff(self.head) || [1.5f32, 3.0].iter().any(|n| { let q = p.pos + ws_sim::entity::dir_of(self.head) * *n - Vec3::Y * 0.6; w.reg.bprops(w.block(BlockPos::from_vec(q))).has(Prop::Fluid) });
        if bad { self.head += 0.7; }
        if let Some(c) = self.pen && (p.pos - c).with_y(0.0).length() > 16.0 { self.head = ws_sim::entity::yaw_of(c - p.pos); }
        mv.yaw = self.head; let night = w.time.is_night();
        mv.dir = [0.0, if night && self.sense && self.hut.is_some() { 0.0 } else if t % 400 < 260 { 1.0 } else { 0.0 }]; mv.jump = p.in_water || look(self.head, 1.0).is_some_and(|dy| dy > 0.3 && dy < 1.5); if cliff(self.head) { mv.dir = [0.0, 0.0]; } out.push(Command::Move(mv));
    }
}
/// What a beginner has got together by then: not simulated block by block. A meal, a club after five minutes, torches before dark; a hut of dirt.
fn belongings(w: &mut World, b: &mut Beginner, start: u64) {
    if w.player.dead { return; } let t = w.tick - start; let reg = w.reg.clone();
    if w.player.food < 45_000 && t.is_multiple_of(200) { w.player.food = 80_000; }
    if t == 5 * 60 * S { let k = Sym::new("torch"); if reg.exists(Thing::block(k)) { w.inv.add(&reg, ItemStack::new(Thing::block(k), 6)); } }
    if !b.sense { return; }
    let night = w.time.is_night();
    if night && b.hut.is_none() && w.player.on_ground && b.foe.is_none() {
        let c = BlockPos::from_vec(w.player.pos); let dirt = reg.block_id(Sym::new("loam")); let torch = reg.block_id(Sym::new("torch"));
        w.player.pos = c.center() - Vec3::Y * 0.49; w.player.prev = w.player.pos;
        for dy in 0..3 { for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] { if dy == 0 && (dx, dz) == (1, 0) { continue; } if dy < 2 || dx == 0 || dz == 0 { w.set_cell(c.offset(dx, dy, dz), Cell::new(dirt)); } } }
        w.set_cell(c.offset(1, 0, 0), Cell::new(torch)); w.set_cell(c.offset(2, 0, 0), Cell::new(dirt)); w.set_cell(c.offset(0, 2, 0), Cell::new(dirt));
        b.hut = Some(c);
    }
    if !night && let Some(c) = b.hut.take() { for dy in 0..3 { for (dx, dz) in [(1, 0), (2, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1), (0, 0)] { w.set_cell(c.offset(dx, dy, dz), Cell::AIR); } } }
}
fn clock(t: u64) -> String { format!("{}:{:02}", t / 1200, t / 20 % 60) }

fn life(seed: u64, sense: bool, days: u64) -> (Watch, World) {
    let mut w = world(seed); let mut b = Beginner::new(seed + sense as u64 * 1000, sense); let mut k = Watch::default(); let start = w.tick; let mut c = Vec::new();
    for _ in 0..days * 24_000 { settle(&mut w); belongings(&mut w, &mut b, start); b.act(&w, &k.hits, &mut c); w.advance(&c); k.look(&mut w); }
    (k, w)
}
#[test] #[ignore] fn lives() {
    let n: u64 = std::env::var("LIVES").ok().and_then(|v| v.parse().ok()).unwrap_or(8); let days: u64 = std::env::var("DAYS").ok().and_then(|v| v.parse().ok()).unwrap_or(3);
    for sense in [false, true] {
        println!("\n==== {} beginners, {days} days, {}", n, if sense { "a hut and a torch at night" } else { "clueless: walks about all night with nothing" });
        let hs: Vec<_> = (0..n).map(|s| std::thread::spawn(move || (s, life(s, sense, days).0))).collect();
        let (mut firsts, mut by, mut night1) = (Vec::new(), BTreeMap::<String, u32>::new(), 0); let mut early = 0; let mut dead = 0;
        for h in hs { let (s, k) = h.join().unwrap(); firsts.push(k.deaths.first().map(|d| d.tick)); dead += k.deaths.len();
            if k.deaths.iter().any(|d| d.tick < 12_000) { early += 1; } if k.deaths.iter().any(|d| (12_000..24_000).contains(&d.tick)) { night1 += 1; }
            let unwarned = k.hits.iter().filter(|h| h.first && !h.by.is_empty() && h.warn.is_none_or(|x| x < 20)).count();
            println!("life {s}: {} deaths, {} first bites, {unwarned} with under a second of warning", k.deaths.len(), k.hits.iter().filter(|h| h.first && !h.by.is_empty()).count());
            for h in k.hits.iter().filter(|h| h.first && !h.by.is_empty() && h.warn.is_none_or(|x| x < 20)) { println!("      short: {} {} warned {:?}", clock(h.tick), h.by, h.warn); }
            for d in &k.deaths { *by.entry(if d.by.is_empty() { format!("{:?}", d.kind) } else { d.by.clone() }).or_default() += 1; println!("    {:>6} {:<14} {:?} warned {:?} took {:.1}s | {}", clock(d.tick), d.by, d.kind, d.warn, d.took as f32 / 20.0, d.line); } }
        println!("{dead} deaths; first day {early} of {n}, first night {night1} of {n}; by {by:?}\nfirst deaths {:?}", firsts.iter().map(|f| f.map(clock).unwrap_or("none".into())).collect::<Vec<_>>());
    }
}

/// One of a kind, `d` metres away, at night in the open. Returns (warning, first bite, death) in ticks from its appearance.
fn meet(species: &str, n: u32, elite: Option<&str>, mode: u8, seed: u64) -> (Option<u64>, Option<u64>, Option<u64>, u32) {
    let s = WorldSettings { seed: 9100 + seed, classic_valley: false, creature_pct: 0, villager_count: 0, director: DirectorKind::Silent, weather: WeatherMode::Off, ai_enabled: false, ..Default::default() };
    let mut w = World::new(s, &PlayerProfile { kit: 1, ..Default::default() }); settle(&mut w); w.advance(&[Command::SetTime(16_000)]); ws_sim::time::set_clock(&mut w, 16_000);
    // a flat stone floor under the sky so that nothing but the meeting counts
    let c = BlockPos::new(0, 150, 0); let stone = w.reg.block_id(Sym::new("stone")); for x in -30..=30 { for z in -30..=30 { w.set_cell(c.offset(x, -1, z), Cell::new(stone)); } } for _ in 0..40 { settle(&mut w); w.player.pos = c.center() - Vec3::Y * 0.5; w.player.vel = Vec3::ZERO; w.advance(&[]); w.render.clear(); }
    let a = seed as f32 * 1.3; for i in 0..n { let q = c.center() + Vec3::new((a + i as f32 * 0.3).cos() * 15.0, -0.4, (a + i as f32 * 0.3).sin() * 15.0); let Some(id) = spawn::spawn_creature(&mut w, Sym::new(species), q) else { return (None, None, None, 0) }; if let Some(e) = elite { ws_sim::moves::make_elite(&mut w, id, Sym::new(e)); } }
    let mut b = Beginner::new(seed, false); b.stand = mode == 0; b.pen = Some(c.center()); let mut k = Watch::default(); let mut o = Vec::new(); let t0 = w.tick; w.player.hp = w.player.hp_max;
    for _ in 0..60 * S { settle(&mut w); b.act(&w, &k.hits, &mut o); if mode == 0 { w.player.food = 90_000; } w.advance(&o); k.look(&mut w); if !k.deaths.is_empty() { break; } }
    let warn = k.hits.iter().find(|h| !h.by.is_empty()).and_then(|h| h.warn); let bite = k.hits.iter().find(|h| !h.by.is_empty()).map(|h| h.tick - t0);
    (warn, bite, k.deaths.first().map(|d| d.tick - t0), k.hits.iter().map(|h| h.amount as u32).max().unwrap_or(0))
}
fn meetings() -> Vec<(String, String, u32, Option<String>)> {
    let reg = &ws_content::content().registry; let mut v: Vec<(String, String, u32, Option<String>)> = Vec::new();
    v.push(("wolf".into(), "wolf".into(), 1, None)); v.push(("three wolves".into(), "wolf".into(), 3, None));
    for d in &reg.species { if d.key.as_str() != "wolf" && d.damage > 0 && !d.habitat.in_water && !d.tags.iter().any(|t| matches!(t.as_str(), "giant" | "story")) && (d.tags.iter().any(|t| matches!(t.as_str(), "horror" | "dark")) || d.props.get(Prop::Aggressive) >= 50) { v.push((d.key.to_string(), d.key.to_string(), 1, None)); } }
    for e in &ws_sim::moves::lib().elites { v.push((format!("elite {}", e.key), "gloomstalker".into(), 1, Some(e.key.to_string()))); }
    v
}
/// Every kind that means harm, alone against somebody who only stands there: first notice, first bite, death.
#[test] #[ignore] fn first_meetings() {
    let hs: Vec<_> = meetings().into_iter().map(|(name, sp, n, el)| std::thread::spawn(move || { let r: Vec<Vec<_>> = [0u8, 1].iter().map(|m| (0..4).map(|s| meet(&sp, n, el.as_deref(), *m, s)).collect()).collect(); (name, r) })).collect();
    let sec = |v: Vec<Option<u64>>| { let mut x: Vec<u64> = v.iter().flatten().copied().collect(); x.sort(); if x.is_empty() { "    -".into() } else { format!("{:>5.1}", x[x.len() / 2] as f32 / 20.0) } };
    println!("{:<22} | stands: least warning, bite, death | fights/runs: bite, death, died of 4 | worst blow", "");
    for h in hs { let (name, r) = h.join().unwrap(); let lw = r.iter().flatten().filter(|x| x.1.is_some()).map(|x| x.0.unwrap_or(0)).min();
        println!("{name:<22} | {:>5} {} {} | {} {} {} | {}", lw.map(|x| format!("{:.1}", x as f32 / 20.0)).unwrap_or("-".into()), sec(r[0].iter().map(|x| x.1).collect()), sec(r[0].iter().map(|x| x.2).collect()), sec(r[1].iter().map(|x| x.1).collect()), sec(r[1].iter().map(|x| x.2).collect()), r[1].iter().filter(|x| x.2.is_some()).count(), r.iter().flatten().map(|x| x.3).max().unwrap_or(0)); }
}

/// The first cave: let down into the nearest one, torch in hand or not, for five minutes on the first day.
#[test] #[ignore] fn first_caves() {
    for torch in [false, true] {
        let hs: Vec<_> = (0..12u64).map(|seed| std::thread::spawn(move || {
            let mut w = world(seed); let mut found = None; let o = BlockPos::from_vec(w.player.pos);
            'a: for r in 1..12i32 { for i in -r..=r { for j in -r..=r { if i.abs().max(j.abs()) != r { continue; } let (x, z) = (o.x + i * 7, o.z + j * 7); let Some(top) = w.stand_y(x, z) else { continue };
                for y in (30..top - 12).rev() { let q = BlockPos::new(x, y, z); if !w.solid(q) && !w.solid(q.up()) && w.solid(q.down()) && !w.reg.bprops(w.block(q)).has(Prop::Fluid) && (-3..=3).filter(|d| !w.solid(q.offset(*d, 0, 0)) && !w.solid(q.offset(0, 0, *d))).count() >= 5 { found = Some(q); break 'a; } } } } }
            let Some(q) = found else { return (seed, None, Watch::default()) };
            w.player.pos = q.center() - Vec3::Y * 0.49; w.player.prev = w.player.pos; w.player.vel = Vec3::ZERO;
            let reg = w.reg.clone(); if torch { w.inv.add(&reg, ItemStack::new(Thing::block(Sym::new("torch")), 1)); let i = w.inv.slots.iter().position(|s| !s.is_empty()).unwrap_or(0); w.player.selected = i as u8; }
            let mut b = Beginner::new(seed, false); let mut k = Watch::default(); let mut o = Vec::new(); let t0 = w.tick;
            for _ in 0..300 * S { settle(&mut w); if w.player.food < 45_000 { w.player.food = 80_000; } b.act(&w, &k.hits, &mut o);
                // underground the floor is what counts, not the hill above
                if b.foe.is_none() && !w.player.dead { let p = w.player.pos; let f = ws_sim::entity::dir_of(b.head); let a = BlockPos::from_vec(p + f * 0.8 + Vec3::Y * 0.1); let mut mv = MoveInput { yaw: b.head, dir: [0.0, 0.9], ..Default::default() };
                    if w.solid(a.up()) || (w.solid(a) && w.solid(a.offset(0, 2, 0))) { b.head += 0.9; } else if w.solid(a) { mv.jump = true; } else if (1..=4).all(|d| !w.solid(a.offset(0, -d, 0))) { b.head += 1.3; mv.dir = [0.0, 0.0]; } if w.player.in_water { mv.jump = true; } o.clear(); o.push(Command::Move(mv)); }
                w.advance(&o); k.look(&mut w); if !k.deaths.is_empty() { break; } }
            for d in &mut k.deaths { d.tick -= t0; } (seed, Some(q), k)
        })).collect();
        println!("\n==== twelve first caves, {}", if torch { "torch in hand" } else { "in the dark" }); let mut dead = 0; let mut n = 0;
        for h in hs { let (seed, q, k) = h.join().unwrap(); let Some(q) = q else { println!("cave {seed}: none near"); continue }; n += 1; let first: Vec<String> = k.hits.iter().filter(|h| h.first).map(|h| format!("{}{}", if h.by.is_empty() { format!("{:?}", h.kind) } else { h.by.clone() }, h.warn.map(|x| format!(" after {:.1}s", x as f32 / 20.0)).unwrap_or_default())).collect();
            dead += k.deaths.len(); println!("cave {seed} at y {}: {} | {}", q.y, first.join(", "), k.deaths.iter().map(|d| format!("died {} | {}", clock(d.tick), d.line)).collect::<String>()); }
        println!("{dead} of {n} died");
    }
}

/// Whatever is called a horror, and any elite, can be noticed a second and a half before it first hurts.
#[test] fn horrors_give_warning() {
    let hs: Vec<_> = meetings().into_iter().filter(|m| m.3.is_some() || ws_content::content().registry.species(Sym::new(&m.1)).is_some_and(|d| d.tags.iter().any(|t| t.as_str() == "horror"))).map(|(name, sp, n, el)| std::thread::spawn(move || (name, (0..2).map(|s| meet(&sp, n, el.as_deref(), 1, s)).collect::<Vec<_>>()))).collect();
    let mut bad = Vec::new(); let mut bitten = 0;
    for h in hs { let (name, r) = h.join().unwrap(); for x in r { if x.1.is_some() { bitten += 1; if x.0.is_none_or(|w| w < 30) { bad.push(format!("{name}: {:?} ticks", x.0)); } } } }
    assert!(bitten >= 20, "only {bitten} meetings came to a bite"); assert!(bad.is_empty(), "without warning: {bad:?}");
}
/// The page always says what it was.
#[test] fn every_death_is_explained() {
    for (kind, by) in [(DamageKind::Fall, false), (DamageKind::Drown, false), (DamageKind::Hunger, false), (DamageKind::Fire, false), (DamageKind::Cold, false), (DamageKind::Shock, false), (DamageKind::Magic, false), (DamageKind::Blunt, true), (DamageKind::Pierce, true)] {
        let mut w = world(0); let c = w.player.pos; let who = if by { spawn::spawn_creature(&mut w, Sym::new("gloamer"), c + Vec3::X * 2.0).unwrap_or(EntityId::NONE) } else { EntityId::NONE };
        w.player.hp = 1000; w.hurt(EntityId::PLAYER, 200, kind, who); assert!(w.player.dead, "{kind:?}");
        let e = w.law.history.last().expect("a page"); assert!(e.kind == EntryKind::Death && e.cause.actor_id == EntityId::PLAYER && e.cause.line.len() > 20 && e.cause.line.len() < 160, "{e:?}"); println!("{kind:?}: {}", e.cause.line);
        if by { assert!(e.cause.line.contains("gloamer"), "{}", e.cause.line); }
    }
}
