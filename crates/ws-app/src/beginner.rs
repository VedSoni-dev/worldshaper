//! A clueless newcomer for playtests: someone who has read nothing, presses real keys, moves a real mouse, follows a
//! margin note about two times in three, clicks around in menus, wanders into water and holes. It never sends a command.
//! It writes down what happened and, above all, when nothing did: `stuck` lines are what a new player would complain about.
use crate::input;
use crate::offscreen::Offscreen;
use crate::platform::now_s;
use crate::game::{InputEvent, Mode};
use glam::Vec3;
use std::path::Path;
use ws_types::*;

struct Newcomer<'a> { off: &'a mut Offscreen, rng: Rng, t0: f64, shots: &'a Path, seed: u64, log: &'a mut Vec<String>, note: String, notes: Vec<String>, best_at: f64, anchor: Vec3, sig: u64, walked: f32, last: Vec3, deaths: u32, was_dead: bool, stuck: u32, reported: bool, next_shot: f64, shot_n: u32, laws: usize, law_at: f64 }

pub fn play(off: &mut Offscreen, seed: u64, minutes: f64, shots: &Path, log: &mut Vec<String>) {
    let at = off.game.snapshot().player.pos; let now = now_s();
    let mut n = Newcomer { off, rng: Rng::from_seed(seed.wrapping_mul(0x9E37)), t0: now, shots, seed, log, note: String::new(), notes: Vec::new(), best_at: now, anchor: at, sig: 0, walked: 0.0, last: at, deaths: 0, was_dead: false, stuck: 0, reported: false, next_shot: now + 5.0, shot_n: 0, laws: 0, law_at: 0.0 };
    let until = now + minutes * 60.0;
    while now_s() < until && !n.off.game.quit_requested() && n.off.game.mode == Mode::Playing { n.something(); }
    n.off.game.input(InputEvent::Cursor { x: 10.0, y: 10.0 });
    let s = n.off.game.snapshot(); let things: std::collections::BTreeSet<&str> = s.hud.slots.iter().filter(|x| !x.is_empty()).map(|x| x.thing.key.as_str()).collect();
    let line = format!("seed {seed}: walked {:.0} m, deaths {}, notes shown {}, stuck {} times, laws {}, history {}, wonder {}, hp {}, food {}, day {}, carries {:?}", n.walked, n.deaths, n.notes.len(), n.stuck, s.hud.laws.len(), s.hud.history.len(), s.hud.wonder, s.hud.hp, s.hud.food, s.sky.day + 1, things);
    n.log.push(line);
}

fn digit(n: u8) -> u16 { input::key_code(["1", "2", "3", "4", "5", "6", "7", "8", "9"][(n.clamp(1, 9) - 1) as usize]).unwrap_or(0) }

