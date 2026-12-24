//! The wonders and animals of creatures/fantastic.ron and creatures/beasts.ron, in the real simulation.
//! Quick checks run with the suite. The long one prints three days in five biomes:
//! `scripts/cargo-lock.sh test --release -p ws-sim --test bestiary -- --ignored --nocapture` (`BIOMES="fen highcrag"` for others)
use std::collections::{BTreeMap, BTreeSet};
use ws_sim::{entity::State, rules::{self, Fire, Host}, World};
use ws_types::{glam::Vec3, *};

fn mine() -> Vec<Sym> { let mut e = Vec::new(); let all: Vec<SpeciesDef> = ["fantastic", "beasts"].iter().flat_map(|f| ws_content::parse_list::<SpeciesDef>(&std::fs::read_to_string(format!("{}/../ws-content/content/creatures/{f}.ron", env!("CARGO_MANIFEST_DIR"))).expect("file")).unwrap_or_else(|x| { e.push(x); Vec::new() })).collect(); assert!(e.is_empty(), "{e:?}"); all.into_iter().map(|d| d.key).collect() }
fn settle(w: &mut World) { while !w.ready() { w.pump_sync(); } }
fn step(w: &mut World, n: u32) { for _ in 0..n { settle(w); w.advance(&[]); } }
fn quiet() -> World { let mut w = World::new(WorldSettings { mode: GameMode::Peaceful, villager_count: 0, creature_pct: 0, weather: WeatherMode::Off, ai_enabled: false, ..Default::default() }, &PlayerProfile::default()); settle(&mut w); step(&mut w, 5); w }
fn beside(w: &World, d: f32) -> Vec3 { let p = w.player.pos; let (x, z) = ((p.x + d).floor() as i32, p.z.floor() as i32); Vec3::new(x as f32 + 0.5, w.stand_y(x, z).unwrap_or(p.y as i32) as f32, z as f32 + 0.5) }
fn spawn(w: &mut World, key: &str, d: f32) -> EntityId { let at = beside(w, d); ws_sim::spawn::spawn_creature(w, Sym::new(key), at).unwrap_or_else(|| panic!("{key} did not spawn")) }
fn fire(w: &mut World, on: Trigger, id: EntityId) { let at = w.ents.get(id).expect("host").block_pos(); rules::fire(w, Fire::new(&on, Host::Entity(id), at).by(EntityId::PLAYER)); step(w, 3); }
fn fed(w: &mut World, id: EntityId) { fire(w, Trigger::Ate { what: Sel::default() }, id); }
fn pet(w: &mut World, id: EntityId) { fire(w, Trigger::Used, id); }
fn lying(w: &World, key: &str) -> u32 { w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Item && e.stack.thing.key.as_str() == key).map(|e| e.stack.count as u32).sum() }
fn has(w: &World, key: &str) -> bool { lying(w, key) > 0 || w.inv.slots.iter().any(|s| s.count > 0 && s.thing.key.as_str() == key) }
/// Everyone and everything out, so one promise does not disturb the next.
fn clear(w: &mut World) { for e in &mut w.ents.list { if e.kind != EntKind::Villager { e.alive = false; } } step(w, 2); }
fn prop(w: &World, id: EntityId, p: Prop) -> u8 { w.ents.get(id).map(|e| e.props.get(p)).unwrap_or(0) }

#[test] fn everyone_has_moves_and_whole_rules() {
    let l = ws_sim::moves::lib(); let w = quiet(); let keys = mine(); assert!(keys.len() >= 70, "{}", keys.len());
    for k in &keys { let m = l.of_species(*k).unwrap_or_else(|| panic!("{k} has no moves")); assert!(m.moves.len() >= 2); for x in &m.moves { assert!(l.get(*x).is_some(), "{k}: no move {x}"); }
        let d = w.reg.species(*k).expect("registered"); assert!(d.rules.len() >= 3, "{k}: {} rules", d.rules.len()); assert!(!d.drops.is_empty() && d.lore.len() <= limits::LORE_LEN && d.lore.len() >= 40, "{k} lore {}", d.lore.len());
        // a rule that comes back from the validator changed was written out of range; a rule that can never pay does nothing
        for r in &d.rules { let mut v = r.clone(); validate::rule(&mut v, ThingKind::Creature, &w.reg).unwrap_or_else(|e| panic!("{k}: {}", e.0)); if v.effects != r.effects { panic!("{k}: clamped {:?} -> {:?}", r.effects, v.effects); }
            let dear = r.effects.iter().map(|e| e.cost()).max().unwrap_or(0); assert!(dear <= r.budget.cap as u32, "{k}: costs {dear}, budget holds {}", r.budget.cap); } }
}

