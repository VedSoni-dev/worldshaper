//! The Director against the real World: three scripted ways of playing for five simulated hours, and the story each leaves in the book.
//! Usage: scripts/cargo-lock.sh run --release -p ws-sim --example director_story -- [settler|delver|sage|all] [hours=5] [--seed N] [--kind Gentle] [--quiet] [--laws]
//! `--laws` runs every law body of the Director's library in the real rule engine and reports what each one did.
//! The player acts through Commands only (Teleport for travel); the pack is refilled directly, like a kit.
use glam::Vec3;
use std::collections::BTreeMap;
use ws_law::director::{compose, defs};
use ws_sim::World;
use ws_types::*;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Do { Idle, Fell, Replant, Mine, Build, Hunt, Gift, Feed, Trade, Preach, Cast, Create, Farm, Burn, Water, Die, Away, Mend }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Style { Settler, Delver, Sage }
impl Style {
    /// Weighted habits. Each session (2.5 minutes) draws one.
    fn habits(self) -> &'static [(Do, u32)] {
        match self {
            Style::Settler => &[(Do::Fell, 4), (Do::Build, 4), (Do::Replant, 2), (Do::Farm, 3), (Do::Gift, 3), (Do::Feed, 3), (Do::Trade, 2), (Do::Mend, 2), (Do::Idle, 1)],
            Style::Delver => &[(Do::Hunt, 6), (Do::Mine, 6), (Do::Die, 1), (Do::Away, 2), (Do::Burn, 2), (Do::Build, 1), (Do::Fell, 1)],
            Style::Sage => &[(Do::Preach, 5), (Do::Cast, 5), (Do::Create, 3), (Do::Gift, 1), (Do::Trade, 2), (Do::Water, 2), (Do::Burn, 1), (Do::Mend, 1), (Do::Idle, 1)],
        }
    }
}
const SESSION: u64 = 3000;
const SLOT_AXE: u8 = 0; const SLOT_PICK: u8 = 1; const SLOT_BLADE: u8 = 2; const SLOT_BLOCK: u8 = 3; const SLOT_FOOD: u8 = 4; const SLOT_SEED: u8 = 5; const SLOT_SAPLING: u8 = 6; const SLOT_FIRE: u8 = 7; const SLOT_WATER: u8 = 8;

