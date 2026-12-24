//! The contraptions of docs/build/machines.md built inside the real `World` (generated Classic terrain, shipped
//! content, the real rule engine and natives) and stepped tick by tick. Each machine is assembled with direct
//! cell edits on a cleared site in the air near the player, 8 cells inside one section so that it has one
//! section's rule lane to itself. Run with `-- --nocapture` to see the measured ticks.
//! OWNER: machines content agent. An engine change that breaks one of these is a contraption the player loses.
use glam::Vec3;
use ws_sim::{rules::{self, Fire, Host}, World};
use ws_types::*;

#[derive(Clone, Copy)] enum Act { Weather(WeatherKind, u32), Player(Vec3) }
struct Lab { w: World, o: BlockPos, home: Vec3, sounds: Vec<(u64, Sym)>, mode: WeatherMode, journal: Vec<(u64, Act)> }
type P = (i32, i32, i32);

impl Lab {
    fn new() -> Lab { Lab::with(WeatherMode::Off) }
    fn with(weather: WeatherMode) -> Lab {
        let s = WorldSettings { villager_count: 0, creature_pct: 0, weather, ai_enabled: false, mode: GameMode::Peaceful, ..Default::default() };
        let mut w = World::new(s, &PlayerProfile::default());
        for _ in 0..40 { while !w.ready() { w.pump_sync(); } w.advance(&[]); }
        let noon = w.time.day_len() / 4;
        ws_sim::time::set_clock(&mut w, noon);
        // a site one column away from the player, 8 cells inside section (.., 4, ..): y 136..158
        let (px, pz) = (w.player.pos.x.floor() as i32, w.player.pos.z.floor() as i32);
        let o = BlockPos::new((((px + 40) >> 5) << 5) + 8, 136, (((pz + 40) >> 5) << 5) + 8);
        for y in -2..22 { for z in -4..22 { for x in -4..22 { let p = o.offset(x, y, z); if !w.get_cell(p).is_air() { w.set_cell(p, Cell::AIR); } } } }
        let home = w.player.pos;
        let mut lab = Lab { w, o, home, sounds: Vec::new(), mode: weather, journal: Vec::new() };
        assert!(lab.w.ticks_at(lab.o) && lab.w.ticks_at(lab.o.offset(20, 0, 20)), "site must be inside the ticking ring");
        lab.run(5);
        lab
    }
    fn at(&self, p: P) -> BlockPos { self.o.offset(p.0, p.1, p.2) }
    fn id(&self, key: &str) -> BlockId { let b = self.w.reg.block_id(Sym::new(key)); assert!(!b.is_air() || key == "air", "no block {key}"); b }
    fn put(&mut self, p: P, key: &str) { let (at, b) = (self.at(p), self.id(key)); self.w.set_block(at, b); }
    fn line(&mut self, a: P, b: P, key: &str) {
        for x in a.0.min(b.0)..=a.0.max(b.0) { for y in a.1.min(b.1)..=a.1.max(b.1) { for z in a.2.min(b.2)..=a.2.max(b.2) { self.put((x, y, z), key); } } }
    }
    fn wire(&mut self, a: P, b: P) { self.line(a, b, "spark_wire") }
    fn cell(&self, p: P) -> Cell { self.w.get_cell(self.at(p)) }
    fn is(&self, p: P, key: &str) -> bool { self.cell(p).block() == self.id(key) }
    fn live(&self, p: P) -> bool { self.cell(p).has(Flag::Charged) }
    /// What a spark prod does: the Charged flag with the conductor's own range.
    fn prod(&mut self, p: P) {
        let c = self.cell(p); let r = (self.w.reg.bprops(c.block()).get(Prop::Conductive) / 5).min(15);
        let at = self.at(p); self.w.set_cell(at, c.set_flag(Flag::Charged, true).set_level(r));
    }
    fn use_block(&mut self, p: P) { let at = self.at(p); rules::fire(&mut self.w, Fire::new(&Trigger::Used, Host::Cell(at), at).by(EntityId::PLAYER)); }
    fn tick(&mut self) {
        while !self.w.ready() { self.w.pump_sync(); }
        self.w.advance(&[]);
        let t = self.w.tick;
        for e in self.w.render.drain(..) { if let RenderEvent::Sound { sound, .. } = e { self.sounds.push((t, sound)); } }
    }
    fn run(&mut self, n: u64) { for _ in 0..n { self.tick(); } }
    /// Run until `f` holds, at most `max` ticks. Returns the ticks it took.
    fn until(&mut self, max: u64, what: &str, f: impl Fn(&Lab) -> bool) -> u64 {
        for n in 0..=max { if f(self) { return n; } self.tick(); }
        panic!("never happened within {max} ticks: {what}");
    }
    fn denied(&self) -> u64 { let s = self.w.rules.stats(); s.denied_region + s.denied_global }
    /// Costed effects refused because of this machine. The engine's counters are world-wide and the valley's own
    /// plants are refused all the time, so the same world is run again without the machine (same weather, same
    /// player moves) and the difference is the machine's. Rule buckets are checked directly: none may be tired.
    fn refused(&mut self) -> u64 {
        let mut c = Lab::with(self.mode);
        let mut k = 0;
        while c.now() < self.now() {
            while k < self.journal.len() && self.journal[k].0 <= c.now() { match self.journal[k].1 { Act::Weather(kind, ticks) => ws_sim::time::set_weather(&mut c.w, kind, ticks), Act::Player(to) => { let pl = &mut c.w.player; pl.pos = to; pl.prev = to; pl.vel = Vec3::ZERO; } } k += 1; }
            c.tick();
        }
        let reg = self.w.reg.clone();
        for d in reg.blocks.iter().filter(|d| d.tags.contains(&Sym::new("machine"))) {
            for j in 0..d.rules.len() {
                let uid = rng::hash2(rng::hash2(1, d.key.stable_hash()), j as u64);
                if let Some(b) = self.w.rules.0.bucket(uid) { assert!(b.fatigue == 0 && !b.runaway, "{} rule {j} ran its bucket dry (fatigue {})", d.key, b.fatigue); }
            }
        }
        self.denied().saturating_sub(c.denied())
    }
    /// Stand the player on top of the block at `p` without changing it.
    fn stand_on(&mut self, p: P) {
        let b = self.at(p); let to = Vec3::new(b.x as f32 + 0.5, b.y as f32 + 1.0, b.z as f32 + 0.5);
        self.journal.push((self.now(), Act::Player(to)));
        let pl = &mut self.w.player; pl.pos = to; pl.prev = to; pl.vel = Vec3::ZERO;
    }
    /// What ws-mind or the Director does: a named signal heard 16 m around `p`.
    fn signal(&mut self, p: P, name: &str) { let at = self.at(p); self.w.emit(at, EntityId::NONE, EventKind::SignalFired { signal: Sym::new(name) }); }
    fn weather(&mut self, kind: WeatherKind, ticks: u32) { self.journal.push((self.now(), Act::Weather(kind, ticks))); ws_sim::time::set_weather(&mut self.w, kind, ticks); }
    fn now(&self) -> u64 { self.w.tick }
    /// Stand the player on a small stone pad at `p` (feet on top of it), or send them home.
    fn player_to(&mut self, p: Option<P>) {
        let to = match p { Some(p) => { self.put(p, "stone"); let b = self.at(p); Vec3::new(b.x as f32 + 0.5, b.y as f32 + 1.0, b.z as f32 + 0.5) } None => self.home };
        self.journal.push((self.now(), Act::Player(to)));
        let pl = &mut self.w.player; pl.pos = to; pl.prev = to; pl.vel = Vec3::ZERO;
    }
}

