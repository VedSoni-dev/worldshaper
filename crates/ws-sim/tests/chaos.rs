//! Torture: random commands, sensible and hostile, in every mode, for as long as you like, with a save and load every few thousand
//! ticks. The world that was put down and picked up must be, bit for bit, the one that never was.
//! Long run: `scripts/cargo-lock.sh test --release -p ws-sim --test chaos -- --ignored --nocapture`
//! `TICKS=200000 EVERY=5000 SEEDS=1,2,3 START=0`; a mismatch names the saved part. `EVERY=50` with `UNTIL=` finds the moment.
use std::{collections::BTreeMap, sync::Arc};
use ws_sim::World;
use ws_types::*;

type Store = BTreeMap<(i32, i32, i32), (SectionPos, Arc<ws_voxel::Section>)>;
/// Like the app: what was saved is laid over what is generated.
fn settle_from(w: &mut World, store: &Store) {
    let mut want = Vec::new(); let mut n = 0;
    while !w.ready() { w.wanted(&mut want); for c in want.drain(..) { let mut col = w.generator.column(c); let mut any = false; for sy in 0..COLUMN_SECTIONS { if let Some((_, s)) = store.get(&(c.x, sy, c.z)) { col.sections[sy as usize] = s.clone(); any = true; } } if any { col.recompute_height(); let reg = w.registry().clone(); col.light_alone(&reg); } w.provide(col); } n += 1; assert!(n < 10_000, "the world never became ready"); }
}
fn settle(w: &mut World) { let mut n = 0; while !w.ready() { w.pump_sync(); n += 1; assert!(n < 10_000, "the world never became ready"); } }
struct Dice(Rng);
impl Dice {
    fn n(&mut self, k: u32) -> u32 { self.0.below(k.max(1)) }
    fn yes(&mut self, pct: u32) -> bool { self.0.below(100) < pct }
    fn f(&mut self, a: f32, b: f32) -> f32 { self.0.frange(a, b) }
    fn pick<T: Clone>(&mut self, v: &[T]) -> T { v[self.0.below(v.len() as u32) as usize].clone() }
    /// Mostly a number, now and then something no number should be.
    fn wild(&mut self, a: f32, b: f32) -> f32 { match self.n(60) { 0 => f32::NAN, 1 => f32::INFINITY, 2 => -1.0e30, 3 => 1.0e-40, _ => self.f(a, b) } }
}
fn words(d: &mut Dice) -> String {
    match d.n(12) { 0 => String::new(), 1 => "\u{202e}\u{0}\u{7}zalgo\u{301}\u{301}\u{301} \u{1F9FF}".into(), 2 => "a".repeat(5000), 3 => "'; drop table worlds; --".into(), 4 => "{who} {0} %s \\n".into(),
        _ => { let a = ["tiny", "angry", "glowing", "frozen", "hollow", "enormous", "polite", "exploding", "wooden", "invisible"]; let b = ["sheep", "sword", "tower", "lamp", "bee", "door", "rain", "house", "hat", "bolt of lightning", "wall", "fish"]; let c = ["that sings at night", "made of ice", "that explodes when hit", "that follows me", "", "that heals", "with a red roof", "that eats stone", "that spreads"]; format!("a {} {} {}", d.pick(&a), d.pick(&b), d.pick(&c)) } }
}
fn key(d: &mut Dice, w: &World) -> Sym { let r = &w.reg; match d.n(9) { 0 => Sym::NONE, 1 => Sym::new("no_such_thing"), 2 | 3 => r.blocks[d.n(r.blocks.len() as u32) as usize].key, 4 | 5 => r.items[d.n(r.items.len() as u32) as usize].key, 6 => r.species[d.n(r.species.len() as u32) as usize].key, 7 => r.recipes[d.n(r.recipes.len() as u32) as usize].key, _ => r.structures[d.n(r.structures.len() as u32) as usize].key } }
fn thing(d: &mut Dice, w: &World) -> Thing { let r = &w.reg; match d.n(12) { 0 => Thing { kind: ThingKind::Spell, key: key(d, w) }, 1 => Thing { kind: ThingKind::Building, key: key(d, w) }, 2 => Thing::block(key(d, w)), 3 => Thing::item(key(d, w)), 4..=6 => Thing::block(r.blocks[d.n(r.blocks.len() as u32) as usize].key), 7 => Thing::creature(r.species[d.n(r.species.len() as u32) as usize].key), _ => Thing::item(r.items[d.n(r.items.len() as u32) as usize].key) } }
fn place(d: &mut Dice, w: &World) -> BlockPos { let p = BlockPos::from_vec(w.player.pos); match d.n(20) { 0 => BlockPos::new(i32::MAX, i32::MIN, i32::MAX), 1 => BlockPos::new(-1_048_576, 300, 1_048_576), 2 => BlockPos::default(), _ => p.offset(d.n(13) as i32 - 6, d.n(7) as i32 - 3, d.n(13) as i32 - 6) } }
fn who(d: &mut Dice, w: &World) -> EntityId { match d.n(8) { 0 => EntityId::NONE, 1 => EntityId::PLAYER, 2 => EntityId(u32::MAX), _ => { let near: Vec<EntityId> = w.ents.list.iter().filter(|e| e.pos.distance(w.player.pos) < 12.0).map(|e| e.id).collect(); if near.is_empty() { EntityId(d.n(5000)) } else { d.pick(&near) } } } }
fn slot(d: &mut Dice) -> u8 { if d.yes(6) { d.n(256) as u8 } else { d.n(SLOTS as u32) as u8 } }

