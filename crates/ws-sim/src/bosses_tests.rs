//! Tests of the boss fights, the horrors, the folk and the Nemesis, all headless on real content.
use super::*;

const ALL: [Difficulty; 4] = [Difficulty::Gentle, Difficulty::Fair, Difficulty::Hard, Difficulty::Brutal];
fn par<T: Send>(jobs: Vec<(Sym, Difficulty, Aim)>, f: impl Fn(Sym, Difficulty, Aim) -> T + Sync) -> Vec<T> {
    let n = 6; let next = std::sync::atomic::AtomicUsize::new(0); let out: Vec<std::sync::Mutex<Option<T>>> = jobs.iter().map(|_| std::sync::Mutex::new(None)).collect();
    std::thread::scope(|s| { for _ in 0..n { s.spawn(|| loop { let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed); let Some(j) = jobs.get(i) else { break }; *out[i].lock().unwrap() = Some(f(j.0, j.1, j.2)); }); } });
    out.into_iter().map(|m| m.into_inner().unwrap().unwrap()).collect()
}
fn line(d: Difficulty, a: Aim, r: &Report) -> String { format!("{:<12} {:<7} {:<6} {:<7} {:>4}s  hurt {:>4} (worst {:>3})  deaths {}  salves {}  tricks {:>2}  phase {}  landed {:>3} dodged {:>3} staggers {:>2}  moves {}", r.boss.as_str(), format!("{d:?}"), format!("{a:?}"), format!("{:?}", r.end), r.ticks / 20, r.taken, r.worst_hit, r.deaths, r.salves, r.tricks, r.phase + 1, r.landed, r.dodged, r.staggers, r.used.len()) }

/// The tuning table: every boss at every difficulty, plain and with its trick. Run with
/// `scripts/cargo-lock.sh test --release -p ws-sim --lib bosses_report -- --ignored --nocapture` (BOSS=<key> for one).
#[test] #[ignore] fn bosses_report() {
    let only = std::env::var("BOSS").unwrap_or_default();
    let keys: Vec<Sym> = lib().bosses.iter().map(|b| b.key).filter(|k| only.is_empty() || k.as_str() == only).collect();
    let mut jobs = Vec::new(); for k in &keys { for d in ALL { jobs.push((*k, d, Aim::Trick)); } jobs.push((*k, Difficulty::Fair, Aim::Fight)); jobs.push((*k, Difficulty::Fair, Aim::Peace)); }
    let rs = par(jobs.clone(), |k, d, a| run(k, d, a, Skill::default(), 9600).unwrap());
    for (j, r) in jobs.iter().zip(&rs) { println!("{}", line(j.1, j.2, r)); }
}