#[test]
fn clock_beats_stops_and_divides() {
    let mut l = Lab::new();
    // beat post on stone, a stop lever (bar grate on a twitch spring beside the post), a divide-by-two stage
    l.put((0, 0, 0), "stone"); l.put((0, 1, 0), "beat_post");
    l.put((0, 0, 1), "twitch_spring"); l.put((0, 1, 1), "bar_grate");
    l.put((3, 0, 1), "hand_lever"); l.wire((1, 0, 1), (2, 0, 1));
    l.wire((1, 1, 0), (2, 1, 0));
    l.put((3, 1, 0), "flip_spring"); l.put((3, 2, 0), "glim_lamp"); l.put((3, 3, 0), "spark_gap"); l.put((4, 3, 0), "spark_wire");
    // lever up: the slack grate holds the reed
    for _ in 0..300 { l.tick(); assert!(!l.live((0, 1, 0)), "post beat while its stop grate was shut"); }
    l.use_block((3, 0, 1));
    l.until(60, "lever throws, grate draws", |l| l.is((0, 1, 1), "bar_grate_drawn"));
    let first = l.until(120, "first beat", |l| l.live((0, 1, 0)));
    let t0 = l.now();
    // a beat is a pulse 10 ticks wide walking down the wire
    l.until(3, "pulse reaches the wire", |l| l.live((2, 1, 0)));
    l.until(14, "post goes out", |l| !l.live((0, 1, 0)));
    let width = l.now() - t0;
    l.until(100, "next beat", |l| l.live((0, 1, 0)));
    let period = l.now() - t0;
    // the divided output: gap closed on every other beat
    let mut edges = Vec::new(); let mut was = l.is((3, 3, 0), "spark_gap_closed");
    for _ in 0..800 { l.tick(); let c = l.is((3, 3, 0), "spark_gap_closed"); if c && !was { edges.push(l.now()); } was = c; }
    let refused = l.refused();
    println!("clock: first beat {first} ticks after the grate drew; pulse width {width}; period {period}; divided rises at {edges:?}; refused {refused}");
    assert_eq!(period, 100, "a beat post on stone beats every 100 ticks");
    assert!((5..=7).contains(&width), "a pulse is six ticks wide, saw {width}");
    assert!(edges.len() >= 3 && edges.windows(2).all(|x| x[1] - x[0] == 200), "flip spring halves the clock: {edges:?}");
    // lever up again: silence
    l.use_block((3, 0, 1));
    l.until(60, "grate shuts", |l| l.is((0, 1, 1), "bar_grate"));
    l.run(15);
    for _ in 0..300 { l.tick(); assert!(!l.live((0, 1, 0)), "post beat after the lever went up"); }
    assert_eq!(l.refused(), 0, "the clock must stay inside its budgets");
}

#[test]
fn memory_cell_sets_holds_and_resets() {
    let mut l = Lab::new();
    // twitch spring, spark gap on it, latch pin on that; set wire y=0, reset wire y=2, output wire y=1
    l.put((4, 0, 4), "twitch_spring"); l.put((4, 1, 4), "spark_gap"); l.put((4, 2, 4), "latch_pin");
    l.wire((5, 0, 4), (6, 0, 4)); l.wire((5, 2, 4), (6, 2, 4)); l.wire((1, 1, 4), (3, 1, 4));
    l.run(250); // longer than any heal rule: an idle cell stays 0
    assert!(l.is((4, 1, 4), "spark_gap") && !l.live((1, 1, 4)));
    l.prod((6, 0, 4));
    let set = l.until(20, "gap closes", |l| l.is((4, 1, 4), "spark_gap_closed"));
    let out = l.until(30, "output live", |l| l.live((1, 1, 4)));
    l.run(1200);
    assert!(l.is((4, 1, 4), "spark_gap_closed") && l.live((1, 1, 4)) && l.live((4, 0, 4)), "the cell must hold a 1 for a minute");
    assert!(!l.live((6, 0, 4)), "the set pulse is long gone");
    l.prod((6, 2, 4));
    let reset = l.until(20, "gap opens", |l| l.is((4, 1, 4), "spark_gap"));
    let dead = l.until(30, "output dead", |l| !l.live((1, 1, 4)) && !l.live((4, 0, 4)));
    l.run(1200);
    assert!(l.is((4, 1, 4), "spark_gap") && !l.live((1, 1, 4)), "the cell must hold a 0 for a minute");
    l.prod((6, 0, 4));
    l.until(20, "sets again", |l| l.is((4, 1, 4), "spark_gap_closed"));
    let refused = l.refused();
    println!("memory: set in {set} ticks, output live {out} later; reset in {reset}, output dead {dead} later; refused {refused}");
    assert_eq!(refused, 0, "the machine must stay inside its budgets");
}