struct Bot { style: Style, seed: u64, home: Vec3, doing: Do, session: u64, target: Option<BlockPos>, prey: EntityId, step: u64, spells: Vec<Sym>, counts: BTreeMap<&'static str, u32>, said: usize, yaw: f32 }
impl Bot {
    fn new(style: Style, seed: u64) -> Bot { Bot { style, seed, home: Vec3::ZERO, doing: Do::Idle, session: u64::MAX, target: None, prey: EntityId::NONE, step: 0, spells: vec![], counts: BTreeMap::new(), said: 0, yaw: 0.0 } }
    fn tool(key: &str) -> ItemStack { let mut s = ItemStack::new(Thing::item(Sym::new(key)), 1); s.material = Sym::new("harrow"); s }
    /// The pack a prepared player would carry. Refilled so a five-hour script never runs dry.
    fn kit(&self, w: &mut World) {
        let s = &mut w.inv.slots;
        s[SLOT_AXE as usize] = Self::tool("axe"); s[SLOT_PICK as usize] = Self::tool("pick"); s[SLOT_BLADE as usize] = Self::tool("blade");
        s[SLOT_BLOCK as usize] = ItemStack::new(Thing::block(sym!("plank")), 64); s[SLOT_FOOD as usize] = ItemStack::new(Thing::item(sym!("bread")), 32);
        s[SLOT_SEED as usize] = ItemStack::new(Thing::item(sym!("hullgrain_seed")), 64); s[SLOT_SAPLING as usize] = ItemStack::new(Thing::block(sym!("paleleaf_sapling")), 64);
        s[SLOT_FIRE as usize] = ItemStack::new(Thing::item(sym!("striker")), 1); s[SLOT_WATER as usize] = ItemStack::new(Thing::item(sym!("water_bucket")), 1);
        for (i, k) in ["hullgrain", "raw_meat", "torch", "cairn", "fence", "door"].iter().enumerate() { let key = Sym::new(k); let t = if w.reg.block_ix.contains_key(&key) { Thing::block(key) } else { Thing::item(key) }; s[9 + i] = ItemStack::new(t, 32); }
        w.inv.touch();
        if w.player.hp > 0 { w.player.food = w.player.food.max(60_000); }
    }
    fn aim(w: &World, at: Vec3) -> (f32, f32) { let d = at - w.player.eye_pos(); let l = d.length().max(0.001); ((d.x).atan2(-d.z), (d.y / l).asin()) }
    fn look(out: &mut Vec<Command>, yaw: f32, pitch: f32, forward: f32) { out.push(Command::Move(MoveInput { dir: [0.0, forward], yaw, pitch, jump: false, sprint: false, crouch: false, rise: 0.0 })); }
    /// Real ground under a spot: below any canopy, so the player never arrives on top of a tree.
    fn ground(w: &World, x: i32, z: i32) -> Option<i32> { let mut y = w.height_at(x, z)?; while y > 1 { let d = w.def_at(BlockPos::new(x, y - 1, z)); if w.solid(BlockPos::new(x, y - 1, z)) && !d.tags.contains(&sym!("leaf")) && !d.tags.contains(&sym!("trunk")) { break; } y -= 1; } Some(y) }
    fn go(w: &World, out: &mut Vec<Command>, x: f32, z: f32) { let y = Self::ground(w, x.floor() as i32, z.floor() as i32).map(|y| y as f32 + 0.05).unwrap_or(w.player.pos.y + 2.0); out.push(Command::Teleport { x, y, z }); }
    fn note(&mut self, what: &'static str) { *self.counts.entry(what).or_default() += 1; }
    /// Nearest block within r that passes the test, searched in rings so the nearest wins.
    fn find_block(w: &World, r: i32, ok: impl Fn(&BlockDef) -> bool) -> Option<BlockPos> {
        let p = BlockPos::from_vec(w.player.pos); let mut best: Option<(i64, BlockPos)> = None;
        for dx in -r..=r { for dz in -r..=r {
            let Some(top) = w.height_at(p.x + dx, p.z + dz) else { continue };
            for y in (top - 12).max(1)..=top { let q = BlockPos::new(p.x + dx, y, p.z + dz); if ok(w.def_at(q)) { let d = q.dist2(p); if best.is_none_or(|b| d < b.0) { best = Some((d, q)); } break; } }
        } }
        best.map(|b| b.1)
    }
    fn nearest(w: &World, r: f32, ok: impl Fn(&ws_sim::world::Entity) -> bool) -> Option<EntityId> {
        let p = w.player.pos; let mut best: Option<(f32, EntityId)> = None;
        w.ents.for_near(p, r, |_, e| { if e.alive && ok(e) { let d = e.pos.distance_squared(p); if best.is_none_or(|b| d < b.0 || (d == b.0 && e.id < b.1)) { best = Some((d, e.id)); } } });
        best.map(|b| b.1)
    }
    fn villager(&self, w: &World, nth: usize) -> Option<EntityId> { let mut v: Vec<EntityId> = w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Villager).map(|e| e.id).collect(); v.sort(); if v.is_empty() { None } else { Some(v[nth % v.len()]) } }
    fn beside(w: &World, out: &mut Vec<Command>, who: EntityId, d: f32) -> Option<Vec3> { let p = w.ents.get(who)?.pos; if p.distance(w.player.pos) > d + 1.5 { Self::go(w, out, p.x + d, p.z); } Some(p) }

