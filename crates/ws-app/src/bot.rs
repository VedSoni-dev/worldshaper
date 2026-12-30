//! `worldshaper bot --script <file> --shots <dir>`: scripted inputs against the real game, offscreen screenshots.
//!
//! One command per line, `#` starts a comment. See docs/build/app.md for the full list.
use crate::game::{self, GameOpts, InputEvent, Mode, StartMode};
use crate::input;
use crate::offscreen::Offscreen;
use crate::Args;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use ws_types::*;
use ws_ui::UiAction;

pub fn run(args: &Args) -> i32 {
    let Some(script) = args.path("--script") else { eprintln!("bot: --script <file> is required"); return 2; };
    let Some(shots) = args.path("--shots") else { eprintln!("bot: --shots <dir> is required"); return 2; };
    let text = match std::fs::read_to_string(&script) { Ok(t) => t, Err(e) => { eprintln!("bot: cannot read {}: {e}", script.display()); return 2; } };
    if let Err(e) = std::fs::create_dir_all(&shots) { eprintln!("bot: cannot create {}: {e}", shots.display()); return 2; }
    let lines: Vec<(usize, Vec<String>)> = text.lines().enumerate().map(|(i, l)| (i + 1, words(l))).filter(|l| !l.1.is_empty()).collect();

    // Settings that must be known before the game exists.
    let (mut w, mut h) = (1280u32, 720u32);
    let mut start = StartMode::New { name: game::CLASSIC_NAME.into(), settings: Box::default(), persist: false };
    let mut ai = None;
    let mut home = args.path("--home").unwrap_or_else(|| shots.join("home"));
    for (_, c) in &lines {
        match (c[0].as_str(), c.get(1).map(|s| s.as_str()), c.get(2)) {
            ("size", Some(a), Some(b)) => { w = a.parse().unwrap_or(w).clamp(320, 3840); h = b.parse().unwrap_or(h).clamp(200, 2160); }
            ("home", Some(d), _) => home = PathBuf::from(d),
            ("ai", Some(p), _) => ai = AiProvider::ALL.iter().find(|x| format!("{x:?}").eq_ignore_ascii_case(p)).map(|x| {
                // `ai Server <url> [model]`: the model is optional; without one the server's first model is used.
                if *x == AiProvider::Server { (*x, c.get(2).cloned().unwrap_or_default(), c.get(3).cloned().unwrap_or_default()) } else { (*x, rest(c, 2), String::new()) }
            }),
            ("world", Some("home"), _) => start = StartMode::Home,
            ("world", Some("new"), _) => start = StartMode::New { name: "Bot World".into(), settings: Box::default(), persist: true },
            ("world", Some("classic"), _) => {}
            ("world", Some("seed"), Some(seed)) => start = StartMode::New { name: "Bot World".into(), settings: Box::new(WorldSettings { seed: seed.parse().unwrap_or(1), classic_valley: false, ..Default::default() }), persist: false },
            ("world", Some(id), _) => start = StartMode::Open(id.to_string()),
            _ => {}
        }
    }
    // The bot never touches the player's own library.
    unsafe { std::env::set_var("WORLDSHAPER_HOME", &home); }
    let _ = std::fs::create_dir_all(&home);

    let opts = GameOpts { start, automation: true, workers: args.workers(), job_delay_ms: args.num("--job-delay-ms", 0), lock_quality: true, ai };
    let mut off = match Offscreen::new(w, h, opts) { Ok(o) => o, Err(e) => { eprintln!("bot: renderer failed: {e}"); return 1; } };
    off.game.screenshot_dir = Some(shots.clone());
    let mut bot = Bot { off, fight: 0.0, next_blow: 0.0, next_hop: 0.0, blows: 0, watch: None, foe: None, shots: shots.clone(), failures: Vec::new(), shot_names: Vec::new(), log: Vec::new() };
    let t0 = crate::platform::now_s();
    for (n, c) in &lines {
        if bot.off.game.quit_requested() { break; }
        match bot.step(c) {
            Ok(true) => {}
            Ok(false) => break,
            Err(e) => { let m = format!("line {n}: {}: {e}", c.join(" ")); eprintln!("bot: {m}"); bot.failures.push(m); }
        }
    }
    let report = bot.report(crate::platform::now_s() - t0);
    let _ = std::fs::write(shots.join("report.json"), &report);
    println!("{report}");
    bot.off.game.shutdown();
    if bot.failures.is_empty() { 0 } else { 1 }
}