#[test]
fn relay_follows_and_sulk_inverts() {
    let mut l = Lab::new();
    // relay: lever, wire, twitch spring, lamp, gap, output wire
    l.put((0, 1, 0), "hand_lever"); l.wire((1, 1, 0), (2, 1, 0)); l.put((3, 1, 0), "twitch_spring"); l.put((3, 2, 0), "glim_lamp"); l.put((3, 3, 0), "spark_gap"); l.wire((4, 3, 0), (5, 3, 0));
    // inverter, well away: lever, wire, sulk spring, gap, output wire
    l.put((0, 1, 8), "hand_lever"); l.wire((1, 1, 8), (3, 1, 8)); l.put((4, 1, 8), "sulk_spring"); l.put((4, 2, 8), "spark_gap"); l.wire((5, 2, 8), (6, 2, 8));
    let not_init = l.until(140, "an idle sulk spring wakes its gap and the output goes live", |l| l.live((6, 2, 8)));
    assert!(!l.live((5, 3, 0)));
    l.use_block((0, 1, 0)); l.use_block((0, 1, 8));
    let on = l.until(60, "relay output live", |l| l.live((5, 3, 0)) && l.is((3, 2, 0), "glim_lamp_lit"));
    let inv_off = l.until(60, "inverter output dead", |l| !l.live((6, 2, 8)) && l.is((4, 2, 8), "spark_gap"));
    l.run(300);
    assert!(l.live((5, 3, 0)) && !l.live((6, 2, 8)), "levels hold");
    l.use_block((0, 1, 0)); l.use_block((0, 1, 8));
    let off = l.until(60, "relay output dead: it must not latch", |l| !l.live((5, 3, 0)) && l.is((3, 3, 0), "spark_gap") && l.is((3, 2, 0), "glim_lamp"));
    let inv_on = l.until(60, "inverter output live again", |l| l.live((6, 2, 8)));
    l.run(300);
    assert!(!l.live((5, 3, 0)) && l.live((6, 2, 8)), "no oscillation: an inverter with its input low stays on");
    let refused = l.refused();
    println!("relay: on {on}, off {off} ticks after the lever; inverter: starts {not_init}, off {inv_off}, on again {inv_on}; refused {refused}");
    assert_eq!(refused, 0, "the machine must stay inside its budgets");
}

#[test]
fn farm_sows_reaps_and_sows_again() {
    let mut l = Lab::new();
    // 5 x 5 tilled plot at y 4 with one sealed water cell under its middle; crops at y 5; wire overhead at y 6
    let f = |x: i32, z: i32| (2 + x, 2 + z);
    for x in 0..5 { for z in 0..5 { let (a, b) = f(x, z); l.put((a, 4, b), "tilled_soil"); } }
    let (cx, cz) = f(2, 2);
    for p in [(cx, 2, cz), (cx - 1, 3, cz), (cx + 1, 3, cz), (cx, 3, cz - 1), (cx, 3, cz + 1)] { l.put(p, "stone"); }
    l.put((cx, 3, cz), "water");
    let (px, pz) = f(2, 0);
    l.put((px, 4, pz), "clearpane"); l.put((px, 5, pz), "beat_post"); // glass seat: a beat every 600 ticks
    for (x, z) in [(1, 1), (3, 1), (1, 3), (3, 3)] { let (a, b) = f(x, z); l.put((a, 5, b), "seed_drill"); }
    l.put((cx, 5, cz), "reaper_arm");
    for (x, z) in [(2, 0), (2, 1), (2, 2), (2, 3), (1, 1), (3, 1), (1, 3), (3, 3)] { let (a, b) = f(x, z); l.put((a, 6, b), "spark_wire"); }
    let crops: Vec<P> = [(0, 1), (2, 1), (1, 0), (1, 2), (4, 1), (3, 0), (3, 2), (0, 3), (2, 3), (1, 4), (4, 3), (3, 4)].iter().map(|&(x, z)| { let (a, b) = f(x, z); (a, 5, b) }).collect();
    let count = |l: &Lab, key: &str| crops.iter().filter(|p| l.is(**p, key)).count();
    let sown = l.until(40_000, "the drills sow all twelve cells", |l| count(l, "hullgrain_crop") == 12);
    // harvest day: every head ripe at once
    for p in &crops { l.put(*p, "hullgrain_ripe"); }
    let reaped = l.until(6000, "the reaper cuts all twelve", |l| count(l, "hullgrain_ripe") == 0);
    let grain = l.w.ents.list.iter().filter(|e| e.alive && e.stack.thing.key == Sym::new("hullgrain")).map(|e| e.stack.count as u32).sum::<u32>();
    let resown = l.until(40_000, "the drills sow the cut cells again", |l| count(l, "hullgrain_crop") == 12);
    let refused = l.refused();
    println!("farm: bare plot sown in {sown} ticks; twelve ripe heads cut in {reaped} ticks ({} beats), {grain} hullgrain on the ground; resown {resown} ticks later; refused {refused}", reaped.div_ceil(600));
    assert!(reaped <= 4 * 600, "four heads a beat: three beats, {reaped} ticks");
    assert!(grain >= 24, "each ripe head drops at least two hullgrain, found {grain}");
    assert_eq!(refused, 0, "sowing, harvest and resow must stay inside the budgets");
}

