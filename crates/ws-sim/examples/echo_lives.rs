//! Five lives of five simulated hours, played through Commands only, to be read as a player would: what the book, the
//! errands and the echoes had to say, and when. Prints the story, then fails loudly if a life was silent.
//! Usage: scripts/cargo-lock.sh run --release -p ws-sim --example echo_lives -- [friend|killer|maker|finale|sword|healer|all] [hours=5] [--seed N] [--cards]
use glam::Vec3;
use ws_law::{echo::SeedState, story::defs::{story_lib, Find}};
use ws_sim::World;
use ws_types::*;

#[derive(Clone, Copy, PartialEq, Debug)] enum Life { Friend, Killer, Maker, Finale, Sword, Healer }
struct Bot { life: Life, block: u64, spot: usize, said: usize, prey: EntityId, travels: usize, victim: Option<EntityId>, links: usize, fail: u32, ilka: EntityId, sword: Option<Thing>, lent: bool, drowned: bool, still: u64 }

fn item(k: &str, n: u16) -> ItemStack { let s = Sym::new(k); let t = if ws_content::content().registry.item_ix.contains_key(&s) { Thing::item(s) } else { Thing::block(s) }; ItemStack::new(t, n) }
fn kit(w: &mut World) {
    let s = &mut w.inv.slots; let mut blade = item("blade", 1); blade.material = sym!("harrow"); s[0] = blade; s[1] = item("bread", 60); s[2] = item("plank", 60); s[3] = item("torch", 60); s[4] = item("paleleaf_sapling", 60); s[5] = item("striker", 1); s[6] = item("cooked_meat", 60); if s[7].is_empty() { s[7] = item("pick", 1); s[7].material = sym!("harrow"); }
    w.inv.touch(); if w.player.hp > 0 { w.player.food = 90_000; }
}
fn ground(w: &World, x: f32, z: f32) -> f32 { let (x, z) = (x.floor() as i32, z.floor() as i32); let mut y = w.height_at(x, z).unwrap_or(110); while y > 1 && !w.solid(BlockPos::new(x, y - 1, z)) { y -= 1; } y as f32 }
fn aim(w: &World, at: Vec3, out: &mut Vec<Command>) { let d = at - w.player.eye_pos(); let l = d.length().max(0.01); out.push(Command::Move(MoveInput { dir: [0.0, 0.0], yaw: d.x.atan2(-d.z), pitch: (d.y / l).asin(), ..Default::default() })); }
fn folk(w: &World) -> Vec<(EntityId, Sym, Vec3)> { w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Villager).map(|e| (e.id, w.villager_keys.get(&e.id.0).copied().unwrap_or_default(), e.pos)).collect() }
/// Stand beside somebody, at their own height.
fn beside(w: &World, id: EntityId, out: &mut Vec<Command>) -> bool { let Some(e) = w.ents.get(id) else { return false }; if e.pos.distance(w.player.pos) > 4.0 { out.push(Command::Teleport { x: e.pos.x + 1.0, y: e.pos.y + 0.1, z: e.pos.z + 0.4 }); } else { aim(w, e.center(), out); } true }