/// Half size, box filtered.
fn shrink(px: &[u8], w: u32, h: u32) -> Vec<u8> {
    let (w, tw, th) = (w as usize, (w / 2) as usize, (h / 2) as usize);
    let mut out = vec![255u8; tw * th * 4];
    if px.len() < w * h as usize * 4 { return out; }
    for y in 0..th { for x in 0..tw { let i = (y * 2 * w + x * 2) * 4; for k in 0..3 { out[(y * tw + x) * 4 + k] = ((px[i + k] as u32 + px[i + 4 + k] as u32 + px[i + w * 4 + k] as u32 + px[i + w * 4 + 4 + k] as u32) / 4) as u8; } } }
    out
}

/// Split a line into words; "double quotes" keep spaces.
fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new(); let mut cur = String::new(); let mut quoted = false; let mut any = false;
    for ch in line.chars() {
        match ch {
            '#' if !quoted => break,
            '"' => { quoted = !quoted; any = true; }
            c if c.is_whitespace() && !quoted => { if any || !cur.is_empty() { out.push(std::mem::take(&mut cur)); any = false; } }
            c => cur.push(c),
        }
    }
    if any || !cur.is_empty() { out.push(cur); }
    out
}

struct Bot { off: Offscreen, /** seconds between blows, 0 = peace */ fight: f64, next_blow: f64, next_hop: f64, blows: u32, /** keep facing this one */ watch: Option<EntityId>, /** only this species */ foe: Option<u16>, shots: PathBuf, failures: Vec<String>, shot_names: Vec<String>, log: Vec<String> }

fn num<T: std::str::FromStr>(c: &[String], i: usize) -> Result<T, String> { c.get(i).ok_or_else(|| format!("missing argument {i}"))?.parse().map_err(|_| format!("bad number {:?}", c[i])) }
fn opt<T: std::str::FromStr>(c: &[String], i: usize, d: T) -> T { c.get(i).and_then(|s| s.parse().ok()).unwrap_or(d) }
fn rest(c: &[String], from: usize) -> String { c.get(from..).map(|w| w.join(" ")).unwrap_or_default() }
fn key(name: &str) -> Result<u16, String> { input::key_code(name).ok_or_else(|| format!("unknown key {name:?}")) }