#[test]
fn gate_opens_for_folk_and_never_for_wolves() {
    let mut l = Lab::new();
    // gap A = NOT folk; spring B hears gap A's wire on its west face and the fang ward's wire on its north face
    l.put((0, 2, 0), "folk_knocker"); l.wire((1, 2, 0), (2, 2, 0)); l.put((3, 2, 0), "sulk_spring"); l.put((3, 3, 0), "spark_gap");
    l.wire((4, 3, 0), (4, 3, 1)); l.wire((4, 2, 1), (4, 2, 2));
    l.put((2, 2, 4), "fang_ward"); l.wire((3, 2, 4), (5, 2, 4)); l.put((5, 2, 3), "spark_wire");
    l.put((5, 2, 2), "sulk_spring"); l.put((5, 3, 2), "spark_gap"); l.wire((6, 3, 2), (8, 3, 2));
    for x in [7, 8] { l.put((x, 4, 2), "twitch_spring"); l.put((x, 5, 2), "bar_grate"); l.put((x, 6, 2), "bar_grate"); }
    // a doorbell on the ward's own wire (machine 5.8)
    l.put((3, 3, 4), "clapper_bell");
    // a stone cage for the wolf, 4 m from the ward
    for x in 0..3 { for y in 2..6 { for z in 7..10 { l.put((x, y, z), "stone"); } } }
    l.put((1, 3, 8), "air"); l.put((1, 4, 8), "air");
    let bars = |l: &Lab| [(7, 5), (7, 6), (8, 5), (8, 6)].iter().filter(|&&(x, y)| l.is((x, y, 2), "bar_grate_drawn")).count();
    l.run(200);
    assert_eq!(bars(&l), 0, "nobody about: shut");
    let cage = l.at((1, 3, 8));
    let mut wolf = None;
    let mut worst_open = 0; let mut worst_shut = 0;
    for (folk, wolf_near) in [(true, false), (true, true), (false, true), (false, false), (true, false), (false, false), (false, true), (true, true), (true, false), (false, false)] {
        l.player_to(if folk { Some((0, 0, -2)) } else { None });
        match (wolf_near, wolf) {
            (true, None) => { wolf = ws_sim::spawn::spawn_creature(&mut l.w, Sym::new("wolf"), Vec3::new(cage.x as f32 + 0.5, cage.y as f32, cage.z as f32 + 0.5)); assert!(wolf.is_some(), "could not spawn a wolf"); }
            (false, Some(id)) => { l.w.ents.remove(id); wolf = None; }
            _ => {}
        }
        let want = if folk && !wolf_near { 4 } else { 0 };
        let rings = l.sounds.iter().filter(|s| s.1 == Sym::new("bell")).count();
        let took = l.until(160, &format!("folk {folk} wolf {wolf_near}: bars {want}"), |l| bars(l) == want);
        if want == 4 { worst_open = worst_open.max(took); } else { worst_shut = worst_shut.max(took); }
        for _ in 0..160 { l.tick(); assert_eq!(bars(&l), want, "folk {folk} wolf {wolf_near}: the gate must hold its answer"); if let Some(id) = wolf { assert!(l.w.ents.get(id).is_some(), "the caged wolf vanished"); } }
        if wolf_near && wolf.is_some() && l.is((2, 2, 4), "fang_ward_roused") { assert!(l.sounds.iter().filter(|s| s.1 == Sym::new("bell")).count() >= rings, "bell count went down?"); }
    }
    let rings = l.sounds.iter().filter(|s| s.1 == Sym::new("bell")).count();
    let refused = l.refused();
    println!("gate: slowest opening {worst_open} ticks, slowest shutting {worst_shut} ticks; doorbell rang {rings} times for 2 wolf arrivals; refused {refused}");
    assert_eq!(rings, 2, "the doorbell rings once per wolf arrival");
    assert!(worst_shut <= 60, "an open gate must shut within 3 s of a wolf arriving");
    assert_eq!(refused, 0, "the machine must stay inside its budgets");
}

#[test]
fn music_machine_plays_eight_notes_in_time() {
    let mut l = Lab::new();
    l.put((0, 0, 4), "stone"); l.put((0, 1, 4), "beat_post"); l.wire((1, 1, 4), (13, 1, 4));
    let pipe = |l: &mut Lab, p: P, seat: &str| { l.put(p, "tone_pipe"); l.put((p.0, p.1 - 1, p.2), seat); };
    for (k, seat) in [(0, "stone"), (4, "plank"), (8, "clearpane"), (12, "plank")] { pipe(&mut l, (k, 1, 3), seat); }
    for k in [0, 8] { pipe(&mut l, (k, 1, 5), "wool"); }
    l.put((13, 1, 5), "pulse_riser"); l.wire((13, 2, 5), (13, 2, 18));
    for (k, seat) in [(1, "stone"), (5, "clearpane"), (9, "clearpane"), (13, "spark_gap")] { pipe(&mut l, (14, 2, 5 + k), seat); }
    l.run(30); l.sounds.clear();
    l.until(120, "a beat", |l| l.live((0, 1, 4)));
    let n = l.now(); l.run(45);
    let names = ["voice_low", "voice_mid", "voice_high", "bell", "thunk"].map(Sym::new);
    let heard: Vec<(u64, &str)> = l.sounds.iter().filter(|s| names.contains(&s.1)).map(|s| (s.0 - n, s.1.as_str())).collect();
    let refused = l.refused();
    println!("music: heard (ticks after the post nods) {heard:?}; refused {refused}");
    let notes: Vec<(u64, &str)> = heard.iter().copied().filter(|x| x.1 != "thunk").collect();
    assert_eq!(notes.iter().map(|x| x.1).collect::<Vec<_>>(), ["voice_low", "voice_mid", "voice_high", "voice_mid", "voice_low", "voice_high", "voice_high", "bell"]);
    assert!(notes.windows(2).all(|x| x[1].0 - x[0].0 == 4), "notes must be four ticks apart: {notes:?}");
    let thumps: Vec<u64> = heard.iter().filter(|x| x.1 == "thunk").map(|x| x.0).collect();
    assert_eq!(thumps, [notes[0].0, notes[2].0], "drum on beats one and three");
    assert_eq!(refused, 0, "the machine must stay inside its budgets");
}

