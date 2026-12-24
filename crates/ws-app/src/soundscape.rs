//! Turns what the game shows into what it sounds like. The sim says what happened (`RenderEvent`) and what is there
//! (`Snapshot`); this file decides what that should sound like: footsteps by surface and pace, landings, breath and
//! heartbeat, creature voices by body, size and mood, villager speech and village life, spells in three stages,
//! looping sources found in the blocks around the player, walls that muffle, rooms that ring, and the music's cues.
//!
//! Hook-up (see docs/build/audio.md): `frame` once per frame, `event` for every `RenderEvent`, `ui` for
//! `UiAction::Sound`, `reset` when a world opens or closes. Nothing here allocates per frame once warm.
use ws_audio::{Audio, Call, Cue, Emitter, EmitterKind, Scene, SpellStage as Stage, Sting, Surround};
use ws_types::glam::Vec3;
use ws_types::*;

const MATS: [&str; 16] = ["grass", "soil", "stone", "wood", "sand", "snow", "water", "leaf", "metal", "glass", "cloth", "mud", "ice", "gravel", "crystal", "plant"];
/// Rays used to measure the room: up, down, the compass, and the upper diagonals.
const RAYS: [[f32; 3]; 14] = [[0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0],
    [0.7, 0.0, 0.7], [-0.7, 0.0, 0.7], [0.7, 0.0, -0.7], [-0.7, 0.0, -0.7], [0.6, 0.6, 0.5], [-0.6, 0.6, 0.5], [0.5, 0.6, -0.6], [-0.5, 0.6, -0.6]];
const RAY_LEN: i32 = 24;

/// What the soundscape needs each frame.
pub struct FrameIn<'a> {
    pub snap: &'a Snapshot, pub reg: Option<&'a Registry>, pub cam_pos: Vec3, pub cam_forward: Vec3, pub dt: f32,
    /// Home screen or any full-screen menu: the world is turned down and the menu theme plays.
    pub menu: bool, pub paused: bool,
    /// 100 = normal.
    pub mood: f32, pub biome: Sym,
}
type Cells<'a> = &'a dyn Fn(BlockPos) -> Option<Cell>;

#[derive(Clone, Copy, Default)]
struct Heard { id: EntityId, seen: u32, next_idle: f32, last_call: f32, anim: Anim, hurt: u8, pos: Vec3, work_next: f32, voice: Sym }
#[derive(Clone, Copy, Default)]
struct Flying { id: EntityId, seen: u32, pos: Vec3 }
#[derive(Clone, Copy, Default)]
struct Cluster { key: u32, kind: u8, n: u16, sum: Vec3 }

/// What the soundscape has done so far, for tests and the debug overlay.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counts { pub steps: u32, pub landings: u32, pub creature_calls: u32, pub speech: u32, pub spells: u32, pub revoiced: u32 }

pub struct Soundscape {
    pub counts: Counts,
    t: f32, frame: u32, rng: Rng,
    step_keys: [[Sym; 16]; 4], // step, land, slide, hit
    // player
    foot_t: f32, left_foot: bool, was_ground: bool, air_top: f32, was_in_water: bool, was_under: bool, sprint_t: f32, breath_t: f32, heart_t: f32, swing: u8, selected: u8, last_pos: Vec3, tick: u64,
    hp: u16, laws: usize, gifts: u32, wonder: u16, crate_open: bool, low_breath: bool, last_law_sound: f32, leaves_t: f32,
    // surroundings
    ray: usize, ray_hit: [f32; 14], around: Surround, scan_y: i32, clusters: [Cluster; 32], building: [Cluster; 32], emitters: Vec<Emitter>, occ_i: usize,
    lut: Vec<u8>, lut_for: usize,
    // others
    /// Effects waiting a frame to see whether the sim also sent a sound for them, and where sounds were just heard.
    fx: Vec<(Vec3, Sym, f32)>, sounded: [(Vec3, f32); 12], sounded_i: usize,
    /// The sim reports spell stages itself (newer builds): then the guesses from `cast` sounds and flying lights are switched off.
    spell_events: bool,
    heard: Vec<Heard>, flying: Vec<Flying>, last_spell: Option<(SpellVerb, SpellForm, Option<Prop>, f32)>, echo_t: f32, gust_t: f32, song_t: f32, boss_t: f32, tension: f32,
}

impl Default for Soundscape { fn default() -> Self { Self::new() } }

impl Soundscape {
    pub fn new() -> Soundscape {
        let key = |p: &str, m: &str| Sym::new(&format!("{p}_{m}"));
        Soundscape {
            counts: Counts::default(),
            t: 0.0, frame: 0, rng: Rng::from_seed(0x50FD), step_keys: [std::array::from_fn(|i| key("step", MATS[i])), std::array::from_fn(|i| key("land", MATS[i])), std::array::from_fn(|i| key("slide", MATS[i])), std::array::from_fn(|i| key("hit", MATS[i]))],
            foot_t: 0.0, left_foot: false, was_ground: true, air_top: 0.0, was_in_water: false, was_under: false, sprint_t: 0.0, breath_t: 0.0, heart_t: 0.0, swing: 0, selected: 0, last_pos: Vec3::ZERO, tick: 0,
            hp: 0, laws: 0, gifts: 0, wonder: 0, crate_open: false, low_breath: false, last_law_sound: -100.0, leaves_t: 0.0,
            ray: 0, ray_hit: [RAY_LEN as f32; 14], around: Surround::default(), scan_y: -4, clusters: [Cluster::default(); 32], building: [Cluster::default(); 32], emitters: Vec::with_capacity(32), occ_i: 0,
            lut: Vec::new(), lut_for: 0, fx: Vec::with_capacity(16), sounded: [(Vec3::ZERO, -10.0); 12], sounded_i: 0, spell_events: false, heard: Vec::with_capacity(64), flying: Vec::with_capacity(16), last_spell: None, echo_t: 20.0, gust_t: 15.0, song_t: 30.0, boss_t: 0.0, tension: 0.0,
        }
    }
    /// The room as last measured, and how many steady sources are in earshot.
    pub fn surroundings(&self) -> (Surround, usize) { (self.around, self.emitters.len()) }
    /// A world opened or closed: forget who was near and what was heard.
    pub fn reset(&mut self) { let keys = self.step_keys; *self = Soundscape::new(); self.step_keys = keys; }