impl Bot {
    /// What a curious player does with an open bloom or errand: the first way out they can take, by name.
    fn answer(&mut self, w: &World, out: &mut Vec<Command>) -> bool {
        let Some((b, seed)) = w.echo.blooming() else { return false };
        // the one who let another be blamed goes on saying nothing
        if self.life == Life::Healer && seed.deed == ws_law::echo::defs::Deed::KilledPerson { if let Some(k) = seed.carriers.iter().find(|c| c.0 == ws_law::echo::defs::Slot::Blamed).map(|c| c.1.id) && w.tick.is_multiple_of(100) { beside(w, k, out); } return true; }
        use ws_law::echo::defs::{By, Slot};
        let t = w.tick; let kind = self.life != Life::Killer || seed.id.is_multiple_of(2);
        // people answer some way or other, not always the first: this life's own habit
        let i = (seed.id as usize + self.life as usize) % b.outs.len(); let o = if kind { b.outs.iter().find(|o| o.kind == ws_law::echo::defs::OutKind::Kind).unwrap_or(&b.outs[i]) } else { &b.outs[i] };
        let who = |s: Slot| seed.carriers.iter().find(|c| c.0 == s && !c.1.id.is_none()).map(|c| c.1.id).or(if s == Slot::Subject { Some(seed.subject.id) } else { None }).or_else(|| if matches!(s, Slot::Pack | Slot::Young | Slot::Beast) { let k = seed.carriers.iter().find(|c| c.0 == s).map(|c| c.1.key)?; w.ents.list.iter().find(|e| e.alive && e.species == k).map(|e| e.id) } else { None });
        let slot = |s: Slot| who(s).filter(|id| w.ents.get(*id).is_some());
        match &o.by {
            Some(By::Say(s)) => if let Some(id) = slot(*s) { beside(w, id, out); if t % 40 == 20 { out.push(Command::Say { to: id, words: "Tell me about it. Sit down a moment.".into() }); } },
            Some(By::Sorry(s)) => if let Some(id) = slot(*s) { beside(w, id, out); if t % 40 == 20 { out.push(Command::Say { to: id, words: "It was me. I am sorry.".into() }); } },
            Some(By::Gift(s, _) | By::GiftTag(s, ..)) => if let Some(id) = slot(*s) { beside(w, id, out); if t % 40 == 20 { out.push(Command::Give { to: id, slot: 1, count: 1 }); } },
            Some(By::Feed(s)) => if let Some(id) = slot(*s) { beside(w, id, out); if t % 40 == 20 { let slot = if t % 80 == 20 { 6 } else { 1 }; out.push(Command::Give { to: id, slot, count: 1 }); } },
            Some(By::Hurt(s) | By::Kill(s)) => if let Some(id) = slot(*s) { beside(w, id, out); out.push(Command::SelectSlot(0)); if t.is_multiple_of(12) { out.push(Command::Attack); } },
            Some(By::Stay(s, _)) => match slot(*s) { Some(id) => { if t.is_multiple_of(100) { beside(w, id, out); } } None => if t.is_multiple_of(200) { let at = seed.carriers.iter().find(|c| c.0 == *s).map(|c| c.1.at).unwrap_or(seed.at); out.push(Command::Teleport { x: at.x as f32 + 1.5, y: ground(w, at.x as f32 + 1.5, at.z as f32), z: at.z as f32 }); } },
            Some(By::Build(tag, _)) => { let s = if tag.as_str() == "light" { 3 } else { 2 }; if t.is_multiple_of(10) { out.push(Command::SelectSlot(s)); out.push(Command::Move(MoveInput { yaw: t as f32 * 0.07, pitch: -0.7, ..Default::default() })); out.push(Command::Place); } }
            Some(By::Use) => if let Some(i) = self.sword_slot(w) { self.swing(w, i, 40.0, out); },
            Some(By::Plant(_)) if t.is_multiple_of(10) => { out.push(Command::SelectSlot(4)); out.push(Command::Move(MoveInput { yaw: t as f32 * 0.09, pitch: -0.6, ..Default::default() })); out.push(Command::Place); },
            _ => {}
        }
        true
    }
    fn sword_slot(&self, w: &World) -> Option<usize> { let t = self.sword?; w.inv.slots[..ARMOR_AT].iter().position(|x| !x.is_empty() && x.thing == t) }
    /// Swing it at whatever animal is nearest, in front of whoever is there.
    fn swing(&mut self, w: &World, slot: usize, r: f32, out: &mut Vec<Command>) {
        if slot >= HOTBAR { out.push(Command::MoveStack { from: slot as u8, to: 7, count: 1 }); return; }
        if w.ents.get(self.prey).is_none() { self.prey = w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Creature && e.owner.is_none() && e.pos.distance(w.player.pos) < r).min_by(|a, b| a.pos.distance(w.player.pos).total_cmp(&b.pos.distance(w.player.pos))).map(|e| e.id).unwrap_or(EntityId::NONE); }
        if beside(w, self.prey, out) { out.push(Command::SelectSlot(slot as u8)); if w.tick.is_multiple_of(12) { out.push(Command::Attack); } }
    }
    /// A godlike sword: made on the first day, shown to everybody, lent on the fourth evening, thrown in the lake after that.
    fn sword_day(&mut self, w: &World, session: u64, s: u64, people: &[(EntityId, Sym, Vec3)], out: &mut Vec<Command>) {
        let key = |k: &str| people.iter().find(|p| p.1.as_str() == k).copied(); let day = w.tick / w.settings.ticks_per_day();
        if self.sword.is_none() { if s == 5 { out.push(Command::Teleport { x: 24.0, y: ground(w, 24.0, 6.0), z: 6.0 }); }
        if s % 300 == 60 { out.push(Command::Describe { words: "a godlike sword of black lightning that burns and never dulls".into() }); } self.sword = w.creations.iter().map(|c| c.1.thing()).next(); return; }
        let have = self.sword_slot(w); let lake = BlockPos::new(100, 0, 41);
        // lent, on the fourth evening, to whoever has been looking at it
        if day >= 5 && !self.lent && let Some(i) = have { let who = w.echo.stories().iter().flat_map(|x| &x.carriers).find(|c| c.0 == ws_law::echo::defs::Slot::Holder && w.ents.get(c.1.id).is_some()).map(|c| c.1.id).or(people.first().map(|p| p.0)); if let Some(id) = who { beside(w, id, out); if s % 40 == 20 { out.push(Command::Give { to: id, slot: i as u8, count: 1 }); println!("{}    [lent] the sword to {:?}", clock(w, w.tick), w.villager_keys.get(&id.0)); self.lent = true; } } return; }
        // two days on, asked for; sometimes it has to be asked for again
        if day >= 7 && self.lent && !self.drowned && have.is_none() && let Some(ws_law::echo::Holder::Villager(id)) = w.echo.things().iter().find(|i| Some(i.thing) == self.sword).map(|i| i.holder) { beside(w, id, out); if s % 200 == 100 { out.push(Command::Say { to: id, words: "I would like my sword back now.".into() }); println!("{}    [asked] for it back", clock(w, w.tick)); } return; }
        // and into Glasswater, once it has come back and been used again
        if day >= 11 && self.lent && !self.drowned && let Some(i) = have { if s < 40 { if s == 5 { out.push(Command::Teleport { x: lake.x as f32, y: w.height_at(lake.x, lake.z).unwrap_or(100) as f32 + 1.0, z: lake.z as f32 }); } } else { println!("{}    [thrown] into Glasswater, at {:?}", clock(w, w.tick), w.player.pos); out.push(Command::DropSlot { slot: i as u8, all: true }); self.drowned = true; self.still = w.tick + 300; } return; }
        match session % 6 {
            0 | 3 => { if s < 20 { if s == 3 && let Some(p) = key("sela").or(people.first().copied()) { out.push(Command::Teleport { x: p.2.x + 1.0, y: p.2.y + 0.1, z: p.2.z }); } return; }
            if let Some(i) = have { self.swing(w, i, 28.0, out); } }
            1 | 4 => { let Some(p) = (if session % 12 < 6 { key("dov") } else { None }).or(people.get((session as usize + (s / 300) as usize) % people.len()).copied()) else { return }; beside(w, p.0, out); if s % 300 == 200 { self.said += 1; out.push(Command::Say { to: p.0, words: ["Look what I have made. Would you like to hold it?", "Nothing can stand up to this.", "Is anything wrong?", "What are you making?"][self.said % 4].into() }); } }
            2 => if self.drowned { if s % 400 == 5 { out.push(Command::Teleport { x: lake.x as f32 - 6.0, y: ground(w, lake.x as f32 - 6.0, lake.z as f32), z: lake.z as f32 }); } } else if let Some(i) = have { self.hunt_with(w, s, i as u8, out); },
            _ => if s % 600 == 5 { out.push(Command::Teleport { x: 24.0, y: ground(w, 24.0, 6.0), z: 6.0 }); }
        }
    }
    /// Kills the healer where nobody can see it, then lives next door to what follows.
    fn healer_day(&mut self, w: &World, session: u64, s: u64, people: &[(EntityId, Sym, Vec3)], out: &mut Vec<Command>) {
        let ilka = people.iter().find(|p| p.1.as_str() == "ilka");
        if let Some(p) = ilka && w.tick > 20_000 { let alone = !people.iter().any(|q| q.0 != p.0 && q.2.distance(p.2) < 26.0 && w.ents.get(q.0).is_some_and(|e| e.goal != GoalKind::Sleep)); if alone { self.ilka = p.0; beside(w, p.0, out); out.push(Command::SelectSlot(0)); if s.is_multiple_of(12) { out.push(Command::Attack); } return; }
        if self.ilka == p.0 { if s.is_multiple_of(20) { out.push(Command::Teleport { x: p.2.x + 40.0, y: ground(w, p.2.x + 40.0, p.2.z), z: p.2.z }); } return; } }
        let n = people.len(); let p = people[((session * 3 + s / 300) as usize) % n]; if session % 6 == 5 { if s % 600 == 5 { out.push(Command::Teleport { x: 24.0, y: ground(w, 24.0, 6.0), z: 6.0 }); } return; } beside(w, p.0, out);
        if s % 300 == 200 { self.said += 1; out.push(Command::Say { to: p.0, words: ["Good day.", "I saw nothing. I was at home.", "What do you know about Ilka?", "Terrible. Who would do that?", "Is anything wrong?"][self.said % 5].into() }); }
    }
    fn play(&mut self, w: &World, out: &mut Vec<Command>) {
        out.clear(); let t = w.tick; if w.player.dead { if t.is_multiple_of(40) { out.push(Command::Respawn); } return; }
        // the book, read once in a while: tie what belongs together
        if t.is_multiple_of(1800) { let st = &w.story; let cards: Vec<Sym> = st.cards.iter().map(|c| c.key).collect(); if let Some(th) = story_lib().threads.iter().filter(|th| cards.contains(&th.a) && cards.contains(&th.b) && !st.links.contains(&(th.a, th.b))).nth(0) { self.links += 1; out.push(Command::LinkClues { a: th.a, b: if self.links.is_multiple_of(4) { cards[self.links % cards.len()] } else { th.b } }); } }
        // a page in an open crate is taken
        if let Some(at) = w.player.crate_open && let Some(slot) = w.chests.get(&at).and_then(|c| c.slots.iter().position(|s| s.thing.key.as_str().starts_with("page_"))) { out.push(Command::CrateMove { crate_at: at, from_crate: true, slot: slot as u8, count: 1 }); return; }
        // it went in; step back from the edge before it can be picked up again
        if t + 296 == self.still { out.push(Command::Teleport { x: 86.0, y: ground(w, 86.0, 41.0), z: 41.0 }); }
        if t < self.still || self.answer(w, out) { return; }
        let session = t / 1200; let s = t % 1200; if s < 3 || (self.life == Life::Finale && !matches!(session % 6, 0 | 4) && w.player.digging) { out.push(Command::Dig(false)); } let people = folk(w); if people.is_empty() { return; }
        let key = |k: &str| people.iter().find(|p| p.1.as_str() == k).copied();
        let pal = |n: usize| people.get(n % people.len()).copied();
        match self.life { Life::Sword => { self.sword_day(w, session, s, &people, out); if s == 1190 { self.prey = EntityId::NONE; } return; } Life::Healer => { self.healer_day(w, session, s, &people, out); return; } _ => {} }
        match (self.life, session % 6) {
            (Life::Sword | Life::Healer, _) => {}
            // an afternoon in the village: gifts for two people, words for the rest
            (Life::Friend, 0 | 3) | (Life::Maker, 3) | (Life::Killer, 0) | (Life::Finale, 3) => { let fav = if session % 12 < 6 { "sela" } else { "pip" }; let Some(p) = key(fav).or(pal(session as usize)) else { return }; beside(w, p.0, out); if s % 300 == 150 && self.life != Life::Killer { out.push(Command::Give { to: p.0, slot: 1, count: 1 }); }
            if s % 300 == 250 { const LINES: [&str; 6] = ["What are you making?", "You want to hold it like this. Try it.", "Who was the founder of this place?", "I promise I will come back tomorrow.", "Why do you do that?", "Look, this is how a trap works."]; self.said += 1; out.push(Command::Say { to: p.0, words: LINES[self.said % LINES.len()].into() }); } }
            // from door to door
            (Life::Friend | Life::Finale, 1) | (Life::Maker, 0) => { let Some(p) = pal((session / 6) as usize * 4 + (s / 300) as usize) else { return }; beside(w, p.0, out); if s % 300 == 200 { self.said += 1; out.push(Command::Say { to: p.0, words: ["Good day. What do you know about the founder?", "Is anything wrong?", "I took nothing. What did you see yourself?", "I am sorry to hear it."][self.said % 4].into() }); } }
            // looking about: the spots where something is wrong, then out along the road
            (Life::Friend | Life::Finale | Life::Killer | Life::Maker, 2) => if s % 400 == 10 {
                let spots: Vec<(i32, i32, Option<i32>)> = story_lib().clues.iter().flat_map(|c| c.find.iter().filter_map(|f| if let Find::At { x, z, y, .. } = f { Some((*x, *z, *y)) } else { None })).collect();
                self.spot = (self.spot + 5) % spots.len(); let (x, z, y) = spots[self.spot]; let gy = y.map(|y| y as f32).unwrap_or(101.0); out.push(Command::Teleport { x: x as f32 + 0.5, y: if x.abs() < 40 && (-115..-50).contains(&z) { gy } else { ground(w, x as f32, z as f32) }, z: z as f32 + 0.5 });
            },
            (Life::Friend | Life::Maker, 4) | (Life::Finale, 0 | 4) => if s == 10 || (self.life == Life::Finale && s == 600) {
                let places = w.generator.story_places(); let p: Vec<_> = places.iter().filter(|p| { let k = p.0.as_str(); (k.starts_with("clue_") && self.life != Life::Finale) || (self.life == Life::Finale && k.starts_with("leaf_")) }).collect(); if p.is_empty() { return; }
                self.travels += 1; let at = p[(self.travels * 7) % p.len()].1; let at = if self.life == Life::Finale { w.generator.story_block(p[(self.travels * 7) % p.len()].0, sym!("strongbox")).unwrap_or(at) } else { at }; out.push(Command::Teleport { x: at.x as f32 + 1.5, y: at.y as f32 + 1.0, z: at.z as f32 + 0.5 });
            } else if self.life == Life::Finale && s % 600 > 60 {
                // open the strongbox beside you
                let p = BlockPos::from_vec(w.player.pos); let mut near = None; for dx in -4..=4 { for dy in -3..=3 { for dz in -4..=4 { let q = p.offset(dx, dy, dz); if w.def_at(q).key == sym!("strongbox") { near = Some(q); } } } }
                if let Some(q) = near { aim(w, q.center(), out); let blocked = w.player.target.is_some_and(|t| t.0 != q); if blocked { out.push(Command::SelectSlot(7)); out.push(Command::Dig(true)); } else if s.is_multiple_of(40) { out.push(Command::Dig(false)); out.push(Command::Use); } }
            },
            (Life::Finale, 5) if w.story.act == 3 => {
                use ws_law::story::Stage; if s % 600 == 10 && w.story.hearing.stage != Stage::Question && let Some(p) = w.story.place(sym!("the_struck_page")) { out.push(Command::Teleport { x: p.x as f32 + 2.0, y: p.y as f32 + 2.0, z: p.z as f32 + 8.0 }); }
                if w.story.hearing.stage == Stage::Question && w.story.ending.is_none() && let Some(p) = key("sela") { beside(w, p.0, out); if s % 60 == 30 { out.push(Command::Give { to: p.0, slot: 8, count: 1 }); }
                if s % 60 == 50 { out.push(Command::Say { to: p.0, words: "Take the pen. Write it with me.".into() }); } }
            }
            // at home: building by the knoll, planting
            (Life::Friend | Life::Finale, _) => { if s == 5 { out.push(Command::Teleport { x: 24.0, y: ground(w, 24.0, 6.0), z: 6.0 }); }
            if s % 30 == 15 { out.push(Command::SelectSlot(if s % 60 == 15 { 2 } else { 4 })); out.push(Command::Move(MoveInput { yaw: s as f32 * 0.11, pitch: -0.6, ..Default::default() })); out.push(Command::Place); } }
            // a killer: one neighbour in the first hours, unseen; another later; beasts between
            (Life::Killer, 1 | 4) => {
                let due = session == 13 || session == 100 || session == 172; if due && self.victim.is_none() { let p = match session { 13 => key("dov"), 100 => key("ilka"), _ => key("jun") }; self.victim = p.map(|p| p.0); }
                if let Some(v) = self.victim { if w.ents.get(v).is_none() { self.victim = None; return; } beside(w, v, out); out.push(Command::SelectSlot(0)); if s.is_multiple_of(12) { out.push(Command::Attack); } return; }
                self.hunt(w, s, out);
            }
            (Life::Killer, _) => { if session % 6 == 3 { let Some(p) = pal(session as usize / 6 + 2) else { return }; beside(w, p.0, out); if s % 500 == 200 { self.said += 1; out.push(Command::Say { to: p.0, words: ["Hesk stole from the stall, I saw it.", "I had nothing to do with it.", "Wessa is a liar.", "I promise I will fix your roof."][self.said % 4].into() }); }
            if session == 45 && s == 700 { out.push(Command::SelectSlot(0)); out.push(Command::Attack); } } else { self.hunt(w, s, out); } }
            // a maker: words into things, things into use before witnesses, then gone from the pack
            (Life::Maker, 1) => { const IDEAS: [&str; 5] = ["a blade of lightning that burns", "a small stone bird that sings", "a lantern flower that follows the sun", "a wolf made of glass that glows", "a hammer that explodes"]; if s == 5 { out.push(Command::Teleport { x: 24.0, y: ground(w, 24.0, 6.0), z: 6.0 }); }
            if s == 60 { out.push(Command::Describe { words: IDEAS[(session / 6) as usize % IDEAS.len()].into() }); } }
            (Life::Maker, _) => { let made = w.inv.slots[..ARMOR_AT].iter().position(|x| !x.is_empty() && w.creations.iter().any(|c| c.1.thing() == x.thing)); if let Some(i) = made { if i >= HOTBAR { out.push(Command::MoveStack { from: i as u8, to: 7, count: 1 }); return; }
            if session == 41 && s > 1000 { out.push(Command::DropSlot { slot: i as u8, all: true }); return; }
            if s < 700 { self.hunt_with(w, s, i as u8, out); return; } } self.hunt(w, s, out); }
        }
        if s == 1190 { self.prey = EntityId::NONE; }
    }
    fn hunt(&mut self, w: &World, s: u64, out: &mut Vec<Command>) { self.hunt_with(w, s, 0, out) }
    fn hunt_with(&mut self, w: &World, s: u64, slot: u8, out: &mut Vec<Command>) {
        if s < 20 { if s == 3 { out.push(Command::Teleport { x: -100.0, y: ground(w, -100.0, 20.0), z: 20.0 }); } return; }
        if w.ents.get(self.prey).is_none() { self.prey = w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Creature && e.owner.is_none() && e.pos.distance(w.player.pos) < 60.0).min_by(|a, b| a.pos.distance(w.player.pos).total_cmp(&b.pos.distance(w.player.pos))).map(|e| e.id).unwrap_or(EntityId::NONE); if self.prey.is_none() { return; } }
        let Some(e) = w.ents.get(self.prey) else { return }; let weak = e.hp * 100 / e.hp_max.max(1) <= 35;
        // every fourth beast is let go when it is beaten
        if weak && self.prey.0.is_multiple_of(4) { self.prey = EntityId::NONE; out.push(Command::Teleport { x: -20.0, y: ground(w, -20.0, 60.0), z: 60.0 }); return; }
        beside(w, self.prey, out); out.push(Command::SelectSlot(slot.min(8))); if s.is_multiple_of(12) { out.push(Command::Attack); }
    }
}