#[test]
fn lightning_battery_fills_in_a_storm_and_lights_a_lamp() {
    let mut l = Lab::with(WeatherMode::Calm);
    // six spires in a row on top, the funnel straight under the row, four crocks under that, a bus wire, a lamp at the far end
    l.line((0, 19, 0), (5, 19, 0), "storm_spire"); l.put((2, 18, 0), "storm_funnel");
    l.line((1, 17, 0), (4, 17, 0), "strike_crock");
    l.wire((1, 17, 1), (8, 17, 1)); l.put((9, 17, 1), "twitch_spring"); l.put((9, 18, 1), "glim_lamp");
    let full = |l: &Lab| (1..5).filter(|x| l.is((*x, 17, 0), "strike_crock_full")).count();
    // a spark in clear weather only makes the funnel cough
    l.prod((2, 19, 0)); l.run(60);
    assert_eq!(full(&l), 0, "clear weather fills nothing");
    l.weather(WeatherKind::Storm, 40_000);
    assert_eq!(l.w.time.weather, WeatherKind::Storm);
    let mut fills = Vec::new(); let t0 = l.now();
    while full(&l) < 4 { let n = full(&l); l.tick(); if full(&l) > n { fills.push(l.now() - t0); } assert!(l.now() - t0 < 30_000, "storm never filled the crocks: {fills:?}"); assert!(full(&l) <= n + 1, "one strike must fill one crock"); }
    l.weather(WeatherKind::Clear, 40_000);
    l.run(40);
    // uncork the crock farthest from the lamp
    l.use_block((1, 17, 0));
    let t = l.now();
    let lit = l.until(60, "lamp lit", |l| l.is((9, 18, 1), "glim_lamp_lit"));
    let mut handovers = Vec::new(); let mut live = 1;
    loop {
        l.tick();
        let now_live = (1..5).position(|x| l.is((x, 17, 0), "strike_crock_live")).map(|i| i + 1);
        if let Some(k) = now_live && k != live { handovers.push(l.now() - t); live = k; }
        if !l.is((9, 18, 1), "glim_lamp_lit") { break; }
        assert!(l.now() - t < 20_000, "lamp never went out");
    }
    let dark = l.now() - t;
    let refused = l.refused();
    println!("battery: crocks filled at storm ticks {fills:?}; lamp lit {lit} ticks after uncorking, handovers at {handovers:?}, dark at {dark}; refused {refused}");
    assert_eq!(handovers.len(), 3, "each crock hands over to the next");
    assert!(dark > 12_000, "four crocks must light the lamp for over ten minutes without a gap, got {dark}");
    assert!((1..5).all(|x| l.is((x, 17, 0), "strike_crock")), "all four end empty");
    assert_eq!(refused, 0, "the machine must stay inside its budgets");
}

#[test]
fn bread_catapult_throws_a_siege_loaf() {
    let mut l = Lab::new();
    l.line((0, 0, 3), (21, 0, 5), "stone"); // a runway to land on
    l.put((4, 1, 4), "fling_arm"); l.wire((2, 1, 4), (3, 1, 4));
    let a = l.at((5, 1, 4));
    let from = Vec3::new(a.x as f32 + 0.5, a.y as f32 + 0.2, a.z as f32 + 0.5);
    let loaf = l.w.drop_item(from, ItemStack::new(Thing::item(Sym::new("siege_loaf")), 1), Vec3::ZERO).expect("drop");
    l.run(60);
    let rest = l.w.ents.get(loaf).expect("loaf lies there").pos;
    assert!((rest.x - from.x).abs() < 0.3 && (rest.z - from.z).abs() < 0.3, "the loaf should lie where it was put: {rest:?}");
    l.prod((2, 1, 4));
    let (mut apex, mut far, mut airborne, mut landed) = (0.0f32, 0.0f32, 0u64, false);
    for _ in 0..200 {
        l.tick();
        let Some(e) = l.w.ents.get(loaf) else { break };
        let h = e.pos.y - rest.y;
        if h > 0.05 { airborne += 1; apex = apex.max(h); } else if airborne > 0 { landed = true; }
        if !landed { far = far.max(e.pos.x - rest.x); assert!((e.pos.z - rest.z).abs() < 1.0, "the loaf must fly straight away from the arm, z drifted to {}", e.pos.z); }
    }
    let refused = l.refused();
    println!("catapult: loaf flew {far:.1} m east, {apex:.1} m high, {airborne} ticks in the air; refused {refused}");
    assert!(far >= 8.0, "a siege loaf should clear eight metres, flew {far:.1}");
    assert!(apex >= 1.0, "it should arc, apex {apex:.1}");
    assert_eq!(refused, 0, "the machine must stay inside its budgets");
}

#[test]
fn gust_vent_column_lifts_the_player() {
    let mut l = Lab::new();
    // an unpowered sulk spring keeps the column blowing; a lever stops it
    l.put((10, 0, 10), "sulk_spring"); for y in 1..=8 { l.put((10, y, 10), "gust_vent"); }
    l.put((13, 0, 10), "hand_lever"); l.wire((11, 0, 10), (12, 0, 10));
    l.until(400, "the whole column blows", |l| (1..=8).all(|y| l.is((10, y, 10), "gust_vent_blowing")));
    let base = l.at((10, 1, 10));
    let hp = l.w.player.hp;
    let feet = Vec3::new(base.x as f32 + 0.5, base.y as f32, base.z as f32 + 0.5);
    { let p = &mut l.w.player; p.pos = feet; p.prev = feet; p.vel = Vec3::ZERO; }
    let mut at_top = None;
    for n in 1..=160u64 { l.tick(); if l.w.player.pos.y - feet.y >= 8.0 { at_top = Some(n); break; } }
    let (speed, hp_top) = (l.w.player.vel.y, l.w.player.hp);
    l.player_to(None);
    let refused = l.refused();
    println!("lift: the player passed 8 m after {at_top:?} ticks, still rising at {speed:.1} m/s; hp {} -> {}; refused {refused}", hp / 1000, hp_top / 1000);
    assert!(at_top.is_some(), "eight vents should carry the player eight metres");
    assert!(speed < 14.0, "the lift should set the player down, not fire them: {speed:.1} m/s at the top");
    assert!(hp_top >= hp, "the lift must not hurt");
    // lever down: the sulk spring rests the column and the player comes down
    l.use_block((13, 0, 10));
    l.until(200, "the column stops", |l| (1..=8).all(|y| l.is((10, y, 10), "gust_vent")));
    assert_eq!(refused, 0, "the machine must stay inside its budgets");
}