#[test] fn every_one_lives_a_minute_beside_the_player() {
    let mut w = quiet();
    for k in mine() { let water = { let d = w.reg.species(k).expect("d"); d.habitat.in_water }; if water { continue; }
        let id = spawn(&mut w, k.as_str(), 5.0); for i in 0..12 { step(&mut w, 20); if let Some(e) = w.ents.get(id) { assert!(e.pos.is_finite() && e.scale > 0.0, "{k}"); }
            if i == 4 && w.ents.get(id).is_some() { pet(&mut w, id); }
            if i == 7 && w.ents.get(id).is_some() { fed(&mut w, id); } }
        clear(&mut w); }
}

/// The promises people would repeat, one by one.
#[test] fn promises_are_kept() {
    let mut w = quiet();
    // the kettle cooks
    let id = spawn(&mut w, "kettlewyrm", 6.0); let at = beside(&w, 7.0); w.drop_item(at + Vec3::Y, ItemStack::new(Thing::item(Sym::new("raw_meat")), 2), Vec3::ZERO); step(&mut w, 80);
    assert!(has(&w, "cooked_meat") && !has(&w, "raw_meat"), "the kettlewyrm did not cook"); fed(&mut w, id); assert!(has(&w, "thimble_ember"), "no ember for a fed kettlewyrm");
    clear(&mut w);
    // the clockwork deer is wound by hand and follows
    let id = spawn(&mut w, "tickhart", 4.0); w.ents.get_mut(id).expect("e").props.set(Prop::Speed, 10); pet(&mut w, id); assert!(prop(&w, id, Prop::Speed) >= 90, "winding did nothing: {}", prop(&w, id, Prop::Speed));
    clear(&mut w);
    // a moon puts a wolf to bed
    let wolf = spawn(&mut w, "wolf", 10.0); let _ = spawn(&mut w, "lullamoon", 7.0); let mut calm = false; for _ in 0..20 { step(&mut w, 10); calm |= prop(&w, wolf, Prop::Aggressive) == 0; } assert!(calm, "the wolf stayed up");
    clear(&mut w);
    // wool becomes cloth
    let _ = spawn(&mut w, "knitterel", 4.0); let at = beside(&w, 5.0); w.drop_item(at + Vec3::Y, ItemStack::new(Thing::item(Sym::new("wool_tuft")), 3), Vec3::ZERO); step(&mut w, 80); assert!(has(&w, "cloth"), "nobody knitted");
    clear(&mut w);
    // a jelly lifts, an orchardwife gives a plum
    let j = spawn(&mut w, "skylily", 3.0); pet(&mut w, j); assert!(w.player.eff.get(Prop::Levity) >= 40, "no lift: {}", w.player.eff.get(Prop::Levity)); step(&mut w, 260);
    let o = spawn(&mut w, "orchardwife", 4.0); pet(&mut w, o); assert!(has(&w, "blushplum"), "no plum");
    clear(&mut w);
    // gifts
    for (k, gift) in [("puddlesire", "puddle_coin"), ("sillkeep", "threshold_crumb"), ("fingerpost", "true_north"), ("umbrel", "spare_umbrella"), ("bookwyrm", "dog_eared_page"), ("candlepede", "candle_leg"), ("cloudcalf", "cloud_curd"), ("drovewarden", "warden_ribbon"), ("starcarp", "wish_scale"), ("flatterer", "kind_word"), ("lampwing", "lamp_scale"), ("foldcrane", "folded_note"), ("loafhound", "warm_loaf"), ("rimeaunt", "knitted_scarf"), ("verger", "grave_salt"), ("steamape", "bath_salts"), ("lampowl", "silent_feather"), ("yardhound", "chewed_stick"), ("hearthcat", "cat_gift")] {
        let id = spawn(&mut w, k, 4.0); fed(&mut w, id); step(&mut w, 2); assert!(has(&w, gift), "{k} gave no {gift}"); let e = w.ents.get_mut(id).expect("still here"); e.alive = false; step(&mut w, 1); }
}

