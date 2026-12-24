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
    let mut home = args.path("--home").unwrap_or_else(|| shots.join("home"));
    for (_, c) in &lines {
        match (c[0].as_str(), c.get(1).map(|s| s.as_str()), c.get(2)) {
            ("size", Some(a), Some(b)) => { w = a.parse().unwrap_or(w).clamp(320, 3840); h = b.parse().unwrap_or(h).clamp(200, 2160); }
            ("home", Some(d), _) => home = PathBuf::from(d),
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

    let opts = GameOpts { start, automation: true, workers: args.workers(), job_delay_ms: args.num("--job-delay-ms", 0), lock_quality: true };
    let mut off = match Offscreen::new(w, h, opts) { Ok(o) => o, Err(e) => { eprintln!("bot: renderer failed: {e}"); return 1; } };
    off.game.screenshot_dir = Some(shots.clone());
    let mut bot = Bot { off, shots: shots.clone(), failures: Vec::new(), shot_names: Vec::new(), log: Vec::new() };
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

struct Bot { off: Offscreen, shots: PathBuf, failures: Vec<String>, shot_names: Vec<String>, log: Vec<String> }

fn num<T: std::str::FromStr>(c: &[String], i: usize) -> Result<T, String> { c.get(i).ok_or_else(|| format!("missing argument {i}"))?.parse().map_err(|_| format!("bad number {:?}", c[i])) }
fn opt<T: std::str::FromStr>(c: &[String], i: usize, d: T) -> T { c.get(i).and_then(|s| s.parse().ok()).unwrap_or(d) }
fn rest(c: &[String], from: usize) -> String { c.get(from..).map(|w| w.join(" ")).unwrap_or_default() }
fn key(name: &str) -> Result<u16, String> { input::key_code(name).ok_or_else(|| format!("unknown key {name:?}")) }

impl Bot {
    fn step(&mut self, c: &[String]) -> Result<bool, String> {
        let a1 = c.get(1).map(|s| s.as_str()).unwrap_or("");
        match c[0].as_str() {
            "size" | "home" | "world" => {}
            "wait" => self.off.run(num::<f64>(c, 1)?, |_, _| {}),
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
            "look" => { self.off.game.look.yaw = num::<f32>(c, 1)?.to_radians(); self.off.game.look.pitch = opt::<f32>(c, 2, 0.0).to_radians().clamp(-crate::camera::PITCH_LIMIT, crate::camera::PITCH_LIMIT); self.off.frame(); }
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
                let e = snap.ents.iter().filter(|e| e.kind == want).min_by(|a, b| (a.pos - p).length_squared().total_cmp(&(b.pos - p).length_squared())).copied().ok_or_else(|| format!("no {a1} in the snapshot"))?;
                let from = e.pos + glam::Vec3::new(dist, 0.5, 0.0);
                let (yaw, pitch) = crate::camera::aim(from + glam::Vec3::new(0.0, 1.6, 0.0), e.pos + glam::Vec3::new(0.0, 0.8 * e.scale.max(0.5), 0.0));
                self.off.game.command(Command::SetFly(true));
                self.off.game.command(Command::Teleport { x: from.x, y: from.y, z: from.z });
                // Wait until the simulation has actually moved the player there.
                let until = crate::platform::now_s() + 3.0;
                while crate::platform::now_s() < until && (self.off.game.snapshot().player.pos - from).length() > 1.5 { self.off.frame(); }
                self.off.game.look.yaw = yaw; self.off.game.look.pitch = pitch;
                self.off.frames(6);
            }
            "ui" => self.ui(c)?,
            "shot" => {
                if a1.is_empty() || !a1.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-') { return Err("shot needs a plain name".into()); }
                let path = self.shots.join(format!("{a1}.png"));
                self.off.frame();
                self.off.game.capture_png(&path)?;
                self.shot_names.push(a1.to_string());
            }
            "expect" => self.expect(c)?,
            "log" => { let g = &self.off.game; let s = g.snapshot(); let count = |k: EntKind| s.ents.iter().filter(|e| e.kind == k).count();
                self.log.push(format!("{} | tick {} pos {:.1} {:.1} {:.1} target {:?} hp {} mode {:?} creatures {} villagers {} items {} time {:.3} biome {:?} laws {}", rest(c, 1), s.tick, s.player.pos.x, s.player.pos.y, s.player.pos.z, s.hud.target_name, s.hud.hp, g.mode, count(EntKind::Creature), count(EntKind::Villager), count(EntKind::Item), s.sky.time, s.hud.biome, s.hud.laws.len())); }
            "quit" => return Ok(false),
            other => return Err(format!("unknown command {other:?}")),
        }
        Ok(true)
    }

    fn command(&self, c: &[String]) -> Result<Command, String> {
        let snap = self.off.game.snapshot();
        Ok(match c.get(1).map(|s| s.as_str()).unwrap_or("") {
            "teleport" => Command::Teleport { x: num(c, 2)?, y: num(c, 3)?, z: num(c, 4)? },
            "time" => Command::SetTime(num(c, 2)?),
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