    fn play(&mut self, w: &World, out: &mut Vec<Command>) {
        out.clear(); let t = w.tick; let p = w.player.pos;
        if w.player.dead { if t.is_multiple_of(40) { out.push(Command::Respawn); self.note("deaths"); } return; }
        let session = t / SESSION;
        if session != self.session {
            self.session = session; self.target = None; self.prey = EntityId::NONE; self.step = 0; out.push(Command::Dig(false));
            let habits = self.style.habits(); let w8: Vec<u32> = habits.iter().map(|h| h.1).collect();
            self.doing = habits[Rng::new(self.seed, session, 7, 1).weighted(&w8).unwrap_or(0)].0;
            // Work happens at home or in the country around it; talk happens in the village.
            let place = match self.doing { Do::Gift | Do::Trade | Do::Preach | Do::Mend => None, Do::Away => Some((self.home.x + 900.0, self.home.z + 700.0)), Do::Hunt => Some((self.home.x - 90.0, self.home.z + 60.0)), Do::Mine => Some((self.home.x + 40.0, self.home.z - 50.0)), Do::Fell | Do::Replant | Do::Burn => Some((self.home.x + 70.0, self.home.z + 40.0)), Do::Cast | Do::Create => Some((self.home.x - 30.0, self.home.z - 40.0)), _ => Some((self.home.x, self.home.z)) };
            match place { Some((x, z)) => Self::go(w, out, x, z), None => if let Some(v) = self.villager(w, 0).and_then(|v| w.ents.get(v)) { Self::go(w, out, v.pos.x + 2.0, v.pos.z) } }
            return;
        }
        self.step += 1; let s = self.step;
        match self.doing {
            Do::Idle => Self::look(out, 0.0, 0.0, 0.0),
            Do::Away => { Self::look(out, 0.7, 0.0, 1.0); }
            // Farming alternates: sow for a while, then cut what is ripe.
            Do::Farm if s % 600 <= 300 => { if s.is_multiple_of(12) { self.yaw += 0.37; out.push(Command::SelectSlot(SLOT_SEED)); Self::look(out, self.yaw, -0.75, if s.is_multiple_of(96) { 1.0 } else { 0.0 }); out.push(Command::Use); } }
            Do::Fell | Do::Mine | Do::Farm => {
                // Hold the tool on one block until it is gone, then find the next.
                let fell = self.doing == Do::Fell; let farm = self.doing == Do::Farm;
                if self.target.is_none_or(|q| w.get_cell(q).is_air()) || s.is_multiple_of(400) {
                    out.push(Command::Dig(false));
                    self.target = if fell { Self::find_block(w, 24, |d| d.tags.contains(&sym!("trunk"))) } else if farm { Self::find_block(w, 8, |d| d.tags.contains(&sym!("ripe"))) } else { let q = BlockPos::from_vec(p).down(); (q.y > 24 && !w.player.in_water).then_some(q) };
                    match self.target { Some(q) if fell || farm => { Self::go(w, out, q.x as f32 + 1.6, q.z as f32 + 0.5); self.note(if fell { "trees found" } else { "crops cut" }); } None if fell => Self::go(w, out, p.x + 37.0, p.z + 11.0), None if !farm => Self::go(w, out, p.x + 6.0, p.z + 3.0), _ => {} }
                    return;
                }
                let q = self.target.unwrap(); let (yaw, pitch) = Self::aim(w, q.center());
                out.push(Command::SelectSlot(if fell { SLOT_AXE } else if farm { SLOT_BLADE } else { SLOT_PICK })); Self::look(out, yaw, pitch, 0.0); out.push(Command::Dig(true));
            }
            Do::Replant => { if s.is_multiple_of(20) { self.yaw += 0.9; out.push(Command::SelectSlot(SLOT_SAPLING)); Self::look(out, self.yaw, -0.6, 0.0); out.push(Command::Place); } }
            Do::Build => { if s.is_multiple_of(6) { self.yaw += 0.21; out.push(Command::SelectSlot(SLOT_BLOCK)); Self::look(out, self.yaw, -0.55 + ((s / 180) % 3) as f32 * 0.25, 0.0); out.push(Command::Place); } }
            Do::Hunt => {
                if w.ents.get(self.prey).is_none() { self.prey = Self::nearest(w, 56.0, |e| e.kind == EntKind::Creature && e.owner.is_none()).unwrap_or(EntityId::NONE); if self.prey.is_none() { if s.is_multiple_of(100) { Self::go(w, out, p.x - 45.0, p.z + 20.0); } return; } }
                let Some(at) = Self::beside(w, out, self.prey, 1.2) else { return };
                let c = w.ents.get(self.prey).map(|e| e.center()).unwrap_or(at); let (yaw, pitch) = Self::aim(w, c);
                out.push(Command::SelectSlot(SLOT_BLADE)); Self::look(out, yaw, pitch, 0.0); if s.is_multiple_of(8) { out.push(Command::Attack); }
            }
            Do::Gift | Do::Trade | Do::Preach | Do::Mend => {
                // One favourite gets most of it; that is what makes neighbours talk.
                let nth = match self.doing { Do::Gift => if (s / 900).is_multiple_of(4) { 2 } else { 0 }, Do::Trade => 3, Do::Mend => (s / 300) as usize, _ => (s / 600) as usize };
                let Some(v) = self.villager(w, nth) else { return }; let Some(at) = Self::beside(w, out, v, 2.0) else { return };
                let (yaw, pitch) = Self::aim(w, at + Vec3::Y); Self::look(out, yaw, pitch, 0.0);
                if s.is_multiple_of(240) { match self.doing {
                    Do::Gift | Do::Mend => { out.push(Command::Give { to: v, slot: SLOT_FOOD, count: 1 }); self.note("gifts"); if self.doing == Do::Mend { out.push(Command::Say { to: v, words: "I am sorry. It was my fault, and I will put it right.".into() }); } }
                    Do::Trade => { out.push(Command::Trade { with: v, offer: SLOT_BLOCK, count: 8, want: Thing::item(sym!("bread")) }); self.note("trades"); }
                    _ => { const CLAIMS: [&str; 6] = ["The moon is a god and it watches the valley.", "The river is sacred. Do not foul it.", "Wolves are our friends if we feed them.", "The old well is cursed.", "The moon is a god, I have seen it.", "The moon is only a stone. I was wrong about it."]; out.push(Command::Say { to: v, words: CLAIMS[self.said % CLAIMS.len()].into() }); self.said += 1; self.note("claims"); }
                } }
            }
            Do::Feed => {
                if w.ents.get(self.prey).is_none() || s.is_multiple_of(500) { self.prey = Self::nearest(w, 64.0, |e| e.kind == EntKind::Creature && !e.props.has(Prop::Aggressive)).unwrap_or(EntityId::NONE); if self.prey.is_none() { if s.is_multiple_of(100) { Self::go(w, out, p.x + 30.0, p.z - 25.0); } return; } }
                if Self::beside(w, out, self.prey, 1.5).is_some() && s.is_multiple_of(100) { out.push(Command::Give { to: self.prey, slot: 9, count: 1 }); self.note("feedings"); }
            }
            Do::Cast => { if s.is_multiple_of(50) && !self.spells.is_empty() { self.yaw += 0.5; Self::look(out, self.yaw, -0.3, 0.0); out.push(Command::Cast { spell: self.spells[(s / 50) as usize % self.spells.len()] }); self.note("casts"); } }
            Do::Create => { const IDEAS: [&str; 5] = ["a hen made of glass that glows", "a small stone that hums", "a moss that tastes of honey", "a tiny woolback with wings", "a lantern flower that follows the sun"]; if s % 450 == 60 { out.push(Command::Describe { words: IDEAS[(self.session as usize + (s / 450) as usize) % IDEAS.len()].into() }); self.note("descriptions"); } }
            Do::Burn => { if s.is_multiple_of(300) { self.yaw += 1.1; out.push(Command::SelectSlot(SLOT_FIRE)); Self::look(out, self.yaw, -0.9, 0.0); out.push(Command::Use); self.note("fires"); } else if s % 300 == 150 { Self::go(w, out, p.x + 9.0, p.z - 7.0); } }
            Do::Water => { if s.is_multiple_of(30) { self.yaw += 0.7; out.push(Command::SelectSlot(SLOT_WATER)); Self::look(out, self.yaw, -0.8, if s.is_multiple_of(240) { 1.0 } else { 0.0 }); out.push(Command::Use); } }
            Do::Die => { if s == 40 { out.push(Command::Teleport { x: p.x, y: p.y + 45.0, z: p.z }); } }
        }
    }
}

struct Run { style: Style, w: World, bot: Bot, seen: BTreeMap<String, u32>, ops: BTreeMap<&'static str, u32> }
fn play(style: Style, hours: u64, seed: u64, kind: DirectorKind, quiet: bool) -> Run {
    // Powers are given from the start: the script plays someone who already knows how to cast and to make.
    let mut s = WorldSettings { director: kind, ai_enabled: false, powers: Powers::Given, ..Default::default() }; if seed != 0 { s.seed = seed; s.classic_valley = false; }
    let mut w = World::new(s, &PlayerProfile::default()); let mut bot = Bot::new(style, seed ^ style as u64); let mut cmds = Vec::new(); let mut seen: BTreeMap<String, u32> = BTreeMap::new();
    let t0 = std::time::Instant::now(); let ticks = hours * 72_000; let mut worst = 0u128;
    for i in 0..ticks {
        while !w.ready() { w.pump_sync(); }
        if i == 0 { bot.home = w.player.pos; let reg = w.reg.clone(); bot.spells = reg.spells.iter().take(6).map(|s| s.key).collect(); for k in &bot.spells { if let Some(sp) = reg.spell(*k) { cmds.push(Command::LearnSpell { spell: sp.clone() }); } } w.advance(&cmds); continue; }
        if i % 600 == 1 { bot.kit(&mut w); }
        bot.play(&w, &mut cmds);
        let t = std::time::Instant::now(); w.advance(&cmds); worst = worst.max(t.elapsed().as_micros());
        for e in w.events_this_tick() { if e.actor == EntityId::PLAYER || matches!(e.kind, EventKind::LawBorn { .. } | EventKind::LawChanged { .. } | EventKind::ConvictionSpread { .. } | EventKind::PlayerDied { .. }) { let name = format!("{:?}", e.kind); let name = name.split([' ', '(', '{']).next().unwrap_or("").to_string(); *seen.entry(name).or_default() += 1;  if let EventKind::PlayerDied { kind } = &e.kind { *seen.entry(format!("died of {kind:?} while {:?}", bot.doing)).or_default() += 1; } } }
        if !quiet && w.tick.is_multiple_of(36_000) { eprintln!("   {:?} {:>3} min: {} entries, {} laws, {} live events, tension {}, {:.0} s", style, w.tick / 1200, w.law.history.len(), w.law.laws.len(), w.director.instances.len(), w.director.tension(), t0.elapsed().as_secs_f64()); }
    }
    eprintln!("{style:?}: {ticks} ticks in {:.0} s, worst tick {:.1} ms", t0.elapsed().as_secs_f64(), worst as f64 / 1000.0);
    Run { style, w, bot, seen, ops: BTreeMap::new() }
}

fn clock(tick: u64, day: u64) -> String { let m = (tick % day) * 1440 / day; let c = (m + 360) % 1440; format!("day {} {:02}:{:02}", (tick + day / 4) / day + 1, c / 60, c % 60) }
fn report(r: &Run) {
    let w = &r.w; let lib = defs::library(); let day = w.settings.ticks_per_day();
    println!("\n================ {:?} under {} ================", r.style, w.settings.director.label());
    println!("what the player did (events seen): {:?}", r.seen); println!("what the script tried: {:?}", r.bot.counts);
    let mine: std::collections::BTreeSet<&str> = lib.grammar.keys().map(|k| k.as_str()).collect(); let _ = mine;
    for e in w.law.history.iter().filter(|e| !matches!(e.cause.kind, CauseKind::Origin | CauseKind::Setting)) {
        println!("[{}] {:<9} {}\n      {}", clock(e.tick, day), e.kind.label(), e.title, e.text);
        if let Some(b) = &e.believed { println!("      they say: {b}"); }
        if !matches!(e.kind, EntryKind::Omen | EntryKind::Rumor) && !e.cause.line.is_empty() { println!("      because: {} {:?}", e.cause.line, e.cause.counts); }
    }
    let d = &w.director; let mut by: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
    for (t, s) in lib.templates.iter().zip(&d.stats) { if s.total > 0 { let k = by.entry(t.kind.name()).or_default(); k.0 += s.total as u32; k.1 += 1; } }
    let fired: Vec<String> = lib.templates.iter().zip(&d.stats).filter(|(_, s)| s.total > 0).map(|(t, s)| format!("{} x{}", t.id, s.total)).collect();
    let total: u32 = by.values().map(|v| v.0).sum();
    println!("-- Director seeded {total} events {by:?} (kind: events, distinct templates); legends {} %", by.get("Legend").map(|v| v.0 * 100 / total.max(1)).unwrap_or(0));
    println!("-- templates: {}", fired.join(", "));
    println!("-- laws: {} ({} from the Director, {} live), species made {}, feuds live {}, title {:?}, book {} entries", w.law.laws.len(), w.law.laws.iter().filter(|l| l.tags.contains(&sym!("director"))).count(), w.law.laws.iter().filter(|l| l.tags.contains(&sym!("director")) && matches!(l.status, LawStatus::Active | LawStatus::Locked)).count(), d.species_made, d.feuds().len(), d.player_title(), w.law.history.len());
    // The Director names the authored villagers by the order they were born in. Check that against where each one lives.
    let people = &ws_content::content().villagers; let first = d.first_villager;
    let (mut right, mut all) = (0, 0);
    for e in w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Villager) { if let Some(v) = people.get(e.id.0.wrapping_sub(first) as usize) { all += 1; if e.brain.home == BlockPos::new(v.home.0, v.home.1, v.home.2) { right += 1; } } }
    println!("-- villager names by birth order: {right} of {all} authored villagers match their homes; strangers brought {}", d.strangers);
    let _ = &r.ops;
}

/// Every law body of the Director's library, enacted in a real World where its trigger can fire, with what changed.
fn laws() {
    let lib = defs::library();
    println!("law body                 enacted  rule firings in 1200 ticks (engine counter, against the same world without the law)");
    for src in &lib.laws {
        let run = |with: bool| -> (bool, u64, u64) {
            let mut w = World::new(WorldSettings { ai_enabled: false, ..Default::default() }, &PlayerProfile::default()); let mut cmds: Vec<Command> = Vec::new();
            for _ in 0..200 { while !w.ready() { w.pump_sync(); } w.advance(&cmds); }
            let at = BlockPos::from_vec(w.player.pos); let mut ok = false;
            if with {
                let mut l = src.clone(); let crop = l.tags.contains(&sym!("blight"));
                let near = w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Creature).min_by(|a, b| a.pos.distance_squared(w.player.pos).total_cmp(&b.pos.distance_squared(w.player.pos))).map(|e| e.species).unwrap_or(sym!("woolback"));
                compose::bind_law(&mut l, if crop { sym!("hullgrain_crop") } else { near }, sym!("longear"));
                l.scope = LawScope::Sphere { center: at, r: 96 }; l.expires = Some(w.tick + 5000); l.strength = 60; l.cause = Cause { kind: CauseKind::Deed, actor: "you".into(), line: "test".into(), counts: vec![("tests".into(), 1)], ..Default::default() };
                l.tags.push(sym!("director")); l.tags.push(sym!("temp"));
                if validate::law(&mut l, &w.reg).is_ok() { ok = w.law.enact(l, w.tick).is_some(); }
            }
            let (mut fired, mut edits) = (0u64, 0u64);
            // Night and rain included: several bodies wait for one or the other.
            cmds.push(Command::SetTime((w.settings.ticks_per_day() * 53 / 100) as u32)); w.advance(&cmds); cmds.clear();
            for i in 0..1200 { while !w.ready() { w.pump_sync(); } if i == 300 { ws_sim::time::set_weather(&mut w, WeatherKind::Rain, 600); } w.advance(&cmds); let s = w.rules.stats(); fired += s.fired as u64; edits += s.edits as u64; }
            (ok, fired, edits)
        };
        let (a, b) = (run(false), run(true));
        println!("{:<24} {:<8} fired {:>6} -> {:>6}   edits {:>5} -> {:>5}   {}", src.key.as_str(), b.0, a.1, b.1, a.2, b.2, if !b.0 { "NOT ENACTED" } else if b.1 > a.1 || b.2 != a.2 { "runs" } else if src.rules.is_empty() { "dials/mods only" } else { "no firing seen here" });
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect(); let has = |f: &str| args.iter().any(|a| a == f);
    let after = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
    if has("--laws") { laws(); return; }
    let hours: u64 = args.iter().find_map(|a| a.parse().ok()).unwrap_or(5); let seed: u64 = after("--seed").and_then(|s| s.parse().ok()).unwrap_or(0);
    let kind = after("--kind").and_then(|k| DirectorKind::ALL.iter().copied().find(|d| d.label().eq_ignore_ascii_case(&k) || format!("{d:?}").eq_ignore_ascii_case(&k))).unwrap_or_default();
    let styles: Vec<Style> = [("settler", Style::Settler), ("delver", Style::Delver), ("sage", Style::Sage)].into_iter().filter(|(n, _)| has(n) || has("all") || !["settler", "delver", "sage"].iter().any(|x| has(x))).map(|x| x.1).collect();
    for s in styles { let r = play(s, hours, seed, kind, has("--quiet")); report(&r); }
}