fn settings(d: &mut Dice, w: &World) -> WorldSettings {
    let mut s = w.settings().clone(); let any = |d: &mut Dice| match d.n(8) { 0 => u16::MAX, 1 => 0, _ => d.n(320) as u16 };
    for _ in 0..1 + d.n(3) { match d.n(20) {
        0 | 1 => s.mode = d.pick(&[GameMode::Survival, GameMode::Creative, GameMode::Peaceful]), 2 => s.difficulty = d.pick(&[Difficulty::Gentle, Difficulty::Fair, Difficulty::Hard, Difficulty::Brutal]), 3 => s.gravity_pct = any(d), 4 => s.day_minutes = any(d), 5 => s.weather = d.pick(&[WeatherMode::Calm, WeatherMode::Natural, WeatherMode::Stormy, WeatherMode::Off]),
        6 => s.creature_pct = d.pick(&[0, 50, 100, 200, 300, 65_535]), 7 => s.villager_count = d.pick(&[0, 6, 12, 24]), 8 => s.magic_pct = any(d), 9 => s.change_speed_pct = any(d), 10 => s.change_wildness_pct = any(d), 11 => s.director = d.pick(DirectorKind::ALL), 12 => s.powers = d.pick(&[Powers::Earned, Powers::Given, Powers::None]),
        13 => s.rules.fire_spreads ^= true, 14 => s.rules.water_flows ^= true, 15 => s.rules.hunger ^= true, 16 => s.rules.laws_enabled ^= true, 17 => s.rules.keep_inventory ^= true, 18 => s.rules.time_passes ^= true, _ => { s.seasons ^= true; s.season_days = any(d); s.emotion_pct = any(d); }
    } }
    s
}
fn orders(d: &mut Dice, w: &World, mv: &mut (MoveInput, u32), out: &mut Vec<Command>) {
    out.clear();
    // feet: one wish held for a while, sometimes nonsense
    if mv.1 == 0 { mv.1 = 5 + d.n(60); mv.0 = MoveInput { dir: [d.wild(-1.0, 1.0), d.wild(-1.0, 1.0)], yaw: d.wild(-3.2, 3.2), pitch: d.wild(-1.4, 0.6), jump: d.yes(20), sprint: d.yes(40), crouch: d.yes(20), rise: d.wild(-1.0, 1.0) }; } mv.1 -= 1;
    out.push(Command::Move(mv.0));
    if d.yes(70) { return; }
    for _ in 0..1 + d.n(3) {
        let c = match d.n(56) {
            0..=5 => Command::Dig(d.yes(80)), 6..=8 => Command::Attack, 9..=11 => Command::Use, 12..=14 => Command::Place, 15 => Command::Pick, 16 | 17 => Command::SelectSlot(if d.yes(5) { 200 } else { d.n(9) as u8 }),
            18 => Command::MoveStack { from: slot(d), to: slot(d), count: d.pick(&[0, 1, 32, u16::MAX]) }, 19 => Command::DropSlot { slot: slot(d), all: d.yes(50) }, 20 => Command::Equip { slot: slot(d) }, 21 => Command::Eat { slot: slot(d) }, 22 => Command::SetFly(d.yes(50)),
            23 => Command::Craft { recipe: key(d, w), count: d.n(256) as u8, material: slot(d) }, 24 => Command::Fuse { a: slot(d), b: slot(d), binder: slot(d) }, 25 | 26 => Command::Describe { words: words(d) }, 27..=30 => Command::CreativeGive { thing: thing(d, w), count: d.pick(&[0, 1, 5, 64, u16::MAX]) },
            31 => Command::CrateMove { crate_at: place(d, w), from_crate: d.yes(50), slot: slot(d), count: d.pick(&[1, 64, u16::MAX]) }, 32 => Command::Say { to: who(d, w), words: words(d) }, 33 => Command::Give { to: who(d, w), slot: slot(d), count: d.n(70) as u16 }, 34 => Command::Trade { with: who(d, w), offer: slot(d), count: d.n(70) as u16, want: thing(d, w) }, 35 => Command::RingBell { at: place(d, w) }, 36 => Command::Mount { target: who(d, w) }, 37 => Command::Sleep { at: place(d, w) },
            38 | 39 => { let v = &w.reg.spells; Command::Cast { spell: if d.yes(10) || v.is_empty() { key(d, w) } else { v[d.n(v.len() as u32) as usize].key } } } 40 => { let v = &w.reg.spells; if v.is_empty() { Command::Respawn } else { Command::LearnSpell { spell: v[d.n(v.len() as u32) as usize].clone() } } }
            41 => Command::LawStatus { law: LawId(d.n(40)), status: d.pick(&[LawStatus::Active, LawStatus::Locked, LawStatus::Reverted]) }, 42 => if d.yes(40) { Command::SetOptions(Box::new(settings(d, w))) } else { Command::Respawn }, 43 => Command::RetireCreation(thing(d, w)), 44 => Command::PlaceBuilding { key: key(d, w), at: place(d, w), turn: d.n(256) as u8 },
            45 => Command::SaveBuilding { a: place(d, w), b: place(d, w), name: words(d) }, 46 => Command::WriteLaw { words: words(d) }, 47 => if d.yes(30) { Command::SetWeather(d.pick(&[WeatherKind::Clear, WeatherKind::Rain, WeatherKind::Storm, WeatherKind::Snow, WeatherKind::Fog, WeatherKind::Ash])) } else { Command::AskHelp }, 48 => Command::NudgeLaw { law: LawId(d.n(40)), up: d.yes(50) }, 49 => Command::Dismantle { slot: slot(d) }, 50 => Command::WriteSign { at: place(d, w), text: words(d) },
            51 => Command::Tweak { thing: thing(d, w), words: words(d) }, 52 => Command::Untweak { thing: thing(d, w) }, 53 => if d.yes(8) { let p = w.player.pos; let far = if d.yes(30) { 900.0 } else { 60.0 }; Command::Teleport { x: p.x + d.wild(-far, far), y: d.wild(60.0, 140.0), z: p.z + d.wild(-far, far) } } else { Command::Respawn }, 54 => if d.yes(10) { Command::SetTime(d.pick(&[0, 6000, 14_000, u32::MAX])) } else { Command::LinkClues { a: key(d, w), b: key(d, w) } },
            _ => if d.yes(10) { let v = &w.reg.items; let mut i = v[d.n(v.len() as u32) as usize].clone(); i.key = Sym::new("smuggled"); i.damage_pct = u16::MAX; i.props = Props([255; 64]); Command::Import(Box::new(Creation::Item(i))) } else { Command::Respawn },
        };
        out.push(c);
    }
    if w.player.dead && d.yes(10) { out.push(Command::Respawn); }
}

