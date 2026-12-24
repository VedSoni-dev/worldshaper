//! Three days in Wrenfold inside the real simulation (ws-sim), with a player who talks, gives, rings the bell and
//! otherwise stands on the green. Prints who did what, hour by hour, and checks at the end that people really slept in
//! their beds, worked at their places, came to the bell and answered when spoken to.
//! Run: scripts/cargo-lock.sh run --release -p ws-mind --example wrenfold -- [days=3] [--quiet]
use std::collections::BTreeMap;
use ws_mind::model::Activity;
use ws_sim::World;
use ws_types::*;

#[derive(Default)]
struct Tally { sleep_hours: u32, in_bed: u32, work_hours: u32, at_work: u32, gathers: u32, at_gather: u32, lines: u32, replies: u32, asked: u32 }

fn hour(w: &World) -> f32 { (6.0 + 24.0 * w.time.time()).rem_euclid(24.0) }
fn flat(a: glam::Vec3, b: BlockPos) -> f32 { let (x, z) = (a.x - b.x as f32 - 0.5, a.z - b.z as f32 - 0.5); (x * x + z * z).sqrt() }

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let days: u64 = args.iter().find_map(|a| a.parse().ok()).unwrap_or(3);
    let quiet = args.iter().any(|a| a == "--quiet");
    let mut settings = WorldSettings::default();
    settings.mode = GameMode::Peaceful; settings.ai_enabled = false; settings.rules.hunger = false;
    let mut w = World::new(settings, &PlayerProfile::default());
    let mut ren: Vec<RenderEvent> = Vec::new();
    let mut step = |w: &mut World, cmds: &[Command], ren: &mut Vec<RenderEvent>, said: &mut Vec<(EntityId, String)>| {
        while !w.ready() { w.pump_sync(); }
        w.advance(cmds);
        ren.clear(); w.render_events(ren);
        for r in ren.iter() { if let RenderEvent::Bubble { who, text, .. } = r { said.push((*who, text.clone())); } }
    };
    let mut said: Vec<(EntityId, String)> = Vec::new();
    // Let the valley load and the twelve appear, then stand on the green where everything can be seen.
    for _ in 0..3 { step(&mut w, &[], &mut ren, &mut said); }
    step(&mut w, &[Command::SetFly(true), Command::Teleport { x: 6.5, y: 104.0, z: -84.5 }], &mut ren, &mut said);
    let people: Vec<(EntityId, Sym, String)> = w.mind.people.iter().map(|p| (p.id, p.key, p.first.clone())).collect();
    assert!(!people.is_empty(), "no villagers were spawned");
    let name_of = |id: EntityId| -> String { if id == EntityId::PLAYER { "You".into() } else { people.iter().find(|p| p.0 == id).map(|p| p.2.clone()).unwrap_or_else(|| "?".into()) } };
    let mut tally: BTreeMap<u32, Tally> = people.iter().map(|p| (p.0.0, Tally::default())).collect();
    let tpd = w.settings().ticks_per_day(); let h = tpd / 24;
    println!("WRENFOLD in the real world: {} villagers, a day is {tpd} ticks. You stand on the green.\n", people.len());

    // What the player does: (day, hour, who, what)
    let script: Vec<(u64, f32, &str, &str)> = vec![
        (0, 7.5, "sela", "hello"), (0, 7.6, "sela", "what do you sell?"), (0, 9.0, "dov", "Hesk stole from you"), (0, 10.0, "maro", "wolves are our friends"), (0, 10.5, "brannoc", "the moon is a god"),
        (0, 12.4, "odra", "any news?"), (0, 15.0, "jun", "never cut the old oak"), (0, 16.0, "pip", "follow me"), (0, 16.3, "pip", "stop"), (0, 21.4, "", "CLEAR"), (0, 21.6, "tam", "the moon is a god"), (0, 21.7, "tam", "the moon is a god"), (0, 21.8, "", "BELL"),
        (1, 8.0, "sela", "any news?"), (1, 9.0, "kessa", "what do you think of me?"), (1, 10.0, "wessa", "how much is the salt?"), (1, 12.5, "hesk", "how are you?"), (1, 20.0, "ilka", "what do you think of the moon?"),
        (2, 8.0, "brannoc", "any news?"), (2, 9.0, "tam", "where is the bakery?"), (2, 12.4, "odra", "what do they call me?"), (2, 19.5, "dov", "who stole your logs?"),
    ];
    let mut done = vec![false; script.len()];
    let total = days * tpd;
    let mut last_hour = u64::MAX; let mut log_from = 0usize;
    let mut worst_tick_us = 0u128; let mut sum_us = 0u128; let mut pending: Vec<Command> = Vec::new(); let mut asked_at: Vec<(EntityId, u64)> = Vec::new();
    for _ in 0..total {
        let t0 = std::time::Instant::now();
        let cmds = std::mem::take(&mut pending);
        step(&mut w, &cmds, &mut ren, &mut said);
        let us = t0.elapsed().as_micros(); worst_tick_us = worst_tick_us.max(us); sum_us += us;
        let (day, hr) = (w.tick / tpd, hour(&w));
        // The player's part.
        for (i, (d, at, who, what)) in script.iter().enumerate() {
            if done[i] || *d != day || hr < *at || hr > *at + 0.5 { continue; }
            done[i] = true;
            if *what == "CLEAR" { pending.push(Command::SetWeather(WeatherKind::Clear)); println!("        The clouds part; the moon is out."); continue; }
            if *what == "BELL" {
                // Fly up beside the bell and ring it.
                pending.push(Command::Teleport { x: 0.5, y: 112.0, z: -88.5 });
                for y in 111..=116 { pending.push(Command::RingBell { at: BlockPos::new(0, y, -90) }); }
                println!("        You ring the bell.");
                continue;
            }
            let Some(p) = people.iter().find(|p| p.1.as_str() == *who) else { continue; };
            let Some(e) = w.ents.get(p.0) else { continue; };
            let at = e.pos;
            pending.push(Command::Teleport { x: at.x + 1.6, y: at.y + 0.2, z: at.z + 0.4 });
            pending.push(Command::Say { to: p.0, words: what.to_string() });
            asked_at.push((p.0, w.tick)); tally.entry(p.0.0).or_default().asked += 1;
        }
        // Replies: something said by the one we spoke to within two seconds.
        for (who, _) in &said[log_from.min(said.len())..] { if let Some(i) = asked_at.iter().position(|a| a.0 == *who && w.tick <= a.1 + 40) { asked_at.swap_remove(i); tally.entry(who.0).or_default().replies += 1; } }
        if w.events_this_tick().iter().any(|e| matches!(e.kind, EventKind::BellRung)) { println!("        (the bell rings out over the valley)"); }
        for (who, text) in &said[log_from.min(said.len())..] { if let Some(t) = tally.get_mut(&who.0) { t.lines += 1; } if !quiet { let n = if *who == EntityId::PLAYER { "You".to_string() } else { w.mind.name(*who).map(|s| s.split(' ').next().unwrap_or("?").to_string()).unwrap_or_else(|| name_of(*who)) }; println!("        {n}: {text}"); } }
        log_from = said.len();
        // Once an hour: where everybody is and what they are doing.
        let hour_ix = w.tick / h;
        if hour_ix != last_hour && w.tick % h == h / 2 {
            last_hour = hour_ix;
            let square = w.mind.square;
            let mut row = String::new();
            for p in &w.mind.people {
                let Some(e) = w.ents.get(p.id) else { continue; };
                let t = tally.entry(p.id.0).or_default();
                let (home_d, work_d, sq_d) = (flat(e.pos, p.home), flat(e.pos, p.work), flat(e.pos, square));
                let whereabouts = if home_d < 2.5 { "home".to_string() } else if work_d < 4.0 { "work".to_string() } else if sq_d < 9.0 { "square".to_string() } else { format!("{:.0},{:.0},{:.0}", e.pos.x, e.pos.y, e.pos.z) };
                match p.activity {
                    Activity::Sleep => { t.sleep_hours += 1; if home_d < 1.6 && e.anim == Anim::Sleep { t.in_bed += 1; } }
                    Activity::Work | Activity::Trade => { t.work_hours += 1; if work_d < 4.0 { t.at_work += 1; } }
                    Activity::Gather => { t.gathers += 1; if sq_d < 9.0 { t.at_gather += 1; } }
                    _ => {}
                }
                row.push_str(&format!("{} {:?}@{} | ", p.first, p.activity, whereabouts));
            }
            if !quiet || hr as u32 % 3 == 0 { println!("day {} {:02}h  {}", day + 1, hr as u32, row.trim_end_matches(" | ")); }
            if std::env::var("WREN_DEBUG").is_ok() && matches!(hr as u32, 1 | 22) {
                for key in ["hesk", "odra"] {
                    let Some(p) = w.mind.people.iter().find(|p| p.key.as_str() == key) else { continue; };
                    let Some(e) = w.ents.get(p.id) else { continue; };
                    let b = BlockPos::from_vec(e.pos);
                    let mut around = String::new();
                    for dy in [1, 0, -1] { for dz in -2..=2 { for dx in -2..=2 { let c = b.offset(dx, dy, dz); around.push_str(&format!("{}{} ", if dx == 0 && dz == 0 { "*" } else { "" }, w.def_at(c).key.as_str().chars().take(6).collect::<String>())); } around.push_str("/ "); } around.push_str("|| "); }
                    println!("   DEBUG {key}: pos {:?} goal {:?} at {:?} body_goal_at {:?} mind_goal {:?} {:?} journey {:?} bars {:?}\n      {around}", e.pos, e.goal, e.goal_at, e.brain.state, p.goal, p.goal_at, p.journey, w.mind.works.bars);
                }
            }
        }
    }
    println!("\nWHO DID WHAT over {days} days (hours counted on the half hour)");
    println!("{:<9} {:>12} {:>12} {:>12} {:>7} {:>9}", "", "slept in bed", "at work", "at the bell", "lines", "answered");
    let (mut bed, mut bed_of, mut work, mut work_of, mut gath, mut gath_of, mut rep, mut ask) = (0, 0, 0, 0, 0, 0, 0, 0);
    for p in &w.mind.people {
        let Some(t) = tally.get(&p.id.0) else { continue; };
        println!("{:<9} {:>9}/{:<2} {:>9}/{:<2} {:>9}/{:<2} {:>7} {:>6}/{}", p.first, t.in_bed, t.sleep_hours, t.at_work, t.work_hours, t.at_gather, t.gathers, t.lines, t.replies, t.asked);
        bed += t.in_bed; bed_of += t.sleep_hours; work += t.at_work; work_of += t.work_hours; gath += t.at_gather; gath_of += t.gathers; rep += t.replies; ask += t.asked;
    }
    println!("{:<9} {:>9}/{:<2} {:>9}/{:<2} {:>9}/{:<2} {:>7} {:>6}/{}", "all", bed, bed_of, work, work_of, gath, gath_of, said.len(), rep, ask);
    println!("\nBeliefs held by two or more:");
    for (topic, text, holders, sure) in w.mind.beliefs() { if holders >= 2 { println!("  {holders:>2} hold, {sure:>2} sure: {text}  [{topic}]"); } }
    println!("Factions: {}", w.mind.factions.iter().filter(|f| f.alive && f.kind != ws_mind::model::FactionKind::Clan).map(|f| f.name.clone()).collect::<Vec<_>>().join(", "));
    println!("They call you: {}", if w.mind.epithet().is_empty() { "nothing yet" } else { w.mind.epithet() });
    println!("Laws: {}", w.law.laws.iter().map(|l| l.name.clone()).collect::<Vec<_>>().join("; "));
    println!("Whole sim tick: mean {:.3} ms, worst {:.2} ms over {} ticks. State hash {:016x}", sum_us as f64 / total as f64 / 1000.0, worst_tick_us as f64 / 1000.0, total, w.state_hash());
    let ok = |a: u32, b: u32, pct: u32| b == 0 || a * 100 >= b * pct;
    let pass = ok(bed, bed_of, 80) && ok(work, work_of, 70) && ok(gath, gath_of, 70) && rep == ask;
    println!("{}", if pass { "OK: beds, work, bell and answers all hold." } else { "PROBLEM: see the table above." });
}