#[test]
fn toss_coil_passes_about_half() {
    let mut l = Lab::new();
    l.wire((0, 1, 0), (1, 1, 0)); l.put((2, 1, 0), "toss_coil"); l.wire((2, 2, 0), (3, 2, 0));
    let mut passed = 0;
    for _ in 0..100 {
        l.prod((0, 1, 0));
        let mut seen = false;
        for _ in 0..30 { l.tick(); seen |= l.live((3, 2, 0)); }
        passed += seen as u32;
    }
    let refused = l.refused();
    println!("toss coil: {passed} of 100 sparks got past the coin; refused {refused}");
    assert!((30..=70).contains(&passed), "about half should pass, got {passed}");
    assert_eq!(refused, 0, "the machine must stay inside its budgets");
}

#[test]
fn slow_match_sets_off_a_thunder_keg() {
    let mut l = Lab::new();
    // lever, wire, flint snapper; ten cells of slow match on a stone shelf; a keg at the end among loam
    l.line((0, 1, 0), (16, 1, 2), "stone");
    l.put((0, 2, 1), "hand_lever"); l.put((1, 2, 1), "spark_wire"); l.put((2, 1, 1), "spark_wire"); l.put((2, 2, 1), "air");
    l.put((1, 2, 1), "spark_wire"); l.put((2, 2, 1), "spark_wire"); l.put((3, 1, 1), "flint_snapper");
    l.line((3, 2, 1), (12, 2, 1), "fuse_cord");
    l.line((12, 2, 0), (16, 5, 2), "loam"); l.put((13, 2, 1), "thunder_keg");
    l.line((3, 2, 1), (12, 2, 1), "fuse_cord");
    let loam = |l: &Lab| { let mut n = 0; for x in 12..=16 { for y in 2..=5 { for z in 0..=2 { if l.is((x, y, z), "loam") { n += 1; } } } } n };
    let before = loam(&l);
    l.run(20);
    l.use_block((0, 2, 1));
    let lit = l.until(60, "the snapper lights the match", |l| l.cell((3, 2, 1)).has(Flag::Burning));
    let boom = l.until(1200, "the keg goes off", |l| !l.is((13, 2, 1), "thunder_keg"));
    l.run(40);
    let after = loam(&l);
    let refused = l.refused();
    println!("blast: match lit {lit} ticks after the lever, keg went {boom} ticks later ({:.1} ticks a cell); loam {before} -> {after}; refused {refused}", boom as f32 / 10.0);
    assert!(boom >= 60, "ten cells of slow match should take seconds, took {boom} ticks");
    assert!(after * 2 < before, "the keg should clear most of the loam round it: {before} -> {after}");
}

#[test]
fn pantry_alarm_rings_when_the_food_goes() {
    let mut l = Lab::new();
    // tally tray beside loam (food), wire, sulk spring with a gap, wire, clapper bell
    l.line((0, 0, 0), (8, 0, 2), "stone");
    l.put((1, 1, 1), "tally_tray"); l.put((1, 1, 0), "loam");
    l.wire((2, 1, 1), (3, 1, 1)); l.put((4, 1, 1), "sulk_spring"); l.put((4, 2, 1), "spark_gap"); l.wire((5, 2, 1), (6, 2, 1)); l.put((7, 2, 1), "clapper_bell");
    let a = l.at((1, 1, 1));
    let pie = l.w.drop_item(Vec3::new(a.x as f32 + 0.5, a.y as f32 + 0.3, a.z as f32 + 0.5), ItemStack::new(Thing::item(Sym::new("bread")), 1), Vec3::ZERO).expect("drop");
    l.until(120, "the tray notices the bread", |l| l.is((1, 1, 1), "tally_tray_laden"));
    l.until(80, "armed: the inverter's gap is open", |l| l.is((4, 2, 1), "spark_gap") && !l.live((6, 2, 1)));
    l.run(200); l.sounds.clear();
    assert!(l.is((1, 1, 1), "tally_tray_laden"), "the tray holds while the bread lies there");
    l.w.ents.remove(pie);
    let rang = l.until(200, "the bell rings", |l| l.sounds.iter().any(|s| s.1 == Sym::new("bell")));
    l.run(300);
    let rings = l.sounds.iter().filter(|s| s.1 == Sym::new("bell")).count();
    let refused = l.refused();
    println!("pantry alarm: bell {rang} ticks after the bread went; rang {rings} time(s); refused {refused}");
    assert_eq!(rings, 1, "one theft, one ring");
    assert_eq!(refused, 0, "the machine must stay inside its budgets");
}

#[test]
fn rain_drum_on_metal_calls_a_storm() {
    let mut l = Lab::with(WeatherMode::Calm);
    l.put((2, 0, 0), "spark_gap"); l.put((2, 1, 0), "rain_drum"); l.wire((0, 1, 0), (1, 1, 0));
    l.put((6, 0, 6), "stone"); l.put((6, 1, 6), "rain_drum"); l.wire((4, 1, 6), (5, 1, 6));
    l.run(30);
    assert_eq!(l.w.time.weather, WeatherKind::Clear);
    l.prod((0, 1, 0));
    let took = l.until(20, "the drum on metal calls a storm", |l| l.w.time.weather == WeatherKind::Storm);
    // the second drum, on stone, would call rain: but the two share one section and its lane was just emptied
    l.prod((4, 1, 6)); l.run(20);
    println!("rain drum: storm {took} ticks after the spark; a second drum in the same section right after: weather {:?}", l.w.time.weather);
    assert_eq!(l.w.time.weather, WeatherKind::Storm, "the first call emptied the section's lane; the second drum must be refused");
}