fn env(k: &str, or: u64) -> u64 { std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(or) }
/// Two worlds, one stream of orders. `b` is saved, dropped and loaded every `every` ticks. Returns (tick, parts that differ) at the first mismatch.
fn torture(seed: u64, ticks: u64, every: u64) -> Result<String, String> {
    let s = WorldSettings { seed: if seed % 3 == 0 { CLASSIC_SEED } else { 7000 + seed }, powers: if seed % 2 == 0 { Powers::Given } else { Powers::Earned }, mode: [GameMode::Survival, GameMode::Creative, GameMode::Peaceful][seed as usize % 3], day_minutes: 6, ..Default::default() };
    let (mut a, mut b) = (World::new(s.clone(), &PlayerProfile::default()), World::new(s, &PlayerProfile::default()));
    let mut store: Store = BTreeMap::new();
    let mut d = Dice(Rng::new(seed, 0xC4A0, 0x5, 1)); let mut mv = (MoveInput::default(), 0u32); let mut out = Vec::new(); let (mut deaths, mut saves, mut was) = (0, 0, false); let mut modes = [0u64; 3]; let (mut due, mut last) = (every, 0u64);
    // WATCH=from,to,step looks closely at a stretch where something is known to go wrong
    let watch = std::env::var("WATCH").ok().map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect::<Vec<u64>>()).filter(|v| v.len() == 3).map_or((u64::MAX, 0, 1), |v| (v[0], v[1], v[2].max(1)));
    for t in 1..=ticks {
        settle(&mut a); settle_from(&mut b, &store); orders(&mut d, &a, &mut mv, &mut out);
        a.advance(&out); b.advance(&out);
        if a.player.dead && !was { deaths += 1; } was = a.player.dead; modes[a.settings().mode as usize % 3] += 1;
        let p = a.player.pos; if !p.is_finite() || !a.player.vel.is_finite() { return Err(format!("seed {seed} tick {t}: the player is nowhere: {p:?} after {out:?}")); }
        if let Some(e) = a.ents.list.iter().find(|e| !e.pos.is_finite() || !e.vel.is_finite()) { return Err(format!("seed {seed} tick {t}: {} is nowhere", e.species)); }
        // soon after a load is when a forgotten field shows
        let save = t >= due && b.light_settled() && a.light_settled(); if t > due + 2000 { return Err(format!("seed {seed} tick {t}: the light never settles")); }
        if last > 0 && t - last == 1 { let l = a.light_state(&b); if l.1 > 0 { return Err(format!("seed {seed} tick {t}: light differs after loading: {l:?} {:?}", l.2.map(|x| (a.registry().block(a.block(x.0)).key, a.block_neighbours(x.0))))); } }
        let watched = t >= watch.0 && t <= watch.1 && t % watch.2 == 0;
        if watched { let l = a.light_state(&b); if l.1 > 0 { println!("seed {seed} tick {t}: light differs {} {:?} waiting {} {}", l.1, l.2, a.light_settled(), b.light_settled()); } }
        if save || watched || t % every == 0 || (last > 0 && matches!(t - last, 1 | 2 | 5 | 20 | 60 | 200 | 600)) {
            let (pa, pb) = (a.state_hash_parts(), b.state_hash_parts());
            if pa != pb { let diff: Vec<&str> = pa.iter().zip(&pb).filter(|(x, y)| x != y).map(|(x, _)| x.0.as_str()).collect(); return Err(format!("seed {seed} tick {t} (world tick {} / {}): last load {last}: differs in {diff:?}; {}", a.tick, b.tick, explain(&a, &b))); }
            if !save { continue; } due = t + every; last = t;
            let parts = b.save(); for (p, s) in b.take_dirty() { store.insert((p.x, p.y, p.z), (p, s)); }
            let mut c = World::load(parts).map_err(|e| format!("seed {seed} tick {t}: load failed: {e}"))?;  
            let (pa, pc) = (b.state_hash_parts(), c.state_hash_parts()); let diff: Vec<&str> = pa.iter().zip(&pc).filter(|(x, y)| x != y && !matches!(x.0.as_str(), "voxels" | "columns" | "sim" | "rules")).map(|(x, _)| x.0.as_str()).collect(); if !diff.is_empty() { return Err(format!("seed {seed} tick {t}: loading changed {diff:?}; {}", explain(&b, &c))); }
            b = c; saves += 1;
        }
    }
    Ok(format!("seed {seed}: {ticks} ticks, {saves} saves, {deaths} deaths, modes {modes:?}, {} creations, {} laws, {} creatures, hash {:016x}", a.registry().species.len() + a.registry().items.len(), a.hud_laws(), a.ents.list.len(), a.state_hash()))
}
fn cols(a: &World, b: &World) -> Vec<(ColumnPos, bool)> { let near = |w: &World, c: ColumnPos| w.is_loaded(c.origin()); let p = BlockPos::from_vec(a.player.pos).column(); let mut v = Vec::new(); for x in -12..=12 { for z in -12..=12 { let c = ColumnPos::new(p.x + x, p.z + z); if near(a, c) != near(b, c) { v.push((c, near(a, c))); } } } v.truncate(12); v }
fn first(g: &str, h: &str) -> String { let i = g.bytes().zip(h.bytes()).position(|(x, y)| x != y).unwrap_or(g.len().min(h.len())); let c = |s: &str| s.chars().skip(i.saturating_sub(90)).take(220).collect::<String>(); format!("\n  {}\n  {}", c(g), c(h)) }
/// Fields of a printed struct that differ.
fn fields(g: &str, h: &str) -> String { let (x, y): (Vec<&str>, Vec<&str>) = (g.split(", ").collect(), h.split(", ").collect()); x.iter().zip(&y).filter(|(p, q)| p != q).take(16).map(|(p, q)| format!("[{p} | {q}] ")).collect() }
/// The first thing that is different, in words.
fn explain(a: &World, b: &World) -> String {
    if a.player.pos != b.player.pos { return format!("player at {:?} / {:?}; columns {:?}", a.player.pos, b.player.pos, cols(a, b).len()); }
    if let Some(l) = law_diff(a, b) { return l; }
    let d: Vec<_> = a.magic.parts().iter().zip(&b.magic.parts()).filter(|(x, y)| x != y).map(|(x, _)| x.0).collect(); if !d.is_empty() { return format!("magic {d:?} {}", first(&a.magic.bends_text(), &b.magic.bends_text())); }
    let bytes = |e: &ws_sim::Entity| postcard::to_allocvec(e).unwrap_or_default();
    for (x, y) in a.ents.list.iter().zip(&b.ents.list) { if bytes(x) != bytes(y) { let (g, h) = (format!("{x:?}"), format!("{y:?}")); let i = g.bytes().zip(h.bytes()).position(|(x, y)| x != y).unwrap_or(0); let c = |s: &str| s.chars().skip(i.saturating_sub(90)).take(220).collect::<String>(); return format!("entity {} {:?}\n  {}\n  {}", x.species, x.kind, c(&g), c(&h)); } }
    let d: Vec<_> = a.core_parts().iter().zip(&b.core_parts()).filter(|(x, y)| x != y).map(|(x, _)| x.0).collect(); let cells = a.cell_diff(b, 6); let n = |c: Cell| a.registry().block(c.block()).key;
    if d.contains(&"forming") { return format!("forming: {}", fields(&format!("{:?}", a.forming), &format!("{:?}", b.forming))); }
    if d.contains(&"player") { return format!("player: {}", fields(&format!("{:?}", a.player), &format!("{:?}", b.player))); }
    let mut rules = cells.first().map_or(String::new(), |(p, _, _)| { let l = |w: &World| (w.light(p.up()), w.light(*p), w.block(p.up()).0); format!("light above the first cell {:?} / {:?}, loaded here {} {}, waiting {} {}; ", l(a), l(b), a.is_loaded(*p), b.is_loaded(*p), a.light_settled(), b.light_settled()) });
    rules += a.rule_parts().iter().zip(&b.rule_parts()).filter(|((_, x), (_, y))| x != y).map(|((n, x), (_, y))| format!("rules {n} {} ", first(x, y))).collect::<String>().as_str();
    if !d.is_empty() || !cells.is_empty() { return rules + &format!("sim {d:?}; columns {:?} player {:?}; light {:?}; cells {:?}", cols(a, b), a.player.pos, (a.light_state(b), ["stone", "meadow_turf", "loam", "deepstone"].map(|k| { let i = |w: &World| { let r = w.registry(); r.bprops(r.block_id(Sym::new(k))).get(Prop::Opaque) }; (i(a), i(b)) }), a.law.laws.len()), cells.iter().map(|(p, x, y)| (*p, n(*x), x.level(), x.flags(), n(*y), y.level(), y.flags())).collect::<Vec<_>>()); }
    if a.ents.list.len() != b.ents.list.len() { return format!("{} / {} entities", a.ents.list.len(), b.ents.list.len()); }
    let g = fields(&format!("{:?}", a.guide), &format!("{:?}", b.guide)); if !g.is_empty() { return format!("guide {g}"); }
    let mut o = String::new(); for ((n, x), (_, y)) in a.rule_parts().iter().zip(&b.rule_parts()) { if x != y { o += &format!("rules {n} {} ", first(x, y)); } } o
}
fn law_diff(a: &World, b: &World) -> Option<String> {
    for (i, (x, y)) in a.law.laws.iter().zip(&b.law.laws).enumerate() { if x != y { return Some(format!("law {i}\n  {x:?}\n  {y:?}")); } }
    if a.law.laws.len() != b.law.laws.len() { return Some(format!("{} / {} laws", a.law.laws.len(), b.law.laws.len())); }
    for (i, (x, y)) in a.law.history.iter().zip(&b.law.history).enumerate() { if x != y { return Some(format!("history {i}\n  {x:?}\n  {y:?}")); } }
    if a.law.history.len() != b.law.history.len() { return Some(format!("{} / {} entries; last {:?} / {:?}", a.law.history.len(), b.law.history.len(), a.law.history.last(), b.law.history.last())); }
    let d: Vec<_> = a.law.parts().iter().zip(&b.law.parts()).filter(|(x, y)| x != y).map(|(x, _)| x.0).collect(); if !d.is_empty() { return Some(format!("law core {d:?}")); }
    None
}
trait Laws { fn hud_laws(&self) -> usize; fn block_neighbours(&self, p: BlockPos) -> Vec<(Sym, u8)>; }
impl Laws for World { fn hud_laws(&self) -> usize { self.laws_view.len() } fn block_neighbours(&self, p: BlockPos) -> Vec<(Sym, u8)> { [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)].iter().map(|d| { let q = p.offset(d.0, d.1, d.2); (self.registry().block(self.block(q)).key, self.light_raw(q)) }).collect() } }