fn find_biome(w: &World, key: &str) -> Option<(i32, i32)> {
    let want = *w.reg.biome_ix.get(&Sym::new(key))? as u8;
    for ring in 1..90i32 { let r = ring * 96; for i in 0..(ring * 8) { let a = i as f32 / (ring * 8) as f32 * std::f32::consts::TAU; let (x, z) = ((a.cos() * r as f32) as i32, (a.sin() * r as f32) as i32); let s = w.generator.surface(x, z);
        if s.biome == want && !s.water && [(40, 0), (-40, 0), (0, 40), (0, -40)].iter().filter(|(dx, dz)| { let t = w.generator.surface(x + dx, z + dz); t.biome == want }).count() >= if key == "shore" { 1 } else { 4 } { return Some((x, z)); } } }
    None
}
/// Three whole days in five places: who is there, that nobody explodes, that the old neighbours are still about, and what a tick costs.
#[test] #[ignore] fn three_days_in_five_biomes() {
    let keys: BTreeSet<Sym> = mine().into_iter().collect(); let mut met: BTreeSet<Sym> = BTreeSet::new();
    let list = std::env::var("BIOMES").unwrap_or_else(|_| "home_valley paleleaf_wood flatcrown_veldt shore snowfell".into());
    for biome in list.split_whitespace() {
        let mut w = World::new(WorldSettings { mode: GameMode::Peaceful, ai_enabled: false, ..Default::default() }, &PlayerProfile::default()); settle(&mut w); step(&mut w, 1);
        let home = if biome == "home_valley" { (w.player.pos.x as i32, w.player.pos.z as i32) } else { match find_biome(&w, biome) { Some(p) => p, None => { println!("== {biome}: none within 8 km"); assert!(std::env::var("BIOMES").is_ok(), "no {biome}"); continue; } } };
        let day = w.settings.ticks_per_day(); let (mut peak, mut most) = (0u32, (Sym::NONE, 0u32)); let mut seen: BTreeMap<Sym, u32> = BTreeMap::new(); let mut days = Vec::new(); let mut worst = 0f64; let mut sum = 0f64; let mut items = 0usize;
        for t in 0..3 * day {
            if t % 3000 == 0 { let (dx, dz) = [(0, 0), (70, 0), (70, 70), (0, 70)][(t / 3000 % 4) as usize]; let (x, z) = (home.0 + dx, home.1 + dz); let y = w.generator.surface(x, z).y.max(w.settings.sea_level as i32); settle(&mut w); w.advance(&[Command::Teleport { x: x as f32 + 0.5, y: y as f32 + 2.0, z: z as f32 + 0.5 }]); continue; }
            settle(&mut w); let a = std::time::Instant::now(); w.advance(&[]); let ms = a.elapsed().as_secs_f64() * 1000.0; worst = worst.max(ms); sum += ms;
            if t % 200 == 0 { let mut c: BTreeMap<Sym, u32> = BTreeMap::new(); for e in &w.ents.list { if e.alive && e.kind == EntKind::Creature && e.brain.state != State::Dead { *c.entry(e.species).or_default() += 1; } } items = items.max(w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Item).count());
                peak = peak.max(c.values().sum()); for (k, n) in &c { if *n > most.1 { most = (*k, *n); } let s = seen.entry(*k).or_default(); *s = (*s).max(*n); } if t % day >= day - 200 { days.push(c); } }
        }
        let (ours, old): (Vec<_>, Vec<_>) = seen.iter().partition(|(k, _)| keys.contains(k)); met.extend(ours.iter().map(|x| *x.0));
        println!("\n== {biome} at {home:?}: tick mean {:.3} ms, worst {worst:.1}; peak {peak} loaded, largest {} x{}, dropped things at most {items}; kinds: {} new, {} old", sum / (3 * day) as f64, most.0, most.1, ours.len(), old.len());
        println!("   new: {}", ours.iter().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", ")); println!("   old: {}", old.iter().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", "));
        println!("   at each day's end: {:?}", days.iter().map(|c| c.values().sum::<u32>()).collect::<Vec<_>>());
        assert!(peak <= 260, "{biome} is overcrowded: {peak}"); assert!(most.1 <= limits::PER_SPECIES as u32 / 2 || !keys.contains(&most.0), "{biome}: {} x{}", most.0, most.1); assert!(ours.len() >= 2, "{biome}: hardly anyone new"); assert!(old.len() >= 4, "{biome}: the old neighbours are gone"); assert!(days.last().is_some_and(|c| c.values().sum::<u32>() >= 4), "{biome} emptied"); assert!(items < 200, "{biome}: {items} things lying about");
    }
    println!("\nmet {} of {} in all: missing here {:?}", met.len(), keys.len(), keys.difference(&met).map(|k| k.as_str()).collect::<Vec<_>>());
}