/// Every boss: ends by the blade at Fair and at Brutal, shows its phases and its moves, and can be ended without a blow.
#[test] fn every_boss_can_be_fought_and_can_be_spared() {
    let mut jobs = Vec::new(); for b in &lib().bosses { for (d, a) in [(Difficulty::Gentle, Aim::Trick), (Difficulty::Fair, Aim::Trick), (Difficulty::Brutal, Aim::Trick), (Difficulty::Fair, Aim::Peace)] { jobs.push((b.key, d, a)); } }
    let rs = par(jobs.clone(), |k, d, a| run(k, d, a, Skill::default(), 9600).unwrap());
    let mut bad = Vec::new();
    for ((_, d, a), r) in jobs.iter().zip(&rs) {
        let l = line(*d, *a, r); println!("{l}");
        let ok = match a {
            Aim::Peace => r.end == End::Spared && r.deaths == 0,
            _ => r.end == End::Felled && r.tricks >= 1 && r.phase == 2 && r.used.len() >= if *d == Difficulty::Gentle { 4 } else { 5 } && (45..=300).contains(&(r.ticks / 20)) && r.deaths <= match d { Difficulty::Gentle => 0, Difficulty::Fair => 1, _ => 4 },
        };
        if !ok { bad.push(l); }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The data itself: nothing unknown, three phases, enough moves, tells and rests a person can use, a trick the arena can work, words for everything.
#[test] fn boss_content_is_whole() {
    let l = lib(); assert!(l.errors.is_empty(), "{}", l.errors.join("\n"));
    assert_eq!(l.bosses.iter().filter(|b| !b.story).count(), 14); assert_eq!(l.bosses.iter().filter(|b| b.story).count(), 6);
    let reg = &ws_content::content().registry; let mut e: Vec<String> = Vec::new();
    for b in &l.bosses {
        let k = b.key; let mut need = |ok: bool, what: String| if !ok { e.push(format!("{k}: {what}")); };
        need(reg.species_ix.contains_key(&b.species_key()), "no body".into()); need(reg.structure(b.place_key()).is_some(), "no arena".into());
        let mut all: Vec<Sym> = b.phases.iter().flat_map(|p| p.moves.iter().copied()).collect(); all.sort_unstable(); all.dedup();
        need((6..=10).contains(&all.len()), format!("{} moves", all.len()));
        for p in &b.phases { need(p.moves.len() >= 3 && !p.title.is_empty() && !p.arena.is_empty(), "thin phase".into()); for op in &p.arena { check_op(reg, op, &mut need); } }
        for op in b.finish.ops.iter().chain(&b.peace.ops) { check_op(reg, op, &mut need); }
        for m in &all { let d = l.get(*m).unwrap(); need((10..=24).contains(&d.tell), format!("{m} tell {}", d.tell)); let harmless = matches!(d.kind, MoveKind::Shield | MoveKind::Blink | MoveKind::Enrage); need(harmless || d.rest >= 18, format!("{m} rest {}", d.rest)); if d.what.is_some() { need(reg.species_ix.contains_key(&d.what) || reg.block_ix.contains_key(&d.what), format!("{m} what {}", d.what)); } }
        need(b.trick.when.iter().any(|s| arena_offers(reg, b, s)), "its arena cannot work its trick".into());
        for s in [&b.name, &b.epithet, &b.trick.hint, &b.trick.clue, &b.peace.title, &b.peace.line, &b.peace.hint, &b.finish.cue, &b.finish.title, &b.finish.line] { need(!s.is_empty(), "missing words".into()); }
        need(b.finish.ops.len() >= 3 && !b.peace.gift.is_empty() && b.music.is_some(), "finish, gift or music missing".into());
        for (t, _) in &b.peace.gift { need(reg.exists(*t), format!("gift {}", t.key)); }
        for s in b.trick.when.iter().chain(&b.peace.when) { match s { Sense::ItemKeyNear { item, .. } | Sense::HeldKey { item, .. } => need(reg.item_ix.contains_key(item), format!("item {item}")), Sense::BlockNear { block, .. } | Sense::Under { block } => need(reg.block_ix.contains_key(block), format!("block {block}")), _ => {} } }
    }
    assert!(e.is_empty(), "{}", e.join("\n"));
}
fn check_op(reg: &Registry, op: &bosses::ArenaOp, need: &mut impl FnMut(bool, String)) {
    use bosses::ArenaOp::*;
    match op { Ring { block, .. } | Pillars { block, .. } | Scatter { block, .. } => need(reg.block_ix.contains_key(block), format!("block {block}")), Summon { species, .. } => need(reg.species_ix.contains_key(species), format!("species {species}")), Drop { item, .. } => need(reg.exists(*item), format!("drop {}", item.key)), _ => {} }
}

/// Same inputs, same fight.
#[test] fn a_boss_fight_is_deterministic() {
    let go = || { let r = run(sym!("shardmother"), Difficulty::Fair, Aim::Trick, Skill::default(), 3000).unwrap(); (r.ticks, r.taken, r.landed, r.dodged, r.used) };
    assert_eq!(go(), go());
}