#[test]
fn drover_horn_moves_a_woolback() {
    let mut l = Lab::new();
    l.line((0, 0, 0), (21, 0, 8), "stone"); // a paddock in the air
    l.put((2, 1, 4), "drover_horn"); l.wire((0, 1, 4), (1, 1, 4));
    let a = l.at((6, 1, 4));
    let sheep = ws_sim::spawn::spawn_creature(&mut l.w, Sym::new("woolback"), Vec3::new(a.x as f32 + 0.5, a.y as f32, a.z as f32 + 0.5)).expect("woolback");
    l.run(60);
    let horn = l.at((2, 1, 4)); let horn = Vec3::new(horn.x as f32 + 0.5, horn.y as f32, horn.z as f32 + 0.5);
    let Some(before) = l.w.ents.get(sheep).map(|e| e.pos.distance(horn)) else { panic!("the woolback vanished") };
    l.prod((0, 1, 4));
    let mut far = before;
    for _ in 0..120 { l.tick(); if let Some(e) = l.w.ents.get(sheep) { far = far.max(e.pos.distance(horn)); } }
    println!("drover horn: woolback {before:.1} m from the horn before the blast, {far:.1} m at its farthest in the next 6 s");
    assert!(far - before >= 4.0, "the woolback should run from the horn: {before:.1} -> {far:.1}");
}

#[test]
fn kick_plate_throws_the_player_and_catches_them() {
    let mut l = Lab::new();
    l.put((4, 0, 4), "sulk_spring"); l.put((4, 1, 4), "kick_plate"); // an idle sulk spring keeps the plate cocked
    l.until(140, "the plate cocks", |l| l.is((4, 1, 4), "kick_plate_cocked"));
    let hp = l.w.player.hp;
    l.player_to(Some((4, 1, 4))); // player_to puts stone there: put the plate back under the player's feet
    l.put((4, 1, 4), "kick_plate_cocked");
    let floor = l.w.player.pos.y;
    let (mut apex, mut flights, mut up) = (0.0f32, 0, false);
    for _ in 0..200 { l.tick(); let h = l.w.player.pos.y - floor; apex = apex.max(h); if h > 1.0 && !up { flights += 1; up = true; } else if h < 0.2 { up = false; } }
    let hp_after = l.w.player.hp;
    l.player_to(None);
    println!("kick plate: the player went {apex:.1} m up, {flights} flights in 10 s, hp {} -> {}", hp / 1000, hp_after / 1000);
    assert!((2.5..=4.0).contains(&apex), "a kick should clear a wall and stay under the 3.5 m that starts to hurt: {apex:.1} m");
    assert!(hp_after >= hp, "being kicked again and again must not hurt");
}

/// Not a machine: what the quiet valley itself is refused, for docs/INTEGRATION.md.
#[test]
fn background_refusals_of_a_quiet_valley() {
    let mut l = Lab::new();
    let s0 = *l.w.rules.stats();
    l.run(30_000);
    let s = *l.w.rules.stats();
    let reg = l.w.reg.clone();
    let mut tired = Vec::new();
    for (bi, d) in reg.blocks.iter().enumerate().skip(1) { for j in 0..d.rules.len() { let uid = rng::hash2(rng::hash2(1, d.key.stable_hash()), j as u64); if let Some(b) = l.w.rules.0.bucket(uid) && (b.fatigue > 0 || b.runaway) { tired.push(format!("{} rule {j} fatigue {}{}", d.key, b.fatigue, if b.runaway { " RUNAWAY" } else { "" })); } let _ = bi; } }
    tired.truncate(12);
    println!("quiet valley, 30 000 ticks, no machine: refused by rule bucket {}, by section lane {}, by global {}; runaways {}; tired rules: {tired:?}", s.denied_rule - s0.denied_rule, s.denied_region - s0.denied_region, s.denied_global - s0.denied_global, s.runaways);
}

#[test]
fn truth_seat_throws_whoever_sat_through_a_lie() {
    let mut l = Lab::new();
    // listening shell on wood (hears only `lied`), dawdle spring beside it under the kick plate, clapper bell on the shell
    l.put((0, 0, 0), "plank"); l.put((0, 1, 0), "listening_shell"); l.put((1, 1, 0), "dawdle_spring"); l.put((1, 2, 0), "kick_plate"); l.put((0, 2, 0), "clapper_bell");
    l.run(30);
    l.stand_on((1, 2, 0));
    let floor = l.w.player.pos.y;
    // the truth, a village bell and a frightened herd: the seat does nothing
    for said in ["bell_rung", "herd_panic", "feud_open"] {
        l.signal((4, 1, 3), said);
        for _ in 0..60 { l.tick(); assert!(l.is((1, 2, 0), "kick_plate") && l.w.player.pos.y - floor < 0.3, "the seat moved at `{said}`"); }
    }
    assert!(!l.sounds.iter().any(|s| s.1 == Sym::new("bell")), "the bell rang with nobody lying");
    l.signal((4, 1, 3), "lied");
    let cocked = l.until(20, "the seat cocks", |l| l.is((1, 2, 0), "kick_plate_cocked"));
    let (mut apex, mut held) = (0.0f32, 0u64);
    for n in 1..=400u64 { l.tick(); apex = apex.max(l.w.player.pos.y - floor); if l.is((1, 2, 0), "kick_plate_cocked") { held = n; } }
    let rings = l.sounds.iter().filter(|s| s.1 == Sym::new("bell")).count();
    let hp = l.w.player.hp;
    l.player_to(None);
    let refused = l.refused();
    println!("truth seat: cocked {cocked} ticks after the lie, bell rang {rings} time(s), sitter thrown {apex:.1} m, seat cocked for {held} ticks; refused {refused}");
    assert_eq!(rings, 1, "one lie, one ring");
    assert!(apex >= 2.5, "the liar should leave the seat: {apex:.1} m");
    assert!((100..=260).contains(&held), "the dawdle spring holds the seat 5 to 10 s and lets go: {held}");
    assert!(l.is((1, 2, 0), "kick_plate") && hp > 0);
    assert_eq!(refused, 0, "the machine must stay inside its budgets");
}