    // ---------- blocks ----------
    fn material(&self, reg: &Registry, c: Cell) -> usize {
        let s = reg.block(c.block()).sound;
        let k = s.as_str();
        let m = k.split_once('_').map(|x| x.1).unwrap_or("");
        MATS.iter().position(|x| *x == m).unwrap_or_else(|| { let d = reg.block(c.block()); let has = |t: &str| d.tags.iter().any(|x| x.as_str() == t);
            if has("wood") || has("trunk") { 3 } else if has("soil") { 1 } else if has("sand") { 4 } else if has("metal") { 8 } else if has("glass") { 9 } else if has("cloth") { 10 } else if has("leaf") { 7 } else if has("plant") || has("crop") { 15 } else if has("ice") { 12 } else if has("crystal") { 14 } else if has("liquid") { 6 } else { 2 } })
    }
    fn solid(reg: &Registry, c: Cell) -> f32 { if c.is_air() { 0.0 } else { let p = reg.bprops(c.block()); if p.get(Prop::Solid) < 50 { 0.0 } else if p.get(Prop::Opaque) < 50 { 0.45 } else { 1.0 } } }
    /// 0 clear line .. 1 thick walls between two points.
    fn occlusion(reg: &Registry, cells: Cells, from: Vec3, to: Vec3) -> f32 {
        let d = to - from; let len = d.length();
        if len < 1.5 { return 0.0; }
        let n = (len as i32).clamp(1, 20); let step = d / (n as f32 + 1.0);
        let mut walls = 0.0;
        for i in 1..=n { if let Some(c) = cells(BlockPos::from_vec(from + step * i as f32)) { walls += Self::solid(reg, c); } }
        (walls * 0.3).min(1.0)
    }
    /// What a block sounds like when it just sits there: 0 nothing, else `EmitterKind as u8 + 1`; water is decided by its neighbours.
    fn build_lut(&mut self, reg: &Registry) {
        self.lut.clear();
        for d in &reg.blocks {
            let k = d.key.as_str(); let has = |t: &str| d.tags.iter().any(|x| x.as_str() == t);
            let hot = d.props.get(Prop::Heat) >= 50;
            let running = ["_turning", "_spinning", "_running", "_live", "_blowing", "_lit", "_on", "_awake", "_cold", "_wet"].iter().any(|s| k.ends_with(s));
            let v = if has("liquid") || d.props.get(Prop::Fluid) >= 50 { if hot { EmitterKind::Lava as u8 + 1 } else { 100 } }
                else if has("machine") { if !running { 0 } else if k.contains("vent") || k.contains("funnel") { EmitterKind::Draught as u8 + 1 } else if k.contains("spout") || k.contains("mist") { EmitterKind::Stream as u8 + 1 } else if k.contains("ember") || k.contains("lamp") { EmitterKind::Fire as u8 + 1 } else { EmitterKind::Machine as u8 + 1 } }
                else if d.station == StationKind::Forge { EmitterKind::Forge as u8 + 1 }
                else if matches!(d.station, StationKind::Hearth | StationKind::Kiln) || k.contains("fire") || (hot && d.props.get(Prop::Glow) >= 30) || k == "torch" { EmitterKind::Fire as u8 + 1 }
                else if k.contains("hive") { EmitterKind::Hive as u8 + 1 }
                else if d.station == StationKind::Resonator || (has("crystal") && d.props.get(Prop::Glow) >= 20) || k.contains("keening") { EmitterKind::Crystal as u8 + 1 }
                else { 0 };
            self.lut.push(v);
        }
        self.lut_for = reg as *const Registry as usize;
    }