/// In the real country: walk up to an arena and its boss is standing in it, on the arena floor, and the fight opens with its name.
#[test] fn bosses_stand_in_their_arenas_in_the_real_world() {
    let s = WorldSettings { villager_count: 0, creature_pct: 0, director: DirectorKind::Silent, ai_enabled: false, ..Default::default() };
    let mut w = World::new(s, &PlayerProfile::default()); let settle = |w: &mut World| { while !w.ready() { w.pump_sync(); } };
    settle(&mut w); w.advance(&[]);
    let mut missing = Vec::new();
    for b in &lib().bosses {
        let Some(p) = w.generator.story_place(b.place_key()) else { missing.push(format!("{}: no place", b.key)); continue };
        let pm = match b.hours { bosses::Hours::Night => 640u32, _ => 200 }; let (half, nh) = (w.time.day_half, w.time.night_half);
        crate::time::set_clock(&mut w, if pm < 500 { pm * half / 500 } else { half + (pm - 500) * nh / 500 });
        let at = p.center() + Vec3::new(9.0, 1.0, 0.0);
        settle(&mut w); w.advance(&[Command::Teleport { x: at.x, y: at.y + 1.0, z: at.z }]);
        let mut found = None;
        for _ in 0..260 { settle(&mut w); w.player.hp = w.player.hp_max; w.advance(&[]); if let Some(f) = w.moves.bosses.fights.iter().find(|f| f.key == b.key) { found = Some((f.who, f.r)); break; } }
        match found { Some((who, r)) => { let e = w.ents.get(who).unwrap(); let dy = (e.pos.y - p.y as f32).abs(); println!("{:<12} at {:?} radius {r} dy {dy:.1}", b.key.as_str(), p); if dy > 6.0 { missing.push(format!("{}: dy {dy}", b.key)); } } None => missing.push(format!("{}: nobody home at {:?} placed {:?}", b.key, p, w.moves.bosses.placed)) }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

// ---------------------------------------------------------------- strangers and companies

fn meadow(night: bool) -> World {
    let mut reg = ws_content::content().registry.clone(); reg.rebuild(&[]);
    let mut w = pocket::pocket(&Arc::new(reg), &[]); w.pocket = false;
    if night { let t = w.time.day_half + w.time.night_half / 3; crate::time::set_clock(&mut w, t); }
    w
}
fn kit(w: &mut World) { w.inv.slots[0] = stack("blade", "bellmetal", 1); w.inv.touch(); w.player.selected = 0; w.player.hp = w.player.hp_max; }
fn face(w: &World, to: Vec3) -> (f32, f32) { yaw_to(w.player.eye_pos(), to) }
fn file_species(names: &[&str]) -> Vec<Sym> { let mut v = Vec::new(); let mut e = Vec::new(); for (d, f, t) in ws_content::FILES { if *d == "creatures" && names.contains(f) { match ws_content::parse_list::<SpeciesDef>(t) { Ok(l) => v.extend(l.into_iter().map(|d| d.key)), Err(x) => e.push(x) } } } assert!(e.is_empty(), "{e:?}"); v }

/// Each of them: appears, does something of its own, fights when struck (or runs), and can be ended.
#[test] fn strangers_and_companies_spawn_act_and_die() {
    let keys = file_species(&["horrors", "folk"]); assert!(keys.len() >= 54, "{}", keys.len());
    let jobs = keys.iter().map(|k| (*k, Difficulty::Fair, Aim::Fight)).collect();
    let rs = par(jobs, |k, _, _| {
        let reg = &ws_content::content().registry; let d = reg.species(k).unwrap().clone();
        let mut w = meadow(d.props.get(Prop::Nocturnal) >= 50); kit(&mut w);
        if d.habitat.in_water { let id = w.reg.block_id(sym!("water")); for x in 8..24 { for z in 8..24 { for y in 61..=63 { w.set_cell(BlockPos::new(x, y, z), Cell::new(id)); } } } }
        let home = Vec3::new(16.5, if d.habitat.in_water { 62.5 } else { 64.0 }, 16.5);
        let Some(id) = spawn::spawn_creature(&mut w, k, home) else { return Err(format!("{k}: did not spawn")) };
        w.ents.get_mut(id).unwrap().persist = true;
        w.player.pos = home + Vec3::new(6.0, 0.0, 0.0); w.player.pos.y = 64.0; w.player.prev = w.player.pos;
        // forty seconds of company: walk about now and then so that listeners hear something
        let (mut acts, mut seen_state, mut moved) = (0u32, false, 0.0f32); let mut last = home;
        for t in 0..800 {
            w.player.hp = w.player.hp_max; let to = w.ents.get(id).map(|e| e.center()).unwrap_or(home); let (yaw, pitch) = face(&w, to);
            // and once in a while right up to it: some only mind the one who comes close
            if t % 200 == 199 && t > 300 { w.player.pos = Vec3::new(to.x + 1.0, 64.0, to.z); w.player.prev = w.player.pos; }
            // look away half the time: some of them wait for that
            let away = (t / 60) % 2 == 1; w.step(&[Command::Move(MoveInput { dir: if t % 160 < 50 { [0.4, 0.3] } else { [0.0, 0.0] }, yaw: if away { yaw + 3.1 } else { yaw }, pitch, ..Default::default() })]);
            if let Some(m) = w.moves.mover(id) && m.cur.is_some() { acts += 1; }
            if let Some(e) = w.ents.get(id) { moved += hdist(e.pos, last).min(1.0); last = e.pos; if !matches!(e.brain.state, State::Idle | State::Sleep) { seen_state = true; } }
        }
        // then a fight, if it is still about
        let (mut struck, mut fought) = (0, acts > 0); let gone = w.ents.get(id).is_none();
        if !gone {
            for t in 0..2400 {
                w.player.hp = w.player.hp_max; let Some(e) = w.ents.get(id) else { break }; if e.brain.state == State::Dead { break; }
                if struck > 0 && (w.moves.mover(id).is_some_and(|m| m.cur.is_some()) || !matches!(e.brain.state, State::Idle | State::Sleep)) { fought = true; }
                let _ = t; if w.tick.is_multiple_of(12) { w.hurt(id, 8, DamageKind::Pierce, EntityId::PLAYER); struck += 1; } w.step(&[]);
            }
            if w.ents.get(id).is_some_and(|e| e.brain.state != State::Dead) { return Err(format!("{k}: would not die ({struck} blows, hp {})", w.ents.get(id).unwrap().hp)); }
        }
        let meek = matches!(k.as_str(), "canary" | "toll_leech"); // three blows end them before they can answer
        if !gone && !fought && !meek { return Err(format!("{k}: never made a move of its own")); }
        if !gone && acts == 0 && !seen_state && moved < 0.5 && d.props.get(Prop::Speed) > 0 { return Err(format!("{k}: stood there for forty seconds")); }
        Ok(format!("{:<16} acts {acts:>3} moved {moved:>5.1} m, {}", k.as_str(), if gone { "left by its own rule".to_string() } else { format!("down after {struck} blows") }))
    });
    let mut bad = Vec::new(); for r in rs { match r { Ok(s) => println!("{s}"), Err(s) => bad.push(s) } }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The rule everybody will tell their friends about: it cannot move while you look, and it is closer when you look away.
#[test] fn a_tallwait_only_moves_unseen() {
    let mut w = meadow(true); kit(&mut w);
    let id = spawn::spawn_creature(&mut w, sym!("tallwait"), Vec3::new(16.5, 64.0, 16.5)).unwrap(); w.ents.get_mut(id).unwrap().persist = true;
    w.player.pos = Vec3::new(30.5, 64.0, 16.5); w.player.prev = w.player.pos;
    let watch = |w: &mut World, look: bool, n: u32| { let from = w.ents.get(id).unwrap().pos; for _ in 0..n { w.player.hp = w.player.hp_max; let (y, p) = face(w, w.ents.get(id).unwrap().center()); w.step(&[Command::Move(MoveInput { yaw: if look { y } else { y + 3.1 }, pitch: if look { p } else { 0.0 }, ..Default::default() })]); } hdist(w.ents.get(id).unwrap().pos, from) };
    watch(&mut w, false, 20);
    let seen = { watch(&mut w, true, 5); watch(&mut w, true, 60) }; let unseen = watch(&mut w, false, 30);
    println!("looked at: {seen:.2} m in 3 s; unwatched: {unseen:.2} m in 1.5 s");
    assert!(seen < 0.1, "moved while watched: {seen}"); assert!(unseen > 2.0, "stood still unwatched: {unseen}");
}