/// How many are about with and without the newcomers, on the same ground: they must share the land, not add to it.
#[test] #[ignore] fn room_with_and_without() {
    let keys: BTreeSet<Sym> = mine().into_iter().collect();
    for biome in ["home_valley", "paleleaf_wood", "flatcrown_veldt"] { let mut got = Vec::new();
        for with in [false, true] {
            let mut w = World::new(WorldSettings { mode: GameMode::Peaceful, ai_enabled: false, ..Default::default() }, &PlayerProfile::default());
            if !with { let r = std::sync::Arc::make_mut(&mut w.reg); for d in &mut r.species { if keys.contains(&d.key) { d.habitat.weight = 0; } } }
            let (x, z) = if biome == "home_valley" { (0, 0) } else { find_biome(&w, biome).expect("biome") }; let y = w.generator.surface(x, z).y; settle(&mut w); w.advance(&[Command::Teleport { x: x as f32 + 0.5, y: y as f32 + 2.0, z: z as f32 + 0.5 }]);
            let (mut sum, mut n, mut peak) = (0u32, 0u32, 0u32); for t in 0..24_000u32 { settle(&mut w); w.advance(&[]); if t % 200 == 0 { let c = w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Creature).count() as u32; peak = peak.max(c); if t > 4000 { sum += c; n += 1; } } }
            got.push((sum / n.max(1), peak)); }
        println!("{biome}: without the newcomers mean {} peak {}, with them mean {} peak {}", got[0].0, got[0].1, got[1].0, got[1].1);
        assert!(got[1].0 as f32 <= got[0].0 as f32 * 1.35 + 8.0, "{biome} got crowded: {got:?}"); }
}

/// Whoever stands against a creature with a `Touched` rule is noticed: the player, and other animals.
#[test] fn being_touched_is_felt() {
    let mut w = quiet(); let at = w.player.pos;
    let id = ws_sim::spawn::spawn_creature(&mut w, Sym::new("skyhanger"), at + Vec3::new(0.3, 0.0, 0.0)).expect("skyhanger"); let _ = id;
    let mut light = false; for _ in 0..30 { step(&mut w, 1); light |= w.player.eff.get(Prop::Levity) >= 25; } assert!(light, "touching a skyhanger changed nothing");
    clear(&mut w); step(&mut w, 260);
    let far = beside(&w, 9.0); let a = ws_sim::spawn::spawn_creature(&mut w, Sym::new("hoarmoth"), far).expect("moth"); let b = ws_sim::spawn::spawn_creature(&mut w, Sym::new("woolback"), far).expect("woolback"); let v0 = prop(&w, b, Prop::Speed);
    let mut slow = false; for _ in 0..40 { let p = w.ents.get(b).map(|e| e.pos).expect("woolback"); if let Some(m) = w.ents.get_mut(a) { m.pos = p; } step(&mut w, 1); slow |= prop(&w, b, Prop::Speed) + 10 < v0; } assert!(slow, "the hoarmoth's touch was not felt");
}
/// From the start of the world, how far one has to walk to where each of them lives.
#[test] #[ignore] fn how_far_to_each() {
    let w = quiet(); let mut w2 = World::new(WorldSettings { ai_enabled: false, ..Default::default() }, &PlayerProfile::default()); settle(&mut w2); step(&mut w2, 1); drop(w);
    let t0 = std::time::Instant::now(); let m = ws_sim::spawn::nearest_homes(&w2, 0, 0, 48); println!("97 x 97 cells in {:.0} ms", t0.elapsed().as_secs_f64() * 1000.0);
    let mut all: Vec<(u32, Sym)> = mine().into_iter().map(|k| (m.get(&k).map(|x| x.0).unwrap_or(99_999), k)).collect(); all.sort(); for (d, k) in &all { println!("{k:<16} {d}"); }
}

/// The three gentle giants are where the land says they are: go there and one is standing in view before three minutes are out.
#[test] fn the_giants_can_be_met() {
    let mut w = World::new(WorldSettings { mode: GameMode::Peaceful, ai_enabled: false, ..Default::default() }, &PlayerProfile::default()); settle(&mut w); step(&mut w, 1);
    let homes = ws_sim::spawn::nearest_homes(&w, 0, 0, 40);
    for k in ["strollhill", "riverlong", "keepwhale"] {
        let (far, at) = *homes.get(&Sym::new(k)).unwrap_or_else(|| panic!("no {k} within 2.5 km")); let (x, z) = (at.x + 55, at.z); let y = w.generator.surface(x, z).y.max(w.settings.sea_level as i32);
        settle(&mut w); w.advance(&[Command::Teleport { x: x as f32 + 0.5, y: y as f32 + 3.0, z: z as f32 + 0.5 }]);
        let mut t = 0; while t < 3600 && !w.ents.list.iter().any(|e| e.alive && e.species.as_str() == k) { step(&mut w, 1); w.player.hp = w.player.hp_max; t += 1; }
        let d = w.ents.list.iter().find(|e| e.alive && e.species.as_str() == k).map(|e| e.pos.distance(w.player.pos)); println!("{k}: home {far} m from the start, there after {} s, {:?} m away", t / 20, d.map(|d| d as u32)); assert!(d.is_some(), "{k} was not at home at {at:?}"); }
}