    /// One layer of the 17 x 9 x 17 box around the player per frame; a full pass every nine frames.
    fn scan(&mut self, reg: &Registry, cells: Cells, head: Vec3) {
        if self.lut_for != reg as *const Registry as usize || self.lut.len() != reg.blocks.len() { self.build_lut(reg); }
        let c0 = BlockPos::from_vec(head);
        let y = c0.y + self.scan_y;
        for dz in -8..=8 { for dx in -8..=8 {
            let p = BlockPos::new(c0.x + dx, y, c0.z + dz);
            let Some(c) = cells(p) else { continue };
            if c.is_air() { continue; }
            let mut k = self.lut.get(c.block().0 as usize).copied().unwrap_or(0);
            if k == 0 { continue; }
            if k == 100 {
                // still water is silent; water with open air beside it is running over an edge
                let air = |q: BlockPos| cells(q).is_some_and(|x| x.is_air());
                if !air(BlockPos::new(p.x + 1, p.y, p.z)) && !air(BlockPos::new(p.x - 1, p.y, p.z)) && !air(BlockPos::new(p.x, p.y, p.z + 1)) && !air(BlockPos::new(p.x, p.y, p.z - 1)) { continue; }
                let column = cells(BlockPos::new(p.x, p.y - 1, p.z)).is_some_and(|x| self.lut.get(x.block().0 as usize) == Some(&100)) && cells(BlockPos::new(p.x, p.y + 1, p.z)).is_some_and(|x| self.lut.get(x.block().0 as usize) == Some(&100));
                k = if column { EmitterKind::Falls as u8 + 1 } else { EmitterKind::Stream as u8 + 1 };
            }
            // sources of one kind within a few metres are one source
            let key = (k as u32) << 24 | ((p.x >> 2) as u32 & 0xFF) << 16 | ((p.y >> 2) as u32 & 0xFF) << 8 | ((p.z >> 2) as u32 & 0xFF);
            let slot = match self.building.iter().position(|b| b.n > 0 && b.key == key) { Some(i) => Some(i), None => self.building.iter().position(|b| b.n == 0) };
            if let Some(i) = slot { let b = &mut self.building[i]; b.key = key; b.kind = k - 1; b.n += 1; b.sum += Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.5, p.z as f32 + 0.5); }
        } }
        self.scan_y += 1;
        if self.scan_y > 4 {
            self.scan_y = -4;
            self.clusters = self.building; self.building = [Cluster::default(); 32];
            // keep occlusion already measured for sources that are still there
            let old: [(u32, f32); 32] = std::array::from_fn(|i| self.emitters.get(i).map(|e| (e.id, e.occlusion)).unwrap_or((0, 0.0)));
            self.emitters.clear();
            for c in self.clusters.iter().filter(|c| c.n > 0) {
                let kind = EmitterKind::ALL[c.kind as usize % EmitterKind::ALL.len()];
                let id = c.key | 1;
                let occ = old.iter().find(|o| o.0 == id).map(|o| o.1).unwrap_or(0.3);
                self.emitters.push(Emitter { id, kind, at: c.sum / c.n as f32, gain: (0.45 + 0.12 * c.n as f32).min(1.2), occlusion: occ });
            }
        }
    }

    // ---------- per frame ----------
    pub fn frame(&mut self, audio: &mut Audio, f: &FrameIn, cells: Cells) {
        let dt = f.dt.clamp(0.0, 0.1);
        self.t += dt; self.frame = self.frame.wrapping_add(1);
        audio.listener_facing(f.cam_pos, f.cam_forward);
        let snap = f.snap; let sky = &snap.sky; let hud = &snap.hud; let pl = &snap.player;
        let playing = !f.menu && !f.paused && snap.publish_ns != 0;
        let head = Vec3::new(pl.pos.x, pl.pos.y + pl.eye.max(0.5), pl.pos.z);

        // --- the room, the height, the steady sources
        if let (true, Some(reg)) = (playing, f.reg) {
            for _ in 0..2 {
                let d = RAYS[self.ray]; let mut hit = RAY_LEN as f32;
                for i in 1..=RAY_LEN { let p = head + Vec3::new(d[0], d[1], d[2]) * i as f32; if cells(BlockPos::from_vec(p)).is_some_and(|c| Self::solid(reg, c) >= 1.0) { hit = i as f32; break; } }
                self.ray_hit[self.ray] = hit; self.ray = (self.ray + 1) % RAYS.len();
            }
            // the sky counts three times: a roof is what makes a room
            let (mut closed, mut total, mut dist, mut dn) = (0.0, 0.0, 0.0, 0.0);
            for (i, h) in self.ray_hit.iter().enumerate() { let w = if i == 0 { 3.0 } else if i >= 10 { 1.5 } else if i == 1 { 0.0 } else { 1.0 }; total += w; if *h < RAY_LEN as f32 { closed += w; dist += *h; dn += 1.0; } }
            let enclosed = ((closed / total - 0.35) / 0.55f32).clamp(0.0, 1.0);
            self.around = Surround { enclosed: (enclosed * 20.0).round() / 20.0, room_size: if dn > 0.0 { (dist / dn * 2.0).round() / 2.0 } else { 24.0 }, height: (((pl.pos.y - 100.0) / 70.0).clamp(0.0, 1.0) * 20.0).round() / 20.0, snow: if sky.weather == WeatherKind::Snow { 1.0 } else { 0.0 } };
            audio.surround(self.around);
            self.scan(reg, cells, head);
            if !self.emitters.is_empty() { self.occ_i = (self.occ_i + 1) % self.emitters.len(); let e = &mut self.emitters[self.occ_i]; e.occlusion += (Self::occlusion(reg, cells, head, e.at) - e.occlusion) * 0.5; }
            audio.emitters(&self.emitters);
        } else { audio.emitters(&[]); }

        // --- danger: wounds, and anything hunting the player
        let mut hunted = 0.0f32; let mut giant = false;
        for e in snap.ents.iter() {
            if e.kind != EntKind::Creature || e.anim == Anim::Dead { continue; }
            let d = (e.pos - pl.pos).length();
            if d < 24.0 && (e.anim == Anim::Attack || (e.look_at == EntityId::PLAYER && e.mood == Mood::Anger)) { hunted = hunted.max(1.0 - d / 30.0); if e.scale >= 2.5 { giant = true; } }
        }
        let wounded = if hud.hp_max > 0 { (1.0 - hud.hp as f32 / hud.hp_max as f32).clamp(0.0, 1.0) } else { 0.0 };
        let want = if playing && !pl.dead { (wounded * 0.5 + pl.hurt_flash.clamp(0.0, 1.0) * 0.3 + hunted * 0.75).min(1.0) } else { 0.0 };
        self.tension += (want - self.tension) * (dt / if want > self.tension { 0.4 } else { 4.0 }).min(1.0);
        if giant && playing { self.boss_t -= dt; if self.boss_t <= 0.0 { self.boss_t = 2.0; audio.music_cue(Cue::Boss, 9.0); } }

        // --- the scene
        let wet = matches!(sky.weather, WeatherKind::Rain | WeatherKind::Storm | WeatherKind::Snow);
        let night = if sky.time > 0.5 { ((sky.time - 0.5) * std::f32::consts::TAU).sin().clamp(0.0, 1.0) } else { 0.0 };
        let water_near = if pl.in_water { 0.6 } else { (sky.wetness * 0.15).min(0.15) };
        audio.scene(Scene { time: sky.time, rain: if wet { sky.weather_strength } else { 0.0 }, wind: (sky.wind[0] * sky.wind[0] + sky.wind[1] * sky.wind[1]).sqrt().min(1.0), water_near, cave: sky.in_cave, night,
            tension: self.tension, mood: f.mood, biome: f.biome, menu: f.menu, paused: f.paused, underwater: sky.underwater });
        if !playing { self.tick = snap.tick; self.last_pos = pl.pos; return; }
        let active_laws = hud.laws.len();
        audio.strangeness((active_laws as f32 / 30.0).min(1.0));
        audio.strain(hud.strain as f32 / 100.0);

        // --- big moments read from the HUD
        if self.tick != 0 {
            if active_laws > self.laws && self.t - self.last_law_sound > 2.0 { audio.play(None, sym!("law"), 1.0, 1.0); self.last_law_sound = self.t; }
            let gifts: u32 = hud.gifts.iter().map(|g| g.level as u32).sum();
            if gifts > self.gifts { audio.play(None, sym!("gift"), 1.0, 1.0); audio.music_cue(Cue::Wonder, 40.0); }
            if hud.wonder > self.wonder { audio.moment(Sting::Discovery); audio.music_cue(Cue::Wonder, 45.0); }
            self.gifts = gifts;
            // a night slept through arrives as one long jump of the clock
            if snap.tick > self.tick + 400 && !pl.dead { audio.play(None, sym!("wake"), 1.0, 1.0); }
        } else { self.gifts = hud.gifts.iter().map(|g| g.level as u32).sum(); }
        self.laws = active_laws; self.wonder = hud.wonder; self.tick = snap.tick;
        if hud.crate_open.is_some() != self.crate_open { self.crate_open = hud.crate_open.is_some(); if !self.crate_open { audio.play(None, sym!("crate_close"), 0.7, 1.0); } }
        if hud.selected != self.selected { self.selected = hud.selected; if hud.slots.get(hud.selected as usize).is_some_and(|s| !s.is_empty()) { audio.play(None, sym!("equip"), 0.45, 1.0); } }

        let Some(reg) = f.reg else { return };
        // an effect nobody gave a sound to still makes one
        let (t, sounded) = (self.t, self.sounded);
        for (at, fx, when) in self.fx.drain(..) {
            if sounded.iter().any(|(p, st)| (st - when).abs() < 0.25 && (*p - at).length_squared() < 4.0) || t - when > 0.5 { continue; }
            let (key, gain, pitch) = match fx.as_str() { "steam" | "fizzle" => (sym!("fizz"), 0.7, 1.0), "poison" => (sym!("fizz"), 0.6, 0.7), "spark" | "shock" => (sym!("spark"), 0.8, 1.0), "flame" => (sym!("ignite"), 0.7, 1.0), "heal" => (sym!("heal"), 0.8, 1.0),
                "frost" => (sym!("hit_ice"), 0.5, 1.2), "crumble" => (sym!("break_gravel"), 0.7, 1.0), "hearts" => (sym!("pop"), 0.6, 1.2), "splash" => (sym!("swim"), 0.6, 1.0), "leaves" | "petals" => (sym!("leaves"), 0.6, 1.0), "confetti" => (sym!("coin"), 0.7, 1.0), _ => continue };
            audio.set_occlusion(Self::occlusion(reg, cells, head, at)); audio.play(Some(at), key, gain, pitch);
        }
        audio.set_occlusion(0.0);
        self.player(audio, f, reg, cells, dt);
        self.others(audio, f, reg, cells, head, dt);

        // --- the far world: echoes underground, gusts on the heights, a tune in the village at dusk
        if sky.in_cave > 0.5 {
            self.echo_t -= dt;
            if self.echo_t <= 0.0 { self.echo_t = self.rng.frange(18.0, 45.0); let a = self.rng.frange(0.0, std::f32::consts::TAU); let at = head + Vec3::new(a.cos(), self.rng.frange(-0.3, 0.3), a.sin()) * self.rng.frange(30.0, 70.0);
                audio.set_occlusion(0.5); audio.play(Some(at), if self.rng.chance(0.15) { sym!("rockfall") } else { sym!("echo") }, 1.0, 1.0); audio.set_occlusion(0.0); }
        } else if self.around.enclosed < 0.3 {
            let wind = (sky.wind[0] * sky.wind[0] + sky.wind[1] * sky.wind[1]).sqrt();
            self.gust_t -= dt * (0.3 + wind + self.around.height);
            if self.gust_t <= 0.0 { self.gust_t = self.rng.frange(14.0, 30.0); let at = head + Vec3::new(-sky.wind[0], 0.2, -sky.wind[1]).normalize_or_zero() * 12.0; audio.play(Some(at), sym!("gust"), 0.5 + 0.5 * wind.min(1.0), 1.0); }
        }
    }

    fn player(&mut self, audio: &mut Audio, f: &FrameIn, reg: &Registry, cells: Cells, dt: f32) {
        let snap = f.snap; let pl = &snap.player; let hud = &snap.hud; let sky = &snap.sky;
        if pl.dead { self.last_pos = pl.pos; return; }
        let moved = Vec3::new(pl.pos.x - self.last_pos.x, 0.0, pl.pos.z - self.last_pos.z).length();
        // the first frame in a world and a teleport are not strides
        let moved = if self.last_pos == Vec3::ZERO || moved > 2.5 { 0.0 } else { moved };
        let speed = if dt > 0.0 { (moved / dt).min(12.0) } else { 0.0 };
        self.last_pos = pl.pos;
        let under = cells(BlockPos::from_vec(pl.pos - Vec3::Y * 0.2)).filter(|c| !c.is_air()).or_else(|| cells(BlockPos::from_vec(pl.pos - Vec3::Y * 1.2)));
        let mat = if pl.in_water { 6 } else { under.map(|c| self.material(reg, c)).unwrap_or(2) };
        let armoured = hud.slots.get(ARMOR_AT..).is_some_and(|a| a.iter().any(|s| !s.is_empty()));

        // footsteps: cadence follows pace, left and right differ a little, armour rustles on every other step
        if pl.on_ground && !pl.flying && speed > 0.6 {
            self.foot_t -= dt;
            if self.foot_t <= 0.0 {
                self.foot_t = (0.56 - 0.045 * speed).clamp(0.27, 0.5);
                self.left_foot = !self.left_foot;
                let gain = (0.35 + 0.07 * speed).min(0.9);
                audio.play(Some(pl.pos), self.step_keys[0][mat], gain, if self.left_foot { 0.97 } else { 1.04 });
                self.counts.steps += 1;
                if armoured && self.left_foot { audio.play(Some(pl.pos), sym!("armor"), 0.5, 1.0); }
            }
        } else if pl.in_water && !pl.on_ground && speed > 0.5 {
            self.foot_t -= dt;
            if self.foot_t <= 0.0 { self.foot_t = 0.85; audio.play(Some(pl.pos), sym!("swim"), 0.6, 1.0); }
        } else { self.foot_t = self.foot_t.min(0.12); }
        // brushing through plants
        self.leaves_t -= dt;
        if speed > 1.0 && self.leaves_t <= 0.0 && let Some(c) = cells(BlockPos::from_vec(pl.pos + Vec3::Y * 0.5)) && !c.is_air() {
            let d = reg.block(c.block());
            if d.tags.iter().any(|t| matches!(t.as_str(), "plant" | "leaf" | "crop" | "flower")) { self.leaves_t = 0.45; audio.play(Some(pl.pos + Vec3::Y * 0.5), sym!("leaves"), 0.5, 1.0); }
        }
        // landing: louder the further the fall, on the surface that was hit
        if !pl.on_ground && !pl.in_water { self.air_top = if self.was_ground { pl.pos.y } else { self.air_top.max(pl.pos.y) }; }
        if pl.on_ground && !self.was_ground && !pl.flying {
            let fall = self.air_top - pl.pos.y;
            if fall > 0.5 { audio.play(Some(pl.pos), self.step_keys[1][mat], (0.35 + 0.14 * fall).min(1.4), (1.05 - 0.02 * fall).max(0.8)); self.counts.landings += 1; }
        }
        self.was_ground = pl.on_ground;
        // water: going in, going under, coming up short of breath
        if pl.in_water && !self.was_in_water && !sky.underwater { audio.play(Some(pl.pos), sym!("splash"), 0.5, 1.0); }
        if sky.underwater != self.was_under { audio.play(None, if sky.underwater { sym!("dive") } else { sym!("surface") }, 0.9, 1.0); if !sky.underwater && self.low_breath { audio.play(None, sym!("gasp"), 1.0, 1.0); } }
        self.low_breath = hud.breath.is_some_and(|b| b < 30);
        self.was_in_water = pl.in_water; self.was_under = sky.underwater;
        // breath after a long run, heartbeat when badly hurt
        if speed > 5.0 && pl.on_ground { self.sprint_t = (self.sprint_t + dt).min(12.0); } else { self.sprint_t = (self.sprint_t - dt * 1.5).max(0.0); }
        if self.sprint_t > 4.0 && !sky.underwater { self.breath_t -= dt; if self.breath_t <= 0.0 { self.breath_t = 1.0; audio.play(None, sym!("breath"), ((self.sprint_t - 4.0) / 4.0).min(1.0), 1.0); } }
        let low = if hud.hp_max > 0 { hud.hp as f32 / hud.hp_max as f32 } else { 1.0 };
        if low < 0.3 && hud.hp > 0 { self.heart_t -= dt; if self.heart_t <= 0.0 { self.heart_t = 0.62 + 1.2 * low; audio.play(None, sym!("heartbeat"), 0.5 + 1.2 * (0.3 - low), 1.0); } }
        if hud.hp < self.hp && hud.hp > 0 && armoured { audio.play(None, sym!("chain"), 0.5, 1.0); }
        self.hp = hud.hp;
        // the swing of whatever is in hand
        if pl.swing != self.swing {
            self.swing = pl.swing;
            let heavy = hud.slots.get(hud.selected as usize).and_then(|s| reg.item(s.thing.key)).is_some_and(|i| i.props.get(Prop::Mass) >= 60 || i.key.as_str().contains("maul"));
            if pl.swing != 0 { audio.play(None, if heavy { sym!("swing_heavy") } else { sym!("swing") }, 0.6, 1.0); }
        }
    }

    fn others(&mut self, audio: &mut Audio, f: &FrameIn, reg: &Registry, cells: Cells, head: Vec3, dt: f32) {
        let snap = f.snap; let sky = &snap.sky;
        let dusk = (0.4..0.56).contains(&sky.time);
        self.song_t -= dt;
        let frame = self.frame;
        for e in snap.ents.iter() {
            let d = (e.pos - head).length();
            match e.kind {
                EntKind::Projectile | EntKind::Orb => {
                    if d > 60.0 { continue; }
                    match self.flying.iter_mut().find(|x| x.id == e.id) {
                        Some(x) => { x.seen = frame; x.pos = e.pos; }
                        None => if self.flying.len() < self.flying.capacity() {
                            self.flying.push(Flying { id: e.id, seen: frame, pos: e.pos });
                            if e.kind == EntKind::Orb && !self.spell_events && let Some((verb, form, subject, power)) = self.last_spell { audio.spell(Some(e.pos), verb, form, subject, Stage::Travel, power); }
                            else if e.kind == EntKind::Projectile { audio.play(Some(e.pos), sym!("throw"), 0.5, 1.0); }
                        }
                    }
                }
                EntKind::Creature | EntKind::Villager if d < 44.0 => {
                    let i = match self.heard.iter().position(|h| h.id == e.id) {
                        Some(i) => i,
                        None => { if self.heard.len() >= self.heard.capacity() { continue; } self.heard.push(Heard { id: e.id, seen: frame, next_idle: self.t + self.rng.frange(1.0, 14.0), last_call: -10.0, anim: e.anim, hurt: e.hurt, pos: e.pos, work_next: self.t + self.rng.frange(1.0, 6.0), voice: Sym::NONE }); self.heard.len() - 1 }
                    };
                    let mut h = self.heard[i]; h.seen = frame; h.pos = e.pos;
                    if e.kind == EntKind::Villager {
                        // village life: tools at work, laughter among friends, someone humming the valley tune at dusk
                        if e.anim == Anim::Work && self.t >= h.work_next && d < 34.0 {
                            h.work_next = self.t + self.rng.frange(3.0, 8.0);
                            let key = [sym!("hammer"), sym!("saw"), sym!("sweep"), sym!("anvil"), sym!("oven"), sym!("hammer")][e.id.0 as usize % 6];
                            audio.set_occlusion(Self::occlusion(reg, cells, head, e.pos + Vec3::Y)); audio.play(Some(e.pos + Vec3::Y), key, 0.8, 1.0);
                        } else if e.mood == Mood::Joy && e.mood_strength > 60 && e.anim == Anim::Talk && self.t >= h.next_idle && d < 26.0 {
                            h.next_idle = self.t + self.rng.frange(9.0, 25.0);
                            audio.set_occlusion(Self::occlusion(reg, cells, head, e.pos + Vec3::Y)); audio.play(Some(e.pos + Vec3::Y * 1.5), sym!("laughter"), 0.8, 0.85 + (e.id.0 % 5) as f32 * 0.08);
                        } else if dusk && self.song_t <= 0.0 && matches!(e.anim, Anim::Sit | Anim::Idle | Anim::Work) && d < 30.0 {
                            self.song_t = self.rng.frange(35.0, 80.0);
                            audio.set_occlusion(Self::occlusion(reg, cells, head, e.pos + Vec3::Y)); audio.play(Some(e.pos + Vec3::Y * 1.5), sym!("song"), 0.8, 0.9 + (e.id.0 % 4) as f32 * 0.1);
                        } else if e.anim == Anim::Worship && self.t >= h.next_idle && d < 30.0 {
                            h.next_idle = self.t + self.rng.frange(5.0, 9.0);
                            audio.play(Some(e.pos + Vec3::Y * 1.5), sym!("song"), 0.5, 0.75);
                        }
                    } else if let Some(sp) = reg.species.get(e.def as usize) {
                        let size = (e.scale * sp.body.girth_pct as f32 / 100.0).clamp(0.2, 8.0) * match sp.body.plan { BodyPlan::Giant => 1.6, _ => 1.0 };
                        let young = e.scale < 0.62;
                        let mouth = e.pos + Vec3::Y * (0.5 * e.scale);
                        let call = if e.anim == Anim::Dead && h.anim != Anim::Dead { Some((Call::Death, 1.0)) }
                            else if e.hurt < h.hurt && e.hurt < 4 { Some((Call::Hurt, 1.0)) }
                            else if e.anim == Anim::Attack && h.anim != Anim::Attack { Some((Call::Attack, 1.0)) }
                            else if self.t >= h.next_idle && e.anim != Anim::Dead {
                                // how often a creature speaks: herds chatter, hunters keep quiet, sleepers only breathe
                                let social = sp.props.get(Prop::Social) as f32 / 100.0; let loud = sp.props.get(Prop::Loud) as f32 / 100.0;
                                h.next_idle = self.t + self.rng.frange(7.0, 22.0) * (1.4 - 0.6 * social - 0.4 * loud) * if e.anim == Anim::Sleep { 0.5 } else { 1.0 };
                                if e.anim == Anim::Sleep { Some((Call::Sleep, 0.8)) } else if e.mood == Mood::Fear || (e.mood == Mood::Anger && e.mood_strength > 40) { Some((Call::Alert, 0.9)) } else if young { Some((Call::Young, 0.7)) } else { Some((Call::Idle, 0.7)) }
                            } else { None };
                        if let Some((call, gain)) = call && self.t - h.last_call > 0.35 {
                            h.last_call = self.t;
                            audio.set_occlusion(Self::occlusion(reg, cells, head, mouth));
                            audio.creature_voice(Some(mouth), sp.body.plan, size, sp.voice, call, gain);
                            self.counts.creature_calls += 1;
                        }
                        if e.anim == Anim::Fly && sp.body.wings && self.t >= h.work_next && d < 24.0 { h.work_next = self.t + self.rng.frange(1.4, 3.5); audio.play(Some(e.pos), sym!("flap"), 0.5, (1.3 / size.max(0.3)).clamp(0.6, 1.8)); }
                    }
                    h.anim = e.anim; h.hurt = e.hurt;
                    self.heard[i] = h;
                }
                _ => {}
            }
        }
        audio.set_occlusion(0.0);
        // spells land where their light went out
        let last_spell = if self.spell_events { None } else { self.last_spell };
        self.flying.retain(|x| { if x.seen == frame { return true; } if let Some((verb, form, subject, power)) = last_spell { audio.spell(Some(x.pos), verb, form, subject, Stage::Impact, power); } false });
        if frame.is_multiple_of(64) { self.heard.retain(|h| frame.wrapping_sub(h.seen) < 240); }
    }

    // ---------- events ----------
    /// Every `RenderEvent` goes through here; sounds are re-voiced for where and what they are.
    pub fn event(&mut self, audio: &mut Audio, e: &RenderEvent, snap: &Snapshot, reg: Option<&Registry>, cells: Cells) {
        let pl = &snap.player; let hud = &snap.hud;
        let head = Vec3::new(pl.pos.x, pl.pos.y + pl.eye.max(0.5), pl.pos.z);
        match e {
            RenderEvent::Sound { at, sound, gain, pitch } => {
                self.sounded[self.sounded_i] = (*at, self.t); self.sounded_i = (self.sounded_i + 1) % self.sounded.len();
                let Some(reg) = reg else { audio.play(Some(*at), *sound, *gain, *pitch); return };
                let key = sound.as_str();
                let near_player = (*at - pl.pos).length() < 1.6 || (*at - head).length() < 1.0;
                let block = cells(BlockPos::from_vec(*at)).filter(|c| !c.is_air()).map(|c| reg.block(c.block()));
                // the player's own steps and landings are voiced per frame from the real surface and pace
                if near_player && key.starts_with("step_") && *pitch > 0.6 { return; }
                let mut out = *sound; let (mut g, mut p) = (*gain, *pitch);
                let mut own = near_player;
                match key {
                    // a giant's footfall arrives as a low stone step
                    _ if key.starts_with("step_") && *pitch < 0.6 => { out = sym!("stomp"); p = 1.0; own = false; }
                    "click" => out = sym!("machine_click"),
                    "thunk" if block.is_some_and(|b| b.tags.iter().any(|t| t.as_str() == "machine")) => out = sym!("machine_thunk"),
                    "hum" if block.is_some_and(|b| b.tags.iter().any(|t| t.as_str() == "machine")) => out = sym!("machine_hum"),
                    "open" | "close" => { let open = key == "open"; out = match block.map(|b| b.role) { Some(BlockRole::Crate | BlockRole::Cairn) => if open { sym!("crate_open") } else { sym!("crate_close") }, _ => if open { sym!("door_open") } else { sym!("door_close") } }; if hud.crate_open.is_some() { self.crate_open = true; } }
                    "craft" => { let st = hud.crafting.and_then(|(r, _)| reg.recipe(r)).map(|r| r.station).or_else(|| hud.stations.last().copied()).unwrap_or(StationKind::Hand);
                        out = [sym!("craft_hand"), sym!("craft_bench"), sym!("craft_hearth"), sym!("craft_kiln"), sym!("craft_forge"), sym!("craft_loom"), sym!("craft_resonator")][st as usize % 7]; }
                    "eat" if near_player => { if let Some(i) = hud.slots.get(hud.selected as usize).and_then(|s| reg.item(s.thing.key)) { let k = i.key.as_str(); let has = |t: &str| i.tags.iter().any(|x| x.as_str() == t);
                        out = if has("meat") || k.contains("fish") { sym!("eat_meat") } else if k.contains("bucket") || k.contains("stew") || k.contains("milk") || k.contains("brew") { sym!("drink") } else if k.contains("berry") || k.contains("honey") || k.contains("gourd") { sym!("eat_soft") } else { sym!("eat_crunch") }; } }
                    "cast" | "miscast" if self.spell_events => { if key == "cast" { return; } }
                    "cast" | "miscast" => {
                        if let Some(s) = hud.spells.get(hud.spell as usize).filter(|_| near_player) {
                            let power = s.power as f32 / 100.0;
                            self.last_spell = Some((s.verb, s.form, s.subject, power));
                            self.counts.spells += 1;
                            if key == "cast" { audio.spell(Some(*at), s.verb, s.form, s.subject, Stage::Cast, power); if matches!(s.form, SpellForm::Touch | SpellForm::Self_ | SpellForm::Aura | SpellForm::Burst | SpellForm::Wall | SpellForm::Kind) { audio.spell(Some(*at), s.verb, s.form, s.subject, Stage::Impact, power); } return; }
                        }
                    }
                    "law" => self.last_law_sound = self.t,
                    "hit" if !near_player => { if let Some(c) = cells(BlockPos::from_vec(*at)).filter(|c| !c.is_air()) && Self::solid(reg, c) >= 1.0 { out = self.step_keys[3][self.material(reg, c)]; } }
                    _ => {}
                }
                // a species' voice key played at a creature is that creature speaking: give it its own body and size
                if !own && ws_audio::family(key) == "creature" && let Some(en) = snap.ents.iter().find(|x| x.kind == EntKind::Creature && (x.pos - *at).length_squared() < 4.0) && let Some(sp) = reg.species.get(en.def as usize) {
                    if let Some(h) = self.heard.iter_mut().find(|h| h.id == en.id) { if self.t - h.last_call < 0.35 { return; } h.last_call = self.t; h.anim = en.anim; }
                    let size = (en.scale * sp.body.girth_pct as f32 / 100.0).clamp(0.2, 8.0) * if sp.body.plan == BodyPlan::Giant { 1.6 } else { 1.0 };
                    audio.set_occlusion(Self::occlusion(reg, cells, head, *at));
                    audio.creature_voice(Some(*at), sp.body.plan, size, sp.voice, if en.anim == Anim::Attack || en.mood == Mood::Anger { Call::Attack } else { Call::Alert }, g);
                    audio.set_occlusion(0.0);
                    return;
                }
                if out != *sound { self.counts.revoiced += 1; }
                if own { g *= 0.9; audio.set_occlusion(0.0); audio.play(Some(*at), out, g, p); }
                else { audio.set_occlusion(Self::occlusion(reg, cells, head, *at)); audio.play(Some(*at), out, g, p); audio.set_occlusion(0.0); }
            }
            RenderEvent::Fx { at, fx, .. } => if self.fx.len() < self.fx.capacity() { self.fx.push((*at, *fx, self.t)); },
            RenderEvent::Bubble { who, text, mood } => {
                // speech scraps get a voice of their own, the same for one villager for the whole game
                if let Some(en) = snap.ents.iter().find(|x| x.id == *who) {
                    let voice = match self.heard.iter_mut().find(|h| h.id == *who) { Some(h) => { if h.voice.is_none() { h.voice = Sym::new(&format!("villager_{}", who.0)); } h.voice } None => sym!("voice_mid") };
                    if let Some(reg) = reg { audio.set_occlusion(Self::occlusion(reg, cells, head, en.pos + Vec3::Y * 1.5)); }
                    audio.say(Some(en.pos + Vec3::Y * 1.5), voice, text, *mood);
                    self.counts.speech += 1;
                    audio.set_occlusion(0.0);
                }
            }
            RenderEvent::Spell { spell, form, verb, from, to, stage, power, .. } => {
                // charge and release at the caster, the flight between, the landing where it ends
                self.spell_events = true; self.counts.spells += 1;
                let subject = reg.and_then(|r| r.spell(*spell)).and_then(|d| d.subject);
                let pw = *power as f32 / 100.0;
                let (at, st) = match stage { ws_types::SpellStage::Charge => (*from, None), ws_types::SpellStage::Release => (*from, Some(Stage::Cast)), ws_types::SpellStage::Travel => (from.lerp(*to, 0.3), Some(Stage::Travel)), ws_types::SpellStage::Impact => (*to, Some(Stage::Impact)), ws_types::SpellStage::Fizzle => (*to, None) };
                if let Some(reg) = reg { audio.set_occlusion(Self::occlusion(reg, cells, head, at)); }
                match (st, stage) { (Some(st), _) => audio.spell(Some(at), *verb, *form, subject, st, pw), (None, ws_types::SpellStage::Charge) => audio.play(Some(at), sym!("forming_start"), 0.35, 1.6), _ => audio.play(Some(at), sym!("miscast"), 0.8, 1.0) }
                audio.set_occlusion(0.0);
            }
            RenderEvent::Impact { at, power, kill, by, .. } => {
                // weight of the blow: light hits are quick and high, heavy ones low and long, with the ground joining in
                let pw = (*power as f32 / 100.0).clamp(0.0, 1.0);
                if let Some(reg) = reg { audio.set_occlusion(if *by == EntityId::PLAYER { 0.0 } else { Self::occlusion(reg, cells, head, *at) }); }
                audio.play(Some(*at), sym!("hit"), 0.5 + 0.7 * pw, 1.25 - 0.5 * pw);
                if pw >= 0.7 || *kill { audio.play(Some(*at), sym!("land_soil"), 0.5 + 0.6 * pw, 0.85); }
                audio.set_occlusion(0.0);
            }
            RenderEvent::Slash { by, weapon, step, .. } => {
                let k = weapon.as_str(); let heavy = k.contains("maul") || k.contains("axe") || k.contains("hammer");
                let at = if *by == EntityId::PLAYER { None } else { snap.ents.iter().find(|x| x.id == *by).map(|x| x.pos + Vec3::Y) };
                if at.is_some() || *by == EntityId::PLAYER { self.swing = pl.swing; audio.play(at, if heavy { sym!("swing_heavy") } else { sym!("swing") }, 0.6, 1.0 + 0.07 * (*step).min(4) as f32); }
            }
            RenderEvent::Telegraph { by, at, .. } => {
                // a body tell is heard as well as seen: the warning call, and the air drawing in where it will land
                if let (Some(reg), Some(en)) = (reg, snap.ents.iter().find(|x| x.id == *by)) && let Some(sp) = reg.species.get(en.def as usize) && en.kind == EntKind::Creature {
                    let size = (en.scale * sp.body.girth_pct as f32 / 100.0).clamp(0.2, 8.0) * if sp.body.plan == BodyPlan::Giant { 1.6 } else { 1.0 };
                    audio.creature_voice(Some(en.pos + Vec3::Y * 0.5 * en.scale), sp.body.plan, size, sp.voice, Call::Alert, 1.0); self.counts.creature_calls += 1;
                    if let Some(h) = self.heard.iter_mut().find(|h| h.id == *by) { h.last_call = self.t; }
                }
                audio.play(Some(*at), sym!("gust"), 0.5, 1.5);
            }
            RenderEvent::Title { style, .. } => {
                let k = style.as_str(); let over = k.contains("felled") || k.contains("spared") || k.contains("friend");
                if k.contains("boss") || k.contains("nemesis") {
                    // how it ends decides the piece: a sad one grieves, a strange one wonders, a finished one lets go
                    let cue = if k.contains("grief") { Cue::Grief } else if k.contains("wonder") || over { Cue::Wonder } else { Cue::Boss };
                    if over { audio.moment(Sting::Discovery); } else { audio.play(None, sym!("omen"), 1.0, 0.8); }
                    audio.music_cue(cue, if over { 25.0 } else { 45.0 });
                } else if !matches!(k, "law" | "phase" | "finish" | "line") { audio.play(None, sym!("book_open"), 0.8, 1.0); audio.moment(Sting::Discovery); }
            }
            RenderEvent::Topple { at, height, .. } => {
                // the creak, then the crash and the leaves, bigger for a taller tree
                let big = (*height as f32 / 12.0).clamp(0.4, 1.5);
                if let Some(reg) = reg { audio.set_occlusion(Self::occlusion(reg, cells, head, *at)); }
                audio.play(Some(*at), sym!("door_open"), 0.9, 0.55); audio.play(Some(*at), sym!("break_wood"), 0.8 + 0.4 * big, 0.75); audio.play(Some(*at), sym!("leaves"), 1.0, 0.8); audio.play(Some(*at), sym!("land_soil"), 0.7 * big, 0.8);
                audio.set_occlusion(0.0);
            }
            RenderEvent::Forming { at, .. } => { if let Some(reg) = reg { audio.set_occlusion(Self::occlusion(reg, cells, head, *at)); } audio.play(Some(*at), sym!("omen"), 0.4, 1.3); audio.set_occlusion(0.0); }
            RenderEvent::Ripple { at, .. } => audio.play(Some(*at), sym!("ripple"), 1.0, 1.0),
            RenderEvent::Shake { at, power } if *power > 0.35 && (*at - pl.pos).length() > 3.0 => audio.play(Some(*at), sym!("rockfall"), (*power).min(1.0), 1.0),
            RenderEvent::Toast { .. } => audio.play(None, sym!("paper"), 0.8, 1.0),
            RenderEvent::Died => { audio.play(None, sym!("death"), 1.0, 0.8); audio.moment(Sting::Death); audio.music_cue(Cue::Grief, 40.0); }
            RenderEvent::Saved => audio.play(None, sym!("quill"), 0.6, 1.0),
            _ => {}
        }
    }

    /// Interface sounds. The book UI asks for paper, quill, wax and wood by name; older screens still say click, open, close.
    pub fn ui(&mut self, audio: &mut Audio, key: Sym) { audio.play(None, key, 1.0, 1.0); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    fn reg() -> &'static Registry { &ws_content::content().registry }
    fn muted() -> Audio { Audio::start(&AppSettings { vol_master: 0, ..Default::default() }) }
    fn id(k: &str) -> Cell { let b = reg().block_id(Sym::new(k)); assert!(!b.is_air(), "{k} missing"); Cell::new(b) }
    fn snap_at(pos: Vec3, on_ground: bool) -> Snapshot { let mut s = Snapshot { publish_ns: 1, tick: 1, ..Default::default() }; s.player.pos = pos; s.player.eye = 1.6; s.player.on_ground = on_ground; s.hud = Arc::new(HudView { hp: 20, hp_max: 20, ..Default::default() }); s }

    #[test] fn every_steady_block_is_classified() {
        let mut s = Soundscape::new(); s.build_lut(reg());
        let kind = |k: &str| s.lut[reg().block_id(Sym::new(k)).0 as usize];
        assert_eq!(kind("water"), 100); assert_eq!(kind("emberflow"), EmitterKind::Lava as u8 + 1);
        assert_eq!(kind("forge"), EmitterKind::Forge as u8 + 1); assert_eq!(kind("hearth"), EmitterKind::Fire as u8 + 1); assert_eq!(kind("kiln"), EmitterKind::Fire as u8 + 1);
        assert_eq!(kind("hive"), EmitterKind::Hive as u8 + 1); assert_eq!(kind("stone"), 0); assert_eq!(kind("meadow_turf"), 0);
        let (mut machines, mut running, mut voiced) = (0, 0, 0);
        for (i, d) in reg().blocks.iter().enumerate() {
            if !d.tags.iter().any(|t| t.as_str() == "machine") { continue; }
            machines += 1;
            let k = d.key.as_str();
            if ["_turning", "_spinning", "_running", "_live", "_blowing", "_lit"].iter().any(|x| k.ends_with(x)) { running += 1; assert_ne!(s.lut[i], 0, "{k} runs silently"); }
            if s.lut[i] != 0 { voiced += 1; }
        }
        assert!(machines >= 40 && running >= 6 && voiced >= running, "{machines} machines, {running} running, {voiced} with a steady sound");
    }
    #[test] fn every_block_has_a_surface() {
        let s = Soundscape::new(); let mut by = [0usize; 16];
        for (i, d) in reg().blocks.iter().enumerate() { if d.key.is_none() { continue; } let m = s.material(reg(), Cell::new(BlockId(i as u16))); by[m] += 1; if let Some((_, suffix)) = d.sound.as_str().split_once('_') && let Some(want) = MATS.iter().position(|x| *x == suffix) { assert_eq!(m, want, "{}", d.key); } }
        assert!(by.iter().filter(|n| **n > 0).count() >= 9, "surfaces in use: {by:?}");
    }
    #[test] fn a_walk_a_fall_a_room_and_a_stream() {
        let (turf, stone, water) = (id("meadow_turf"), id("stone"), id("water"));
        // a meadow at y 100 with a stone hut around x 20..26 and a weir at x -6
        let world = move |p: BlockPos| -> Option<Cell> {
            let hut = (19..=27).contains(&p.x) && (-4..=4).contains(&p.z) && (101..=105).contains(&p.y) && (p.x == 19 || p.x == 27 || p.z == -4 || p.z == 4 || p.y == 105);
            Some(if p.y < 100 { turf } else if hut { stone } else if p.y == 100 && p.x == -6 && (-2..=2).contains(&p.z) { water } else { Cell::AIR })
        };
        let mut audio = muted(); let mut s = Soundscape::new();
        let run = |s: &mut Soundscape, audio: &mut Audio, from: Vec3, to: Vec3, secs: f32, ground: bool| { let n = (secs * 60.0) as usize; for i in 0..n { let pos = from.lerp(to, i as f32 / n as f32); let snap = snap_at(pos, ground);
            s.frame(audio, &FrameIn { snap: &snap, reg: Some(reg()), cam_pos: pos + Vec3::Y * 1.6, cam_forward: Vec3::NEG_Z, dt: 1.0 / 60.0, menu: false, paused: false, mood: 100.0, biome: Sym::new("home_valley") }, &world); } };
        run(&mut s, &mut audio, Vec3::new(0.0, 100.0, 0.5), Vec3::new(0.0, 100.0, 0.5), 1.0, true);
        assert_eq!(s.counts.steps, 0, "standing still is silent");
        assert!(s.surroundings().1 >= 1, "the weir six blocks off should be heard");
        run(&mut s, &mut audio, Vec3::new(0.0, 100.0, 0.5), Vec3::new(8.6, 100.0, 0.5), 2.0, true);
        assert!((4..=8).contains(&s.counts.steps), "{} steps in two seconds at walking pace", s.counts.steps);
        let (around, _) = s.surroundings();
        assert!(around.enclosed < 0.2, "open meadow: {around:?}");
        run(&mut s, &mut audio, Vec3::new(8.6, 104.0, 0.5), Vec3::new(8.6, 100.2, 0.5), 0.5, false);
        run(&mut s, &mut audio, Vec3::new(8.6, 100.0, 0.5), Vec3::new(8.6, 100.0, 0.5), 0.1, true);
        assert_eq!(s.counts.landings, 1);
        run(&mut s, &mut audio, Vec3::new(23.0, 100.0, 0.5), Vec3::new(23.0, 100.0, 0.5), 1.0, true);
        let (around, sources) = s.surroundings();
        assert!(around.enclosed > 0.8 && around.room_size < 8.0, "inside the hut: {around:?}"); assert_eq!(sources, 0, "the weir is out of earshot");
    }
    #[test] fn events_are_revoiced_for_what_and_where_they_are() {
        let turf = id("meadow_turf");
        let world = move |p: BlockPos| -> Option<Cell> { Some(if p.y < 100 { turf } else { Cell::AIR }) };
        let mut audio = muted(); let mut s = Soundscape::new();
        let mut snap = snap_at(Vec3::new(0.0, 100.0, 0.0), true);
        let wolf = reg().species.iter().position(|x| x.key.as_str() == "wolf").unwrap();
        snap.ents.push(EntView { id: EntityId(9), def: wolf as u16, kind: EntKind::Creature, pos: Vec3::new(6.0, 100.0, 0.0), scale: 1.0, anim: Anim::Attack, hurt: 255, ..Default::default() });
        snap.ents.push(EntView { id: EntityId(12), kind: EntKind::Villager, pos: Vec3::new(-3.0, 100.0, 2.0), scale: 1.0, hurt: 255, ..Default::default() });
        let f = FrameIn { snap: &snap, reg: Some(reg()), cam_pos: Vec3::new(0.0, 101.6, 0.0), cam_forward: Vec3::NEG_Z, dt: 1.0 / 60.0, menu: false, paused: false, mood: 100.0, biome: Sym::NONE };
        s.frame(&mut audio, &f, &world);
        // the sim's own footstep for the player is dropped (the soundscape walks for it); a machine's click far off is a machine
        s.event(&mut audio, &RenderEvent::Sound { at: Vec3::new(0.0, 100.0, 0.0), sound: Sym::new("step_grass"), gain: 0.35, pitch: 1.0 }, &snap, Some(reg()), &world);
        s.event(&mut audio, &RenderEvent::Sound { at: Vec3::new(9.0, 100.0, 3.0), sound: Sym::new("click"), gain: 0.8, pitch: 1.0 }, &snap, Some(reg()), &world);
        assert_eq!(s.counts.revoiced, 1);
        // a wolf's growl at the wolf becomes that wolf's own voice; a speech scrap is spoken
        let before = s.counts.creature_calls;
        s.event(&mut audio, &RenderEvent::Sound { at: Vec3::new(6.0, 100.0, 0.0), sound: Sym::new("growl"), gain: 0.8, pitch: 1.0 }, &snap, Some(reg()), &world);
        s.event(&mut audio, &RenderEvent::Bubble { who: EntityId(12), text: "Mind the wolf!".into(), mood: Mood::Fear }, &snap, Some(reg()), &world);
        assert_eq!(s.counts.speech, 1);
        for _ in 0..2400 { s.frame(&mut audio, &f, &world); }
        assert!(s.counts.creature_calls > before, "a creature nearby should be heard within forty seconds");
        s.event(&mut audio, &RenderEvent::Died, &snap, Some(reg()), &world);
        s.reset(); assert_eq!(s.counts, Counts::default());
    }
}