/// A company is its roles: the captain brings it, the leech mends, the drum hurries, pay stands it down and his fall breaks it.
#[test] fn the_toll_company_works_together() {
    let count = |w: &World| w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Creature && e.species.as_str().starts_with("toll_") && e.brain.state != State::Dead).count();
    let find = |w: &World, k: &str| w.ents.list.iter().find(|e| e.alive && e.species.as_str() == k).map(|e| e.id).unwrap();
    let begin = || { let mut w = meadow(false); kit(&mut w); w.player.pos = Vec3::new(24.5, 64.0, 16.5); w.player.prev = w.player.pos; let c = spawn::spawn_creature(&mut w, sym!("toll_captain"), Vec3::new(16.5, 64.0, 16.5)).unwrap(); w.ents.get_mut(c).unwrap().persist = true; for _ in 0..40 { w.step(&[]); } (w, c) };
    // the captain is not alone
    let (mut w, cap) = begin(); assert!(count(&w) >= 6, "company of {}", count(&w));
    // the leech mends a hurt warden
    let warden = find(&w, "toll_warden"); let leech = find(&w, "toll_leech"); { let p = w.ents.get(leech).unwrap().pos; let e = w.ents.get_mut(warden).unwrap(); e.hp = 20; e.pos = p + Vec3::new(1.5, 0.0, 0.0); }
    for _ in 0..200 { w.player.hp = w.player.hp_max; w.step(&[]); } let hp = w.ents.get(warden).map(|e| e.hp).unwrap_or(0); println!("warden 20 -> {hp}"); assert!(hp > 28, "nobody mended the warden: {hp}");
    // unpaid, it comes to blows
    let mut hurt = false; for _ in 0..900 { let (y, p) = face(&w, w.ents.get(cap).map(|e| e.center()).unwrap_or_default()); w.step(&[Command::Move(MoveInput { yaw: y, pitch: p, ..Default::default() })]); if w.player.hp < w.player.hp_max { hurt = true; } w.player.hp = w.player.hp_max; } assert!(hurt, "they never charged");
    // the captain falls: the rest run
    let (mut w, cap) = begin(); combat_kill(&mut w, cap); for _ in 0..30 { w.step(&[]); } let running = w.ents.list.iter().filter(|e| e.species.as_str().starts_with("toll_") && e.brain.state == State::Flee).count(); println!("{running} running"); assert!(running >= 2, "{running} ran");
    // paid, they stand down
    let (mut w, cap) = begin(); let at = w.ents.get(cap).unwrap().pos; w.drop_item(at + Vec3::new(1.0, 0.5, 0.0), ItemStack::new(Thing::item(sym!("harrow")), 1), Vec3::ZERO);
    for _ in 0..200 { w.step(&[]); } w.player.hp = w.player.hp_max; let mut lost = 0; for _ in 0..900 { w.step(&[]); lost += w.player.hp_max - w.player.hp; w.player.hp = w.player.hp_max; } assert_eq!(lost, 0, "they took the toll and charged anyway");
}
fn combat_kill(w: &mut World, id: EntityId) { crate::combat::kill(w, id, EntityId::PLAYER); }