impl Bot {
    fn step(&mut self, c: &[String]) -> Result<bool, String> {
        let a1 = c.get(1).map(|s| s.as_str()).unwrap_or("");
        match c[0].as_str() {
            "size" | "home" | "world" | "ai" => {}
            "wait" => { let until = crate::platform::now_s() + num::<f64>(c, 1)?; while crate::platform::now_s() < until && !self.off.game.quit_requested() { self.beat(); } }
            "frames" => self.off.frames(num(c, 1)?),
            "wait_ticks" => { if !self.off.wait_ticks(num(c, 1)?, opt(c, 2, 120.0)) { return Err("the simulation did not advance in time".into()); } }
            "wait_playing" => { if !self.off.wait_playing(opt(c, 1, 60.0)) { return Err("the world did not become playable in time".into()); } }
            "wait_idle" => { if !self.off.wait_idle(opt(c, 1, 60.0)) { return Err("streaming did not settle in time".into()); } }
            "key" => { let code = key(a1)?; self.off.key(code, c.get(2).map(|s| s.as_str()) != Some("up")); self.off.frame(); }
            "tap" => { let code = key(a1)?; self.off.tap(code, opt(c, 2, 0.1)); }
            "action" => {
                let a = input::action_by_name(a1).ok_or_else(|| format!("unknown action {a1:?}"))?;
                match c.get(2).map(|s| s.as_str()) { Some("down") => self.off.action(a, true), Some("up") => self.off.action(a, false), _ => { let code = input::default_key(a); self.off.tap(code, opt(c, 3, 0.1)); } }
                self.off.frame();
            }
            "mouse" => { self.off.game.input(InputEvent::Motion { dx: num(c, 1)?, dy: num(c, 2)? }); self.off.frame(); }
            "unwatch" => { self.watch = None; self.off.game.auto_move = None; }
            "look" => { self.watch = None; self.off.game.look.yaw = num::<f32>(c, 1)?.to_radians(); self.off.game.look.pitch = opt::<f32>(c, 2, 0.0).to_radians().clamp(-crate::camera::PITCH_LIMIT, crate::camera::PITCH_LIMIT); self.off.frame(); }
            "cursor" => { self.off.game.input(InputEvent::Cursor { x: num(c, 1)?, y: num(c, 2)? }); self.off.frames(2); }
            "click" => {
                let (b, secs) = match a1 { "right" => (1, opt(c, 2, 0.08)), "middle" => (2, opt(c, 2, 0.08)), "left" => (0, opt(c, 2, 0.08)), _ => (0, opt(c, 1, 0.08)) };
                self.off.tap(input::MOUSE + b, secs);
            }
            "scroll" => { self.off.game.input(InputEvent::Scroll { dx: 0.0, dy: num(c, 1)? }); self.off.frame(); }
            "text" => { self.off.game.input(InputEvent::Text(rest(c, 1))); self.off.frame(); }
            "cmd" => { let cmd = self.command(c)?; self.off.game.command(cmd); self.off.frame(); }
            // Stand a few metres from the nearest creature or villager and face it (for close-up shots).
            "near" => {
                let want = match a1 { "villager" => EntKind::Villager, "item" => EntKind::Item, _ => EntKind::Creature };
                let dist: f32 = opt(c, 2, 4.0);
                let snap = self.off.game.snapshot();
                let p = snap.player.pos;
                let g = &self.off.game; let reg = g.registry().cloned();
                let solid = |p: glam::Vec3| g.meshes.cell(BlockPos::from_vec(p)).is_some_and(|c| !c.is_air() && reg.as_ref().is_some_and(|r| r.bprops(c.block()).get(Prop::Solid) > 0));
                // the nearest one that can be stood in front of with a clear view
                let clear = |e: &EntView| (0..16).map(|k| { let a = k as f32 * 0.3927; e.pos + glam::Vec3::new(a.cos() * dist, 0.1, a.sin() * dist) })
                    .find(|f| (0..=8).all(|i| { let q = f.lerp(e.pos, i as f32 / 8.0); !solid(q + glam::Vec3::Y * 0.3) && !solid(q + glam::Vec3::Y * 1.6) }));
                let mut all: Vec<EntView> = snap.ents.iter().filter(|e| e.kind == want).copied().collect();
                all.sort_by(|a, b| a.pos.distance_squared(p).total_cmp(&b.pos.distance_squared(p)));
                let (e, from) = all.iter().find_map(|e| clear(e).map(|f| (*e, f))).or(all.first().map(|e| (*e, e.pos + glam::Vec3::new(dist, 0.5, 0.0)))).ok_or_else(|| format!("no {a1} in the snapshot"))?;
                let (yaw, pitch) = crate::camera::aim(from + glam::Vec3::new(0.0, 1.6, 0.0), e.pos + glam::Vec3::new(0.0, 0.8 * e.scale.max(0.5), 0.0));
                self.off.game.command(Command::SetFly(true));
                self.off.game.command(Command::Teleport { x: from.x, y: from.y, z: from.z });
                // Wait until the simulation has actually moved the player there.
                let until = crate::platform::now_s() + 3.0;
                while crate::platform::now_s() < until && (self.off.game.snapshot().player.pos - from).length() > 1.5 { self.off.frame(); }
                self.off.game.look.yaw = yaw; self.off.game.look.pitch = pitch;
                self.off.frames(6);
                self.watch = Some(e.id);
            }
            // Stand before the nearest tree of at least `height` trunk blocks (default 4) and face it.
            "tree" => {
                let want: i32 = opt(c, 1, 4);
                let g = &self.off.game; let reg = g.registry().ok_or("no world yet")?.clone(); let me = BlockPos::from_vec(g.snapshot().player.pos); let tag = Sym::new("trunk");
                let trunk = |p: BlockPos| g.meshes.cell(p).is_some_and(|c| reg.block(c.block()).tags.contains(&tag));
                let open = |p: BlockPos| g.meshes.cell(p).is_some_and(|c| c.is_air() || reg.bprops(c.block()).get(Prop::Solid) == 0);
                let mut best: Option<BlockPos> = None;
                'find: for r in 2..64i32 { for dz in -r..=r { for dx in -r..=r { if dx.abs().max(dz.abs()) != r { continue; } for y in (me.y - 16..me.y + 12).rev() {
                    let p = BlockPos::new(me.x + dx, y, me.z + dz);
                    if trunk(p) && !trunk(p.down()) && (0..want).all(|k| trunk(p.offset(0, k, 0))) && (1..=5).all(|k| open(p.offset(0, 0, k)) && open(p.offset(0, 1, k))) && !open(p.offset(0, -1, 3)) { best = Some(p); break 'find; } } } } }
                let t = best.ok_or("no tree near")?; let from = glam::Vec3::new(t.x as f32 + 0.5, t.y as f32, t.z as f32 + 3.4);
                self.off.game.command(Command::Teleport { x: from.x, y: from.y, z: from.z });
                self.off.run(0.4, |_, _| {});
                let (yaw, pitch) = crate::camera::aim(from + glam::Vec3::Y * 1.62, t.center()); self.off.game.look.yaw = yaw; self.off.game.look.pitch = pitch; self.off.frames(6);
            }
            // A newcomer who has read nothing, with real keys and mouse: `beginner <seed> <minutes>`. See beginner.rs.
            "beginner" => { let mut notes = Vec::new(); let shots = self.shots.clone(); crate::beginner::play(&mut self.off, num(c, 1)?, num(c, 2)?, &shots, &mut notes); self.log.append(&mut notes); }
            "ui" => self.ui(c)?,
            "shot" => {
                if a1.is_empty() || !a1.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-') { return Err("shot needs a plain name".into()); }
                let path = self.shots.join(format!("{a1}.png"));
                self.off.frame();
                self.off.game.capture_png(&path)?;
                self.shot_names.push(a1.to_string());
            }
            // Film strips. `strip <name> <frames> [every]`: the next frames; `catch <event> <name> [after] [timeout] [before]`: frames around the next
            // impact | kill | heavy | slash | telegraph | spell | topple | title | ripple | forming | toast. Time runs at exactly 1/60 s per frame.
            "strip" => { let (n, every) = (num::<usize>(c, 2)?, opt(c, 3, 1usize)); self.strip(a1, None, n, every, 0, 30.0)?; }
            "catch" => { let name = c.get(2).cloned().ok_or("catch <event> <name>")?; let (after, timeout, before, every) = (opt(c, 3, 14usize), opt(c, 4, 20.0f64), opt(c, 5, 2usize), opt(c, 6, 1usize)); self.strip(&name, Some(a1), after, every, before, timeout)?; }
            // Turn to the nearest creature and keep striking it: `fight on|off [seconds between blows]`.
            "fight" => { self.fight = if a1 == "off" { 0.0 } else { opt(c, 2, 0.35) }; self.foe = c.get(3).and_then(|k| self.off.game.registry()?.species_ix.get(&Sym::try_new(k)?).copied()); }
            "wound" => { let k = Sym::try_new(a1).ok_or("wound <species> <pct>")?; self.off.game.wound(k, num(c, 2)?); self.off.frame(); }
            "calm" => { self.off.game.settings.reduce_motion = a1 == "motion" || a1 == "both"; self.off.game.settings.reduce_flashes = a1 == "flashes" || a1 == "both"; self.off.frame(); }
            "plain" => { self.off.game.settings.plain_ui = a1 != "off"; self.off.frame(); }
            "third" => { self.off.game.look.third_person = a1 != "off"; self.off.frame(); }
            // What was heard and seen so far, into the report.
            "stats" => { let g = &self.off.game; self.log.push(format!("draws {} of them [opaque, cutout, water and glass, far tiles, shadow near, shadow far list] {:?}, sections {}", g.last_stats.draws, g.renderer.draw_split(), g.last_stats.sections)); let a = g.audio.stats(); let (around, sources) = g.sound.surroundings();
                self.log.push(format!("audio: device {} voices {}/{} cpu {:.1} % peak {:.2} lite {} | soundscape {:?} enclosed {:.2} sources {sources}", a.device, a.voices, a.voice_cap, a.cpu * 100.0, a.peak, a.lite, g.sound.counts, around.enclosed));
                self.log.push(format!("swing {} hp {} blows {} | events: {}", g.snapshot().player.swing, g.snapshot().hud.hp, self.blows, g.seen.list().iter().filter(|x| x.1 > 0).map(|x| format!("{} {}", x.0, x.1)).collect::<Vec<_>>().join(", "))); }
            "expect" => self.expect(c)?,
            "log" => { let g = &self.off.game; let s = g.snapshot(); let count = |k: EntKind| s.ents.iter().filter(|e| e.kind == k).count();
                self.log.push(format!("{} | tick {} pos {:.1} {:.1} {:.1} target {:?} hp {} mode {:?} creatures {} villagers {} items {} time {:.3} biome {:?} laws {} talk {:?}", rest(c, 1), s.tick, s.player.pos.x, s.player.pos.y, s.player.pos.z, s.hud.target_name, s.hud.hp, g.mode, count(EntKind::Creature), count(EntKind::Villager), count(EntKind::Item), s.sky.time, s.hud.biome, s.hud.laws.len(), s.hud.talk.as_ref().map(|t| (&t.name, t.lines.last().map(|l| &l.1), &t.chips)))); }
            "quit" => return Ok(false),
            other => return Err(format!("unknown command {other:?}")),
        }
        Ok(true)
    }

    /// One frame, striking at whatever is nearest when a fight is on.
    fn beat(&mut self) {
        let now = crate::platform::now_s();
        if self.fight > 0.0 {
            let g = &mut self.off.game;
            let snap = g.snapshot(); let eye = snap.player.pos + glam::Vec3::Y * snap.player.eye;
            if let Some(e) = snap.ents.iter().filter(|e| e.kind == EntKind::Creature && e.anim != Anim::Dead && self.foe.is_none_or(|d| d == e.def)).min_by(|a, b| a.pos.distance_squared(eye).total_cmp(&b.pos.distance_squared(eye))).copied() {
                let (yaw, pitch) = crate::camera::aim(eye, e.pos + glam::Vec3::Y * 0.5 * e.scale.clamp(0.4, 3.0));
                let snap_jump = snap.player.speed < 0.6 && snap.player.on_ground;
                g.look.yaw = yaw; g.look.pitch = pitch;
                let far = glam::Vec3::new(e.pos.x - eye.x, 0.0, e.pos.z - eye.z).length(); let stand = 1.6 + (0.55 * e.scale).min(2.2); let walk = if far > stand { 1.0 } else { 0.0 };
                g.auto_move = Some(MoveInput { dir: [0.0, walk], yaw, pitch, jump: far > stand && snap_jump, sprint: far > 3.0, crouch: false, rise: 0.0 });
                // a foe that runs is caught up with
                if far > stand + 1.6 && now >= self.next_hop { self.next_hop = now + 0.5; let d = glam::Vec3::new(eye.x - e.pos.x, 0.0, eye.z - e.pos.z).normalize_or(glam::Vec3::Z) * (stand - 0.1); self.off.game.command(Command::Teleport { x: e.pos.x + d.x, y: e.pos.y + 0.1, z: e.pos.z + d.z }); }
                if now >= self.next_blow && self.off.game.snapshot().player.target_entity == e.id { let g = &mut self.off.game; self.next_blow = now + self.fight; self.blows += 1; g.command(Command::Attack); }
            } else { g.auto_move = None; }
        } else if let Some(id) = self.watch.filter(|_| self.off.game.snapshot().hud.talk.is_none()) {
            let g = &mut self.off.game; let snap = g.snapshot(); let eye = snap.player.pos + glam::Vec3::Y * snap.player.eye; let slow = snap.player.speed < 0.6; let feet = snap.player.pos;
            if let Some(e) = snap.ents.iter().find(|e| e.id == id).copied() {
                let (yaw, pitch) = crate::camera::aim(eye, e.pos + glam::Vec3::Y * 1.1 * e.scale); let far = e.pos.distance(feet) > 3.0;
                g.look.yaw = yaw; g.look.pitch = pitch; g.auto_move = Some(MoveInput { dir: [0.0, if far { 1.0 } else { 0.0 }], yaw, pitch, jump: far && slow, sprint: false, crouch: false, rise: 0.0 });
            }
        } else if self.off.game.auto_move.is_some() { self.off.game.auto_move = None; }
        self.off.frame();
    }

    fn strip(&mut self, name: &str, event: Option<&str>, after: usize, every: usize, before: usize, timeout: f64) -> Result<(), String> {
        if name.is_empty() || !name.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-') { return Err("a strip needs a plain name".into()); }
        let (w, h) = self.off.game.size_px();
        self.off.game.fixed_dt = Some(1.0 / 60.0);
        let (after, every) = (after.clamp(1, 96), every.max(1));
        let mut frames: std::collections::VecDeque<Vec<u8>> = std::collections::VecDeque::new();
        let until = crate::platform::now_s() + timeout;
        let count = |g: &game::Game| event.map(|k| g.seen.of(k)).unwrap_or(Some(0));
        let start = count(&self.off.game);
        let mut hit = event.is_none();
        if start.is_none() { self.off.game.fixed_dt = None; return Err(format!("no such event {event:?}")); }
        while !hit && crate::platform::now_s() < until {
            self.beat();
            if before > 0 || count(&self.off.game) != start { let px = shrink(&self.off.game.renderer.capture(w, h), w, h); frames.push_back(px); }
            if count(&self.off.game) != start { hit = true; } else { while frames.len() > before { frames.pop_front(); } }
        }
        if hit { for i in 1..after * every { self.beat(); if i % every == 0 { let px = shrink(&self.off.game.renderer.capture(w, h), w, h); frames.push_back(px); } } }
        self.off.game.fixed_dt = None;
        if !hit { return Err(format!("no {} in {timeout} s", event.unwrap_or("frame"))); }
        let (tw, th) = (w / 2, h / 2); let cols = if tw > 700 { 3 } else { 4 }.min(frames.len()) as u32; let rows = (frames.len() as u32).div_ceil(cols); let gap = 4;
        let (sw, sh) = (cols * (tw + gap), rows * (th + gap));
        let mut sheet = vec![255u8; (sw * sh * 4) as usize];
        for (i, f) in frames.iter().enumerate() {
            let (x, y) = ((i as u32 % cols) * (tw + gap), (i as u32 / cols) * (th + gap));
            for r in 0..th { let (s, d) = ((r * tw * 4) as usize, (((y + r) * sw + x) * 4) as usize); let n = (tw * 4) as usize; sheet[d..d + n].copy_from_slice(&f[s..s + n]); }
        }
        game::write_png(&self.shots.join(format!("{name}.png")), sw, sh, &sheet)?;
        self.shot_names.push(name.to_string());
        Ok(())
    }

    fn command(&self, c: &[String]) -> Result<Command, String> {
        let snap = self.off.game.snapshot();
        Ok(match c.get(1).map(|s| s.as_str()).unwrap_or("") {
            "teleport" => Command::Teleport { x: num(c, 2)?, y: num(c, 3)?, z: num(c, 4)? },
            "time" => Command::SetTime(num(c, 2)?),
            "weather" => Command::SetWeather(match c.get(2).map(|s| s.as_str()).unwrap_or("") { "clear" => WeatherKind::Clear, "cloudy" => WeatherKind::Cloudy, "rain" => WeatherKind::Rain, "storm" => WeatherKind::Storm, "snow" => WeatherKind::Snow, "fog" => WeatherKind::Fog, "ash" => WeatherKind::Ash, x => return Err(format!("no weather {x}")) }),
            "skip" => Command::SkipTicks(num(c, 2)?),
            "give" => {
                let kind = match c.get(2).map(|s| s.as_str()) { Some("block") => ThingKind::Block, Some("item") => ThingKind::Item, Some("creature") => ThingKind::Creature, Some("spell") => ThingKind::Spell, _ => return Err("give block|item|creature|spell <key> [count]".into()) };
                Command::CreativeGive { thing: Thing { kind, key: Sym::try_new(c.get(3).map(|s| s.as_str()).unwrap_or("")).ok_or("bad key")? }, count: opt(c, 4, 1) }
            }
            "slot" => Command::SelectSlot(num::<u8>(c, 2)?.min(8)),
            "fly" => Command::SetFly(c.get(2).map(|s| s.as_str()) != Some("off")),
            "mode" => {
                let mut s = (*snap.hud.settings).clone();
                s.mode = match c.get(2).map(|s| s.as_str()) { Some("creative") => GameMode::Creative, Some("peaceful") => GameMode::Peaceful, _ => GameMode::Survival };
                Command::SetOptions(Box::new(s))
            }
            "say" => Command::Say { to: snap.player.target_entity, words: rest(c, 2) },
            "describe" => Command::Describe { words: rest(c, 2) },
            "fuse" => Command::Fuse { a: num(c, 2)?, b: num(c, 3)?, binder: opt(c, 4, 255) },
            "craft" => Command::Craft { recipe: Sym::try_new(c.get(2).map(|s| s.as_str()).unwrap_or("")).ok_or("bad recipe key")?, count: opt(c, 3, 1), material: opt(c, 4, 255) },
            "learn" => { let reg = self.off.game.registry().ok_or("no world yet")?; let k = c.get(2).map(|s| s.as_str()).unwrap_or(""); Command::LearnSpell { spell: reg.spells.iter().find(|s| s.key.as_str() == k).cloned().ok_or("no such spell")? } }
            "options" => { let mut s = (*snap.hud.settings).clone(); for kv in &c[2..] { let Some((k, v)) = kv.split_once('=') else { continue }; match k { "difficulty" => s.difficulty = match v { "gentle" => Difficulty::Gentle, "hard" => Difficulty::Hard, "brutal" => Difficulty::Brutal, _ => Difficulty::Fair }, "animals" => s.creature_pct = v.parse().map_err(|_| "bad number")?, "magic" => s.magic_pct = v.parse().map_err(|_| "bad number")?, _ => return Err(format!("unknown option {k}")) } } Command::SetOptions(Box::new(s)) }
            "tie" => Command::LinkClues { a: Sym::try_new(c.get(2).map(|s| s.as_str()).unwrap_or("")).ok_or("bad card")?, b: Sym::try_new(c.get(3).map(|s| s.as_str()).unwrap_or("")).ok_or("bad card")? },
            "cast" => Command::Cast { spell: Sym::try_new(c.get(2).map(|s| s.as_str()).unwrap_or("")).ok_or("bad spell key")? },
            "respawn" => Command::Respawn, "place" => Command::Place, "use" => Command::Use, "pick" => Command::Pick, "attack" => Command::Attack,
            "dig" => Command::Dig(c.get(2).map(|s| s.as_str()) != Some("off")),
            other => return Err(format!("unknown cmd {other:?}")),
        })
    }

    fn ui(&mut self, c: &[String]) -> Result<(), String> {
        let g = &mut self.off.game;
        match c.get(1).map(|s| s.as_str()).unwrap_or("") {
            "play" => g.ui_action(UiAction::Play),
            "home" => g.ui_action(UiAction::SaveAndQuit),
            "resume" => g.ui_action(UiAction::Resume),
            "quit" => g.ui_action(UiAction::QuitApp),
            "screenshot" => g.ui_action(UiAction::Screenshot),
            "open" => g.ui_action(UiAction::OpenWorld(rest(c, 2))),
            "new" => g.ui_action(UiAction::CreateWorld { name: rest(c, 2), settings: Box::default(), words: String::new() }),
            "fork" => g.ui_action(UiAction::ForkWorld(String::new())),
            "export" => { g.export_override = Some(PathBuf::from(rest(c, 2))); g.ui_action(UiAction::ExportWorld(String::new())); }
            "import" => g.open_file(PathBuf::from(rest(c, 2))),
            other => return Err(format!("unknown ui action {other:?}")),
        }
        self.off.frames(3);
        Ok(())
    }

    fn expect(&mut self, c: &[String]) -> Result<(), String> {
        let g = &self.off.game;
        let snap = g.snapshot();
        let ok = match c.get(1).map(|s| s.as_str()).unwrap_or("") {
            "playing" => g.mode == Mode::Playing,
            "home" => g.mode == Mode::Home,
            "tick_ge" => snap.tick >= num(c, 2)?,
            "columns_ge" => g.meshes.columns() >= num(c, 2)?,
            "meshes_ge" => g.meshes.meshed >= num(c, 2)?,
            "alive" => !snap.player.dead,
            "no_stall" => g.sim_shared().is_none_or(|s| s.stall_ns.load(Relaxed) == 0),
            "file" => Path::new(&rest(c, 2)).exists(),
            "target" => snap.hud.target_name.to_lowercase().contains(&rest(c, 2).to_lowercase()),
            other => return Err(format!("unknown expectation {other:?}")),
        };
        if ok { Ok(()) } else { Err("expectation failed".into()) }
    }

    fn report(&mut self, secs: f64) -> String {
        let g = &mut self.off.game;
        let (p50, p99) = (g.frame_ms.percentile(0.5), g.frame_ms.percentile(0.99));
        let snap = g.snapshot();
        let mut s = String::new();
        let _ = write!(s, "{{\n  \"ok\": {},\n  \"seconds\": {:.2},\n  \"frames\": {},\n  \"frame_ms_median\": {:.3},\n  \"frame_ms_p99\": {:.3},\n  \"tick\": {},\n  \"playing\": {},\n  \"columns\": {},\n  \"meshes\": {},\n", self.failures.is_empty(), secs, g.frames, p50, p99, snap.tick, g.mode == Mode::Playing, g.meshes.columns(), g.meshes.meshed);
        let _ = write!(s, "  \"player\": [{:.2}, {:.2}, {:.2}],\n  \"shots\": {},\n  \"log\": {},\n  \"failures\": {}\n}}", snap.player.pos.x, snap.player.pos.y, snap.player.pos.z, json_list(&self.shot_names), json_list(&self.log), json_list(&self.failures));
        s
    }
}

pub fn json_str(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2); o.push('"');
    for c in s.chars() { match c { '"' => o.push_str("\\\""), '\\' => o.push_str("\\\\"), '\n' => o.push_str("\\n"), '\t' => o.push_str("\\t"), c if (c as u32) < 0x20 => { let _ = write!(o, "\\u{:04x}", c as u32); } c => o.push(c) } }
    o.push('"'); o
}
pub fn json_list(v: &[String]) -> String { format!("[{}]", v.iter().map(|s| json_str(s)).collect::<Vec<_>>().join(", ")) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn script_lines_split_with_quotes_and_comments() {
        assert_eq!(words("  text \"the moon is a god\"  # said to Maren"), ["text", "the moon is a god"]);
        assert_eq!(words("cmd teleport 10 100 -4"), ["cmd", "teleport", "10", "100", "-4"]);
        assert!(words("# only a comment").is_empty());
        assert_eq!(json_str("a\"b\n"), "\"a\\\"b\\n\"");
    }
}