#[test] fn chaos_short() {
    let hs: Vec<_> = [1u64, 2, 3].map(|s| std::thread::spawn(move || torture(s, 6000, 1000))).into_iter().collect();
    let r: Vec<_> = hs.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("panicked".into()))).collect(); for x in &r { println!("{x:?}"); } assert!(r.iter().all(|x| x.is_ok()), "{r:#?}");
}
/// Put down and picked up again and again within the first minute of a new world.
#[test] fn saves_at_the_very_start() { for (seed, every) in [(1, 5), (2, 20), (3, 90)] { let r = torture(seed, every * 16, every); assert!(r.is_ok(), "{}", r.unwrap_err().chars().take(900).collect::<String>()); } }
#[test] #[ignore] fn chaos_long() {
    let seeds: Vec<u64> = std::env::var("SEEDS").unwrap_or("1,2,3".into()).split(',').filter_map(|v| v.parse().ok()).collect(); let (ticks, every) = (env("TICKS", 200_000), env("EVERY", 5000));
    let hs: Vec<_> = seeds.into_iter().map(|s| std::thread::spawn(move || torture(s, ticks, every))).collect();
    let r: Vec<_> = hs.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("panicked".into()))).collect(); for x in &r { println!("{x:?}"); } assert!(r.iter().all(|x| x.is_ok()), "{r:#?}");
}