/// Every weapon family has its three blows, and swinging one tells the renderer about it.
#[test] fn weapons_have_strings_and_swings_show() {
    let l = lib(); for k in ["fist", "blade", "dagger", "spear", "maul", "axe", "tool", "staff", "scythe"] { let s = l.strings.iter().find(|s| s.key.as_str() == k).unwrap_or_else(|| panic!("no string for {k}")); assert_eq!(s.steps.len(), 3); assert!(s.steps[2].dmg > s.steps[0].dmg); }
    let mut w = meadow(false); kit(&mut w); w.player.pos = Vec3::new(18.3, 64.0, 16.5); w.player.prev = w.player.pos;
    let id = spawn::spawn_creature(&mut w, sym!("doorwarden"), Vec3::new(16.5, 64.0, 16.5)).unwrap();
    let (mut slashes, mut impacts) = (Vec::new(), 0);
    for _ in 0..200 { w.player.hp = w.player.hp_max; let Some(e) = w.ents.get(id) else { break }; let (y, p) = face(&w, e.center()); let far = hdist(e.pos, w.player.pos) > 2.4; let ready = w.player.attack_cd == 0; w.step(&[Command::Move(MoveInput { yaw: y, pitch: p, dir: if far { [0.0, 1.0] } else { [0.0, 0.0] }, ..Default::default() }), Command::Dig(ready)]); for r in w.render.drain(..) { match r { RenderEvent::Slash { step, .. } => slashes.push(step), RenderEvent::Impact { by: EntityId::PLAYER, .. } => impacts += 1, _ => {} } } }
    println!("slashes {slashes:?}, impacts {impacts}"); assert!(slashes.len() >= 6 && impacts >= 6 && slashes.contains(&2), "{slashes:?} {impacts}");
}

// ---------------------------------------------------------------- the Nemesis