#[test]
fn knock_knock_door_wants_the_right_order() {
    let mut l = Lab::new();
    l.put((0, 0, 0), "knock_stone"); l.put((1, 0, 0), "spark_wire");                                          // A
    l.put((2, 0, 0), "twitch_spring"); l.put((2, 1, 0), "spark_gap"); l.put((2, 2, 0), "latch_pin");           // cell 1
    l.wire((3, 1, 0), (4, 1, 0)); l.put((5, 1, 0), "twitch_spring"); l.put((5, 2, 0), "bar_grate");            // valve
    l.put((5, 2, 1), "pulse_riser"); l.put((6, 2, 1), "spark_wire"); l.put((7, 2, 1), "knock_stone");          // B
    l.wire((5, 3, 1), (5, 3, 3)); l.put((5, 3, 4), "twitch_spring"); l.put((5, 4, 4), "spark_gap"); l.put((5, 5, 4), "latch_pin"); // cell 2
    l.wire((6, 4, 4), (7, 4, 4)); l.put((8, 4, 4), "twitch_spring"); l.put((8, 5, 4), "bar_grate"); l.put((8, 6, 4), "bar_grate"); // the door
    l.wire((1, 2, 0), (1, 2, 4)); l.wire((1, 3, 4), (1, 5, 4)); l.wire((2, 5, 4), (4, 5, 4)); l.put((0, 2, 2), "knock_stone"); // D touches both pins
    let (a, b, d) = ((0, 0, 0), (7, 2, 1), (0, 2, 2));
    let open = |l: &Lab| l.is((8, 5, 4), "bar_grate_drawn") && l.is((8, 6, 4), "bar_grate_drawn");
    let shut = |l: &Lab| l.is((8, 5, 4), "bar_grate") && l.is((8, 6, 4), "bar_grate");
    l.run(250);
    let mut log = String::new();
    // each step: knock, wait three seconds, the door must be as stated and stay so
    for (knock, name, want) in [(b, "B", false), (a, "A", false), (b, "B", true), (d, "D", false), (b, "B", false), (a, "A", false), (d, "D", false), (b, "B", false), (a, "A", false), (a, "A", false), (b, "B", true), (b, "B", true), (d, "D", false)] {
        l.use_block(knock); l.run(60);
        log += &format!("{name}:{} ", if open(&l) { "open" } else { "shut" });
        assert!(if want { open(&l) } else { shut(&l) }, "after knocks {log}the door should be {}", if want { "open" } else { "shut" });
    }
    let refused = l.refused();
    println!("knock-knock door: {log}; refused {refused}");
    assert_eq!(refused, 0, "the machine must stay inside its budgets");
}

#[test]
fn garden_waters_warms_and_guards() {
    let mut l = Lab::new();
    // two rows of twenty hullgrain on tilled soil, misted; the first row has a hot bed on a sulk spring beside every plant
    for x in 0..20 {
        for z in [2, 10] { l.put((x, 4, z), "tilled_soil"); l.put((x, 5, z), "hullgrain_crop"); }
        l.put((x, 4, 3), "sulk_spring"); l.put((x, 5, 3), "hot_bed");
    }
    for x in [2, 8, 14, 19] { for z in [1, 11] { l.put((x, 3, z), "sulk_spring"); l.put((x, 4, z), "mist_head"); } }
    // a dry plot with no water in reach
    for x in 0..5 { for z in 16..21 { l.put((x, 4, z), "tilled_soil"); } }
    l.until(300, "idle sulk springs start every bed and mist head", |l| (0..20).all(|x| l.is((x, 5, 3), "hot_bed_warm")) && [2, 8, 14, 19].iter().all(|&x| l.is((x, 4, 1), "mist_head_wet") && l.is((x, 4, 11), "mist_head_wet")));
    let t0 = l.now();
    let (mut bed, mut plain) = (vec![0u64; 20], vec![0u64; 20]);
    while (bed.iter().chain(&plain).any(|t| *t == 0)) && l.now() - t0 < 200_000 {
        l.tick();
        if l.now() % 20 == 0 { for x in 0..20 { if bed[x] == 0 && l.is((x as i32, 5, 2), "hullgrain_ripe") { bed[x] = l.now() - t0; } if plain[x] == 0 && l.is((x as i32, 5, 10), "hullgrain_ripe") { plain[x] = l.now() - t0; } } }
    }
    assert!(bed.iter().chain(&plain).all(|t| *t > 0), "every head should ripen inside eight days");
    let day = l.w.settings.ticks_per_day() as f64;
    let mean = |v: &[u64]| v.iter().sum::<u64>() as f64 / v.len() as f64 / day;
    let soil = (0..20).filter(|x| l.is((*x, 4, 2), "tilled_soil") && l.is((*x, 4, 10), "tilled_soil")).count();
    let dry = (0..5).flat_map(|x| (16..21).map(move |z| (x, 4, z))).filter(|p| l.is(*p, "tilled_soil")).count();
    // the guard: a woolback stepping on the border plate sets off the horn
    l.line((0, 12, 14), (16, 12, 20), "stone");
    l.put((4, 13, 17), "tread_plate"); l.wire((5, 13, 17), (6, 13, 17)); l.put((7, 13, 17), "drover_horn");
    let a = l.at((4, 13, 17)); let plate = Vec3::new(a.x as f32 + 0.5, a.y as f32, a.z as f32 + 0.5);
    let sheep = ws_sim::spawn::spawn_creature(&mut l.w, Sym::new("woolback"), plate).expect("woolback");
    let mut far = 0.0f32;
    for _ in 0..160 { l.tick(); if let Some(e) = l.w.ents.get(sheep) { far = far.max(e.pos.distance(plate)); } }
    let horn = l.sounds.iter().filter(|s| s.1 == Sym::new("voice_low")).count();
    println!("garden: hullgrain beside a hot bed ripened in {:.2} days, without in {:.2}; misted soil still tilled {soil} of 20 pairs, dry plot {dry} of 25 after {:.1} days; a woolback on the border plate ran {far:.1} m (horn sounded {horn} times)", mean(&bed), mean(&plain), (l.now() - t0) as f64 / day);
    assert!(mean(&bed) < 0.92 * mean(&plain), "hot beds should bring the harvest forward");
    assert_eq!(soil, 20, "misted soil must stay tilled");
    assert!(dry <= 8, "a dry plot should mostly go back to loam, {dry} of 25 left");
    assert!(horn >= 1 && far >= 4.0, "the border plate should sound the horn and the woolback should leave: {far:.1} m");
}