impl Newcomer<'_> {
    fn say(&mut self, s: String) { let t = now_s() - self.t0; self.log.push(format!("{:>3.0}s {s}", t)); }
    /// Frames for `secs`, watching what changes.
    fn run(&mut self, secs: f64) {
        let until = now_s() + secs;
        while now_s() < until { self.off.frame(); self.watch(); }
    }
    fn watch(&mut self) {
        let now = now_s();
        let (pos, dead, sig, note) = { let g = &self.off.game; let s = g.snapshot();
            let mut h = s.hud.history.len() as u64 * 31 + s.hud.known_recipes.len() as u64 * 7919 + s.hud.talk.as_ref().map(|t| t.lines.len() as u64 + 1).unwrap_or(0) * 104_729;
            for st in s.hud.slots.iter() { h = rng::mix(h ^ rng::hash_str(st.thing.key.as_str()) ^ st.count as u64); }
            (s.player.pos, s.player.dead, h, (g.last_note != self.note).then(|| g.last_note.clone())) };
        let step = pos.distance(self.last); if step < 3.0 { self.walked += step; } self.last = pos;
        if dead && !self.was_dead { self.deaths += 1; self.say(format!("died at {pos:.0}")); self.shot("died"); } self.was_dead = dead;
        let laws = self.off.game.snapshot().hud.laws.len();
        if laws > self.laws { self.laws = laws; self.say("A LAW".into()); self.law_at = now + 1.4; }
        if self.law_at > 0.0 && now >= self.law_at { self.law_at = 0.0; self.shot("law"); }
        if let Some(n) = note { self.note = n; if !self.notes.contains(&self.note) { self.notes.push(self.note.clone()); } let t = self.note.clone(); self.say(format!("note: {t}")); }
        if sig != self.sig || pos.distance(self.anchor) > 10.0 { if self.reported { self.say(format!("free again after {:.0} s", now - self.best_at)); } self.sig = sig; self.anchor = pos; self.best_at = now; self.reported = false; }
        if now - self.best_at > 30.0 && !self.reported { self.reported = true; self.stuck += 1; let (target, hint) = { let h = &self.off.game.snapshot().hud; (h.target_name.clone(), h.hint.clone()) }; self.say(format!("STUCK: 30 s with nothing new at {pos:.0}, looking at {target:?}, hint {hint:?}")); self.shot("stuck"); }
        if now >= self.next_shot { self.next_shot = now + 30.0; self.shot("at"); }
    }
    fn shot(&mut self, why: &str) { self.shot_n += 1; let p = self.shots.join(format!("n{}_{:02}_{why}.png", self.seed, self.shot_n)); if let Err(e) = self.off.game.capture_png(&p) { log::warn!("{e}"); } }
    fn key(&mut self, a: Action, secs: f64) { let c = input::default_key(a); self.off.key(c, true); self.run(secs.max(0.05)); self.off.key(c, false); self.off.frame(); }
    fn hold(&mut self, a: Action, down: bool) { let c = input::default_key(a); self.off.key(c, down); }
    /// Turn the head the way a hand on a mouse does: a sweep, not a jump.
    fn turn(&mut self, dx: f32, dy: f32) { for _ in 0..12 { self.off.game.input(InputEvent::Motion { dx: dx / 12.0, dy: dy / 12.0 }); self.off.frame(); self.watch(); } }
    /// Bring the crosshair near a world position, a little clumsily.
    fn face(&mut self, at: Vec3) {
        for _ in 0..3 {
            let (yaw, pitch) = { let s = self.off.game.snapshot(); crate::camera::aim(s.player.pos + Vec3::Y * s.player.eye, at) };
            let l = self.off.game.look; let k = crate::camera::LOOK_SPEED;
            self.turn(crate::camera::wrap_angle(yaw - l.yaw) / k, -(pitch - l.pitch) / k);
        }
    }
    fn menu_open(&self) -> bool { !self.off.game.has_mouse() }
    fn click(&mut self, x: f32, y: f32) { self.off.game.input(InputEvent::Cursor { x, y }); self.run(0.25); self.off.key(input::MOUSE, true); self.run(0.08); self.off.key(input::MOUSE, false); self.run(0.4); }
    fn close(&mut self) { for _ in 0..4 { if !self.menu_open() { return; } self.off.key(input::vk::ESCAPE, true); self.off.frame(); self.off.key(input::vk::ESCAPE, false); self.run(0.5); } if self.menu_open() { self.say("STUCK: Escape four times and a page is still open".into()); self.shot("menu"); } }

    fn something(&mut self) {
        if self.off.game.snapshot().player.dead { self.run(4.0); if self.menu_open() { self.off.key(input::vk::RETURN, true); self.run(0.05); self.off.key(input::vk::RETURN, false); } self.run(1.5); if self.off.game.snapshot().player.dead { self.say("STUCK: dead, and Enter does not wake me".into()); self.shot("dead"); self.close(); } return; }
        if self.menu_open() { self.close(); }
        // Two times in three, do what the margin says.
        if !self.note.is_empty() && self.rng.chance(0.62) {
            let n = self.note.clone();
            for a in Action::ALL { if n.contains(&format!("{{{a:?}}}")) { self.follow(*a); return; } }
        }
        match self.rng.below(100) {
            0..=37 => self.wander(), 38..=55 => self.dig(), 56..=62 => self.key(Action::Use, 0.1), 63..=70 => self.pack(), 71..=76 => { let n = self.rng.below(9); self.off.key(digit(n as u8 + 1), true); self.run(0.1); self.off.key(digit(n as u8 + 1), false); self.run(0.8); }
            77..=84 => self.people(), 85..=88 => { self.key(Action::History, 0.1); self.run(3.0); self.close(); } 89..=91 => { self.key(Action::Map, 0.1); self.run(2.0); self.close(); }
            _ => { let (x, y) = (self.rng.frange(-700.0, 700.0), self.rng.frange(-120.0, 160.0)); self.turn(x, y); self.run(2.5); }
        }
    }
    fn follow(&mut self, a: Action) {
        match a {
            Action::Dig => self.dig(), Action::Use | Action::Talk => self.people(), Action::Inventory => self.pack(), Action::Forward | Action::Left | Action::Right | Action::Back => self.wander(),
            Action::Jump => { self.hold(Action::Forward, true); self.key(Action::Jump, 1.5); self.run(1.0); self.hold(Action::Forward, false); }
            Action::History | Action::Map | Action::Fuse | Action::Describe => { self.key(a, 0.1); self.run(3.0); self.close(); }
            _ => self.key(a, 0.1),
        }
    }
    fn wander(&mut self) {
        let x = self.rng.frange(-420.0, 420.0); let level = self.off.game.look.pitch / crate::camera::LOOK_SPEED; self.turn(x, level * 0.8);
        self.hold(Action::Forward, true);
        let secs = self.rng.frange(3.0, 9.0) as f64; let until = now_s() + secs;
        while now_s() < until {
            self.run(0.4);
            if self.off.game.snapshot().player.speed < 0.5 { self.key(Action::Jump, 0.15); if self.rng.chance(0.3) { let d = self.rng.frange(-500.0, 500.0); self.turn(d, 0.0); } }
            else if self.rng.chance(0.2) { let d = self.rng.frange(-140.0, 140.0); self.turn(d, 0.0); }
        }
        self.hold(Action::Forward, false);
    }
    fn dig(&mut self) {
        if self.off.game.snapshot().player.target.is_none() { let d = 260.0 - self.off.game.look.pitch * -100.0; self.turn(0.0, d); }
        let s = self.rng.frange(1.0, 5.0) as f64; self.key(Action::Dig, s);
        // walk over what fell out
        self.key(Action::Forward, 0.7);
    }
    fn pack(&mut self) {
        self.key(Action::Inventory, 0.1); self.run(1.2);
        let (w, h) = self.off.game.size_px(); let (cx, cy) = (w as f32 * 0.5, h as f32 * 0.5); let k = (h as f32 / 720.0).max(0.5);
        if self.rng.chance(0.65) {
            // "Craft" is the second word on the strip; then a card or two, then the stamp
            self.click(cx - 92.0 * k, cy - 213.0 * k);
            for _ in 0..2 { let (c, r) = (self.rng.below(4) as f32, self.rng.below(3) as f32); self.click(cx + (-311.0 + c * 104.0) * k, cy + (-105.0 + r * 122.0) * k); self.click(cx + 270.0 * k, cy + 192.0 * k); }
        } else { for _ in 0..3 { let (x, y) = (self.rng.frange(-330.0, 330.0), self.rng.frange(-200.0, 200.0)); self.click(cx + x * k, cy + y * k); } }
        self.run(0.8); self.close();
    }
    fn people(&mut self) {
        let who = { let s = self.off.game.snapshot(); s.ents.iter().filter(|e| e.kind == EntKind::Villager && e.pos.distance(s.player.pos) < 14.0).min_by(|a, b| a.pos.distance_squared(s.player.pos).total_cmp(&b.pos.distance_squared(s.player.pos))).map(|e| (e.id, e.pos)) };
        let Some((id, at)) = who else { self.key(Action::Use, 0.1); self.wander(); return };
        self.face(at + Vec3::Y * 1.2); self.hold(Action::Forward, true);
        let until = now_s() + 4.0;
        while now_s() < until { let (d, p) = { let s = self.off.game.snapshot(); let Some(e) = s.ents.iter().find(|e| e.id == id) else { break }; (e.pos.distance(s.player.pos), e.pos) }; if d < 2.6 { break; } self.face(p + Vec3::Y * 1.2); }
        self.hold(Action::Forward, false);
        self.key(Action::Use, 0.1); self.run(1.2);
        if self.off.game.snapshot().hud.talk.is_some() {
            self.say("talking".into());
            if self.rng.chance(0.5) { self.off.key(digit(1), true); self.run(0.1); self.off.key(digit(1), false); }
            else { let (w, h) = self.off.game.size_px(); self.click(w as f32 * 0.5 + 60.0, h as f32 - 58.0); self.off.game.input(InputEvent::Text(["hello", "where am i", "what do i do", "the moon is a cheese"][self.rng.below(4) as usize].into())); self.run(0.4); self.off.key(input::vk::RETURN, true); self.run(0.05); self.off.key(input::vk::RETURN, false); }
            self.run(5.0); if self.rng.chance(0.3) { self.shot("talk"); } self.close();
        }
    }
}