/// Killed twice by the same wolf: it takes a name, remembers across deaths and a save, grows, learns what you lean on, hunts, and can be ended.
#[test] fn the_nemesis_remembers_across_deaths() {
    let mut w = meadow(false); kit(&mut w); w.player.spawn = Vec3::new(40.5, 64.0, 40.5);
    let id = spawn::spawn_creature(&mut w, sym!("wolf"), Vec3::new(16.5, 64.0, 16.5)).unwrap();
    let die = |w: &mut World, by: EntityId| { w.player.invuln = 0; w.hurt(EntityId::PLAYER, 900, DamageKind::Pierce, by); assert!(w.player.dead); for _ in 0..3 { w.step(&[]); } w.step(&[Command::Respawn]); assert!(!w.player.dead); };
    die(&mut w, id); for _ in 0..240 { w.step(&[]); }
    let n = w.moves.nemesis.now.clone().expect("no Nemesis after a death"); println!("{} {}, rank {}", n.name, n.epithet, n.rank); assert_eq!(n.id, id.0); assert_eq!(n.why, 1); assert!(!n.name.is_empty() && !n.epithet.is_empty());
    let size0 = w.ents.get(id).unwrap().props.get(Prop::Size); let tough0 = w.moves.mover(id).unwrap().tough;
    // a fight in fire, from afar; it wins again
    for _ in 0..6 { w.step(&[]); w.hurt(id, 3, DamageKind::Fire, EntityId::PLAYER); for _ in 0..11 { w.step(&[]); } }
    die(&mut w, id);
    let n = w.moves.nemesis.now.clone().expect("forgot"); println!("{} {}, rank {}, resists {:?} {}%, learned {:?}", n.name, n.epithet, n.rank, n.resist, n.resist_pct, n.learned);
    assert_eq!(n.rank, 2); assert_eq!(n.kills, 1); assert!(n.resist_pct >= 30); assert!(!n.learned.is_empty());
    assert!(w.ents.get(id).unwrap().props.get(Prop::Size) > size0 && w.moves.mover(id).unwrap().tough > tough0);
    // it survives being saved
    let blob = postcard::to_allocvec(&w.moves).unwrap(); let back: moves::MoveState = postcard::from_bytes(&blob).unwrap(); let b = back.nemesis.now.unwrap(); assert_eq!((b.id, b.rank, b.learned.clone(), b.name), (n.id, n.rank, n.learned.clone(), n.name.clone()));
    // it comes looking, by itself
    if let Some(e) = w.ents.get_mut(id) { e.target = EntityId::NONE; e.brain.foe = EntityId::NONE; e.brain.go(State::Idle); }
    w.moves.nemesis.now.as_mut().unwrap().hunt_at = w.tick + 40; let mut hunted = false;
    for _ in 0..200 { w.player.hp = w.player.hp_max; w.step(&[]); if w.ents.get(id).is_some_and(|e| e.target == EntityId::PLAYER) { hunted = true; break; } } assert!(hunted, "it never came");
    // it lowers its head once; struck then, there is no second offer; and it can be ended for good
    w.ents.get_mut(id).unwrap().hp = 8; let mut knelt = false;
    for _ in 0..200 { w.player.hp = w.player.hp_max; w.step(&[]); if w.moves.nemesis.now.as_ref().is_some_and(|n| n.yield_until > w.tick) { knelt = true; break; } } assert!(knelt, "it never yielded");
    for _ in 0..60 { w.player.hp = w.player.hp_max; w.hurt(id, 60, DamageKind::Pierce, EntityId::PLAYER); for _ in 0..11 { w.step(&[]); } if w.moves.nemesis.now.is_none() { break; } }
    assert!(w.moves.nemesis.now.is_none(), "it will not stay dead"); assert_eq!(w.moves.nemesis.fallen, 1);
}
/// Stay your hand while it kneels and feed it: it walks with you.
#[test] fn the_nemesis_can_be_forgiven() {
    let mut w = meadow(false); kit(&mut w);
    let id = spawn::spawn_creature(&mut w, sym!("wolf"), Vec3::new(16.5, 64.0, 16.5)).unwrap(); w.player.pos = Vec3::new(22.5, 64.0, 16.5); w.player.prev = w.player.pos; w.step(&[]);
    assert!(crate::nemesis::crown(&mut w, id, 2, false));
    { let e = w.ents.get_mut(id).unwrap(); e.target = EntityId::PLAYER; e.brain.foe = EntityId::PLAYER; e.brain.foe_until = w.tick + 900; e.brain.go(State::Chase); e.hp = 8; }
    for _ in 0..200 { w.player.hp = w.player.hp_max; w.step(&[]); if w.moves.nemesis.now.as_ref().is_some_and(|n| n.yield_until > w.tick) { break; } }
    assert!(w.moves.nemesis.now.as_ref().is_some_and(|n| n.yield_until > w.tick), "it never yielded");
    w.emit(BlockPos::from_vec(w.player.pos), EntityId::PLAYER, EventKind::Fed { who: id, species: sym!("wolf"), item: sym!("raw_meat") }); for _ in 0..4 { w.step(&[]); }
    assert!(w.moves.nemesis.now.is_none()); assert_eq!(w.moves.nemesis.befriended, 1); assert_eq!(w.ents.get(id).unwrap().owner, EntityId::PLAYER);
}