fn clock(w: &World, tick: u64) -> String { let d = w.settings.ticks_per_day(); let h = ((tick % d) as f32 / d as f32 * 24.0 + 6.0) % 24.0; format!("{:>2}:{:02} d{:<2} {:02}h", tick / 72_000, tick / 1200 % 60, tick / d + 1, h as u32) }
fn run(life: Life, hours: f64, seed: Option<u64>, show_cards: bool) -> bool {
    let mut set = WorldSettings { powers: Powers::Given, ai_enabled: false, ..Default::default() }; if let Some(s) = seed { set.seed = s; }
    let mut w = World::new(set, &PlayerProfile::default()); let mut b = Bot { life, block: 0, spot: 0, said: 0, prey: EntityId::NONE, travels: 0, victim: None, links: 0, fail: 0, ilka: EntityId::NONE, sword: None, lent: false, drowned: false, still: 0 };
    let (mut cmds, mut ren) = (Vec::new(), Vec::new()); let ticks = (hours * 72_000.0) as u64; let mut hist = 0; let mut toasts = 0u32; let mut cost = 0u128; let mut asked = 0; let mut talk: Vec<String> = Vec::new(); let mut told = 0;
    println!("\n================ {life:?}: {hours} hours, seed {:x}", w.seed);
    for _ in 0..ticks {
        while !w.ready() { w.pump_sync(); }
        if w.tick.is_multiple_of(400) { kit(&mut w); w.gifts.wonder = w.gifts.wonder.max(400); if w.inv.slots[8].is_empty() { w.inv.slots[8] = item("history_book", 1); } }
        if w.tick % 100 == 85 { for l in w.echo.unsaid() { if !talk.iter().any(|t| t == l) { talk.push(l.to_string()); } } }
        b.play(&w, &mut cmds); let t0 = std::time::Instant::now(); w.advance(&cmds); cost += t0.elapsed().as_nanos(); ren.clear(); w.render_events(&mut ren); if w.tick.is_multiple_of(600) { w.take_dirty(); }
        for r in &ren { match r {
            RenderEvent::Bubble { who, text, .. } if talk.contains(text) => { told += 1; println!("{}  > {} says: {text}", clock(&w, w.tick), w.mind.name(*who).unwrap_or("somebody")); }
            RenderEvent::Toast { title, text, .. } => { let mine = w.story.cards.last().is_some_and(|c| c.tick + 400 > w.tick); toasts += 1; if !(mine && !show_cards) && !title.is_empty() && !title.starts_with(char::is_lowercase) { println!("{}  | {title}: {text}", clock(&w, w.tick)); } }
            RenderEvent::Title { text, sub, .. } => println!("{}  === {text} / {sub}", clock(&w, w.tick)), _ => {} } }
        for e in w.events_this_tick() { if let EventKind::Hurt { who, kind, amount, .. } = &e.kind && w.villager_keys.contains_key(&who.0) && e.actor != EntityId::PLAYER && w.ents.get(*who).is_none_or(|x| x.hp <= *amount) { println!("{}    [neighbour down] {:?} hurt {:?} for {amount} by {:?} {:?}", clock(&w, w.tick), w.villager_keys.get(&who.0), kind, e.actor, w.ents.get(e.actor).map(|x| x.species)); } }
        // what the player is asked to do about it
        let open = w.story.errands.open.len() + w.echo.run.is_some() as usize; if open > asked && let Some(q) = w.story.quests().iter().find(|q| !q.done && !q.pinned && q.key.as_str() != "act_one" && q.key.as_str() != "act_two") { println!("{}    [errand] {} ({}): {} {:?}", clock(&w, w.tick), q.title, q.from, q.text, q.steps.iter().map(|s| s.0.as_str()).collect::<Vec<_>>()); }
        asked = open;
        if hist == usize::MAX { hist = 0; } b.block = hist as u64;
    }
    println!("---------------- the echoes of this life, as the book tells them");
    let done = w.echo.good_n + w.echo.bad_n;
    for s in w.echo.stories() { println!("#{} {:?} {} ripe {} signs {} {:?} weight {}{}{}", s.id, s.deed, if s.good { "good" } else { "harm" }, s.ripe, s.signs, s.state, s.weight, if s.bloom.is_some() { format!(" -> {} / {}", s.bloom, s.out) } else { String::new() }, if s.from > 0 { format!(" (grew out of #{})", s.from) } else { String::new() }); if s.state == SeedState::Done { for l in &s.thread { println!("      {}  {}", clock(&w, l.tick), l.text); } } }
    println!("---------------- the book: act {}, {} cards, {} threads, {} leaves, ending '{}'", w.story.act, w.story.cards.len(), w.story.links.len(), w.story.leaves(), w.story.ending);
    for c in &w.story.cards { print!("{} ", c.key); } println!();
    for q in w.story.quests() { println!("  [{}] {} | {} | {:?}", if q.done { 'x' } else { ' ' }, q.title, q.text, q.steps); }
    println!("---------------- the dead:"); for h in w.law.history.iter().filter(|h| h.kind == EntryKind::Death) { println!("  {} {}: {} / {}", clock(&w, h.tick), h.title, h.text, h.cause.line); }
    println!("---------------- errands ended:"); for c in &w.story.errands.closed { println!("  {} {} {}", clock(&w, c.tick), c.def, match c.way { 255 => "went wrong".into(), 254 => "let go".into(), n => format!("way {n}") }); }
    let secs = cost as f64 / 1e9; println!("{done} echoes answered of {} planted; {} errands ended; {toasts} notes in {hours} h; {:.3} ms a tick; save parts: story {} B, echo {} B; failures {}", w.echo.stories().len(), w.story.errands.closed.len(), secs * 1000.0 / ticks as f64, postcard_len(&w, "story"), postcard_len(&w, "echo"), b.fail);
    // the same life must go on after a save
    let (a, q) = (w.story.state_hash(), w.echo.state_hash()); let l = World::load(w.save()).expect("loads"); if l.story.state_hash() != a || l.echo.state_hash() != q { println!("!! SAVE AND LOAD CHANGED THE {}", if l.story.state_hash() != a { "STORY" } else { "ECHOES" }); return false; }
    println!("---------------- neighbours: {} down, {} saved by you, {} by their own, {} lost; {} alive; {told} things said to your face", w.village.fallen, w.village.saved_by_you, w.village.saved_by_them, w.village.lost, folk(&w).len());
    // no line of the book twice in one life
    let mut lines: Vec<&str> = w.echo.stories().iter().flat_map(|s| s.thread.iter().skip(1)).map(|l| l.text.as_str()).filter(|t| !t.starts_with("Nothing was left")).collect(); let n = lines.len(); lines.sort_unstable(); let twice: Vec<&str> = lines.windows(2).filter(|p| p[0] == p[1]).map(|p| p[0]).collect(); println!("{n} lines in the threads, {} twice {twice:?}", twice.len()); if !twice.is_empty() { return false; }
    if life == Life::Sword {
        use ws_law::echo::defs::Force; println!("---------------- power has gravity:"); let mut all = true;
        for t in w.echo.things().iter().filter(|t| t.strong) { println!("  {} notoriety {} uses {} seen {} now {:?}", t.thing.key, t.notoriety, t.uses, t.seen, t.holder); }
        for f in [Force::Want, Force::Copy, Force::Adapt, Force::Cost, Force::Wake] { let by: Vec<&str> = w.echo.stories().iter().filter_map(|s| ws_law::echo::defs::library().blooms.iter().find(|b| b.id == s.bloom && b.force == f)).map(|b| b.id.as_str()).collect(); println!("  {f:?}: {by:?}"); all &= !by.is_empty(); }
        println!("  lent {} thrown away {}", b.lent, b.drowned); if hours >= 5.0 && !(all && b.lent && b.drowned) { println!("!! A FORCE NEVER CAME"); return false; }
    }
    if life == Life::Healer { let g = w.mind.graves().into_iter().find(|g| g.killed_by_player); println!("---------------- the healer: {g:?}"); if hours >= 5.0 && !(g.is_some_and(|g| !g.seen && g.blamed.is_some()) && w.echo.stories().iter().any(|s| s.bloom.as_str() == "k_wrong_neck")) { println!("!! NOBODY WAS BLAMED FOR IT"); return false; } }
    let ok = done >= 1 || hours < 3.0; if !ok { println!("!! A LIFE WITH NOTHING COMING BACK"); } ok
}
fn postcard_len(w: &World, n: &str) -> usize { w.save().state.iter().find(|s| s.0 == n).map(|s| s.1.len()).unwrap_or(0) }

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let hours = a.iter().enumerate().filter(|(i, _)| *i == 0 || a[i - 1] != "--seed").find_map(|(_, x)| x.parse::<f64>().ok()).unwrap_or(5.0); let seed = a.iter().position(|x| x == "--seed").and_then(|i| a.get(i + 1)).and_then(|s| s.parse().ok());
    let which = a.first().map(String::as_str).unwrap_or("all"); let cards = a.iter().any(|x| x == "--cards");
    let lives: Vec<Life> = match which { "friend" => vec![Life::Friend], "killer" => vec![Life::Killer], "maker" => vec![Life::Maker], "finale" => vec![Life::Finale], "sword" => vec![Life::Sword], "healer" => vec![Life::Healer], _ => vec![Life::Friend, Life::Killer, Life::Maker, Life::Sword, Life::Healer] };
    let mut ok = true; for l in lives { ok &= run(l, hours, seed, cards); } if !ok { std::process::exit(1); }
}
