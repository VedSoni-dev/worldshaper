//! All sound is synthesised in code. The callback never locks or allocates.
//!
//! `Audio` lives on the main thread and only pushes small commands into a wait-free ring; the engine that
//! mixes voices, ambience and music runs in the device callback. `Offline` drives the same engine without a
//! device, for tests and for looking at what it produces. How it works and how to tune it: docs/build/audio.md.
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::time::Instant;
use ws_types::*;

mod ambience; mod biome; mod device; mod dsp; mod emit; mod engine; mod extra; mod music; mod patch; mod ring; mod sounds;

pub use emit::EmitterKind;
pub use extra::{Elem, Stage as SpellStage};
pub use music::{Cue, PIECES as MUSIC_PIECES, PieceId, Sting};
pub use sounds::{Call, KEYS as SOUND_KEYS};
use engine::{Cmd, Engine, SceneCmd};

/// What the world is like around the listener. Send it every frame or whenever it changes; the engine smooths it.
#[derive(Clone, Copy, Debug, Default)] pub struct Scene { pub time: f32, pub rain: f32, pub wind: f32, pub water_near: f32, pub cave: f32, pub night: f32, /** 0 calm .. 1 danger */ pub tension: f32, /** 100 = normal */ pub mood: f32, pub biome: Sym, pub menu: bool, pub paused: bool, pub underwater: bool }

/// The listener's immediate surroundings, measured by the game from the blocks around the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surround { /** 0 open sky .. 1 walled in on all sides */ pub enclosed: f32, /** typical distance to the walls in metres */ pub room_size: f32, /** 0 valley floor .. 1 high ridge: more wind */ pub height: f32, /** 0..1: the rain is snow */ pub snow: f32 }
impl Default for Surround { fn default() -> Self { Surround { enclosed: 0.0, room_size: 8.0, height: 0.0, snow: 0.0 } } }

/// A steady source in the world. `id` must stay the same from frame to frame for the same source.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Emitter { pub id: u32, pub kind: EmitterKind, pub at: glam::Vec3, pub gain: f32, /** 0 open .. 1 behind walls */ pub occlusion: f32 }

/// A sound the player should be able to read. `dir` is radians from straight ahead, positive to the right; None = everywhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caption { pub text: &'static str, pub sound: Sym, pub dir: Option<f32>, pub dist: f32 }

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats { pub voices: u32, /** Voices allowed right now; drops below 16 while the callback is over its CPU budget. */ pub voice_cap: u32, /** Share of one core used by the callback, 0..1 (wall time inside the callback / time it renders). */ pub cpu: f32, pub peak: f32, pub sample_rate: u32, /** Frames per callback. */ pub buffer: u32, pub device: bool, /** Over budget even with the fewest voices: music reverb, half the steady sources and the outdoor echo are off for now. */ pub lite: bool }

/// Which family a key belongs to, for audits: "impact", "creature", "voice", "interface", "spell", "machine", "world", or "fallback" when the key is unknown.
pub fn family(key: &str) -> &'static str {
    use sounds::Snd::*;
    match sounds::parse(key) {
        Blip => "fallback", Impact(..) | Land | Stomp | Rockfall => "impact",
        Cry(..) | Growl | Squeak | Howl | Bird | Chirp | Hum | Buzz | Flap | Bleat | Cluck | Moo | Hiss | Roar | Purr | Croak | Caw | Hoot => "creature",
        Voice(_) | Laughter | Song | Whisper | Hurt | Death | Breath | Gasp => "voice",
        Toast | Page | Click | Hover | Deny | Open | Close | Levelup | Quill | Seal | SignCreak | Paper | BookOpen | BookClose | Heartbeat => "interface",
        Spell(..) | Cast | Miscast | Fizz | Shiver | Ripple | Omen | FormingStart | FormingEnd | Law | Gift | Heal => "spell",
        MachineClick | MachineThunk | Lever | Gear | Piston | Spring | Spark | MachineHum | Bell | Hammer | Anvil | Saw | Sweep | Oven | Station(_) | Craft => "machine",
        _ => "world",
    }
}

fn clean(x: f32, lo: f32, hi: f32) -> f32 { if x.is_finite() { x.clamp(lo, hi) } else { lo } }
fn vec_ok(v: glam::Vec3) -> Option<[f32; 3]> { v.is_finite().then_some([v.x, v.y, v.z]) }

/// Main-thread half shared by the live and the offline path: picks variations, resolves keys, builds commands.
struct Front {
    rng: dsp::Xs, cache: HashMap<Sym, sounds::Snd>, last_var: HashMap<sounds::Snd, u8>, last_at: HashMap<sounds::Snd, f64>, voices: HashMap<Sym, (f32, f32)>,
    scene: Scene, around: Surround, biome: Sym, prof: biome::BiomeProfile, strange: f32, strain: f32, lpos: [f32; 3], lfwd: [f32; 2], water_at: Option<[f32; 3]>,
    occ: f32, now: f64, sting: Option<Sting>, emit_ids: [u32; emit::EMITTERS],
    captions_on: bool, caps: Vec<Caption>, recent: Vec<(&'static str, f64)>,
}
impl Front {
    fn new(seed: u32) -> Front {
        Front { rng: dsp::Xs::new(seed), cache: HashMap::new(), last_var: HashMap::new(), last_at: HashMap::new(), voices: HashMap::new(), scene: Scene::default(), around: Surround::default(), biome: Sym::NONE, prof: biome::BiomeProfile::default(), strange: 0.0, strain: 0.0,
            lpos: [0.0; 3], lfwd: [0.0, -1.0], water_at: None, occ: 0.0, now: 0.0, sting: None, emit_ids: [0; emit::EMITTERS], captions_on: false, caps: Vec::new(), recent: Vec::new() }
    }
    fn snd(&mut self, key: Sym) -> sounds::Snd { *self.cache.entry(key).or_insert_with(|| sounds::parse(key.as_str())) }
    /// Never the same shape twice in a row.
    fn variation(&mut self, s: sounds::Snd) -> u32 {
        let last = self.last_var.get(&s).copied().unwrap_or(255);
        let mut v = self.rng.below(sounds::VARIATIONS) as u8;
        if v == last { v = (v + 1 + self.rng.below(sounds::VARIATIONS - 1) as u8) % sounds::VARIATIONS as u8; }
        self.last_var.insert(s, v);
        v as u32
    }
    fn emit(&mut self, patch: patch::Patch, at: Option<glam::Vec3>, gain: f32, s: sounds::Snd, key: Sym) -> Option<Cmd> {
        let mut gain = clean(gain, 0.0, 4.0);
        if gain <= 0.0 { return None; }
        let at = match at { Some(v) => Some(vec_ok(v)?), None => None };
        // the same sound again within a blink is one event heard twice: drop it, and soften a quick repeat
        let since = self.now - self.last_at.get(&s).copied().unwrap_or(-10.0);
        if since < 0.028 && patch.prio < 200 { return None; }
        if since < 0.11 { gain *= 0.72; }
        self.last_at.insert(s, self.now);
        self.caption(s, key, at, patch.radius, patch.bus);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        s.hash(&mut h);
        let tag = (h.finish() as u16) | 1;
        Some(Cmd::Play { patch, at, gain, seed: self.rng.next(), occ: if at.is_some() && patch.bus != patch::Bus::Ui { self.occ } else { 0.0 }, tag })
    }
    fn play(&mut self, at: Option<glam::Vec3>, sound: Sym, gain: f32, pitch: f32) -> Option<Cmd> {
        let mut s = self.snd(sound);
        // content often names an interface sound for something out in the world (a machine that clicks, a gate that refuses)
        if let Some(p) = at && (p.x - self.lpos[0]).powi(2) + (p.y - self.lpos[1]).powi(2) + (p.z - self.lpos[2]).powi(2) > 9.0 {
            s = match s { sounds::Snd::Click | sounds::Snd::Hover => sounds::Snd::MachineClick, sounds::Snd::Deny => sounds::Snd::MachineThunk, sounds::Snd::Open => sounds::Snd::DoorOpen, sounds::Snd::Close => sounds::Snd::DoorClose, sounds::Snd::Page => sounds::Snd::Paper, other => other };
        }
        let v = self.variation(s);
        let patch = sounds::build(s, v, &mut self.rng, clean(pitch, 0.25, 4.0));
        let c = self.emit(patch, at, gain, s, sound);
        if c.is_some() { self.sting = match s { sounds::Snd::Law => Some(Sting::Law), sounds::Snd::Gift => Some(Sting::Gift), sounds::Snd::SleepIn => Some(Sting::Sleep), sounds::Snd::Wake => Some(Sting::Wake), _ => None }; }
        c
    }
    fn creature(&mut self, at: Option<glam::Vec3>, body: BodyPlan, size: f32, voice: Sym, call: Call, gain: f32) -> Option<Cmd> {
        let vs = if voice.is_none() { sounds::Snd::Blip } else { self.snd(voice) };
        let id = sounds::Snd::Cry(body, call);
        let v = self.variation(id);
        let patch = sounds::species_cry(body, clean(size, 0.15, 8.0), vs, call, v, &mut self.rng);
        self.emit(patch, at, gain, id, Sym::NONE)
    }
    fn spell(&mut self, at: Option<glam::Vec3>, verb: SpellVerb, form: SpellForm, subject: Option<Prop>, stage: SpellStage, power: f32) -> Option<Cmd> {
        let elem = extra::elem_of(subject);
        let id = sounds::Snd::Spell(extra::VERBS.iter().position(|v| *v == verb).unwrap_or(0) as u8, extra::ELEMS.iter().position(|e| *e == elem).unwrap_or(10) as u8, stage as u8);
        let v = self.variation(id);
        let patch = extra::spell(verb, form, elem, stage, clean(power, 0.0, 1.0), v, &mut self.rng);
        self.emit(patch, at, 1.0, id, Sym::NONE)
    }
    /// Pitch and vocal tract of a voice key: `voice_low/mid/high`, a manner (`gruff`, `warm`, ...), or any other key for a stable voice of its own.
    fn voice(&mut self, voice: Sym) -> (f32, f32) {
        *self.voices.entry(voice).or_insert_with(|| {
            let k = voice.as_str();
            let h = voice.stable_hash();
            let (a, b) = ((h & 0xFFFF) as f32 / 65535.0, ((h >> 16) & 0xFFFF) as f32 / 65535.0);
            if k.contains("low") { (100.0 + 16.0 * a, 0.86 + 0.08 * b) } else if k.contains("high") { (215.0 + 35.0 * a, 1.08 + 0.1 * b) } else if k.contains("mid") || k.is_empty() { (148.0 + 22.0 * a, 0.96 + 0.08 * b) }
            else { match k { "gruff" | "blunt" => (96.0 + 14.0 * a, 0.84), "grand" => (112.0 + 10.0 * a, 0.88), "dry" => (135.0 + 10.0 * a, 1.02), "warm" => (165.0 + 15.0 * a, 0.95), "sly" => (178.0 + 12.0 * a, 1.08), "nervous" => (225.0 + 20.0 * a, 1.12), "dreamy" => (205.0 + 15.0 * a, 1.0), _ => (98.0 + 150.0 * a, 0.86 + 0.3 * (0.6 * a + 0.4 * b)) } }
        })
    }
    fn say(&mut self, at: Option<glam::Vec3>, voice: Sym, text: &str, mood: Mood) -> Option<Cmd> {
        let (f, fs) = self.voice(voice);
        let words = text.split_whitespace().count().max(1);
        let syll = ((text.chars().filter(|c| c.is_alphabetic()).count() as f32 / 3.2).round() as usize).clamp(words.min(9), 9) as u8;
        // the same line always sounds the same from the same voice
        let mut r = dsp::Xs::new((rng::hash_str(text) as u32) ^ (voice.stable_hash() as u32));
        let t = text.trim_end();
        let patch = sounds::babble(f, fs, syll.max(1), mood, t.ends_with('?'), t.ends_with('!'), &mut r);
        let at3 = match at { Some(v) => Some(vec_ok(v)?), None => None };
        self.caption(sounds::Snd::Voice(1), voice, at3, patch.radius, patch.bus);
        Some(Cmd::Play { patch, at: at3, gain: 1.0, seed: r.next(), occ: if at3.is_some() { self.occ } else { 0.0 }, tag: (voice.stable_hash() as u16) | 1 })
    }
    fn listener(&mut self, pos: glam::Vec3, fwd: glam::Vec3) -> Option<Cmd> {
        let p = vec_ok(pos)?;
        let l = (fwd.x * fwd.x + fwd.z * fwd.z).sqrt();
        if l.is_finite() && l > 1e-4 { self.lfwd = [fwd.x / l, fwd.z / l]; }
        self.lpos = p;
        Some(Cmd::Listener { pos: p, fwd: self.lfwd })
    }
    fn scene(&mut self, s: Scene) -> Cmd {
        if s.biome != self.biome || self.biome.is_none() { self.biome = s.biome; self.prof = biome::profile(if s.biome.is_none() { "home_valley" } else { s.biome.as_str() }); }
        if self.captions_on && s.rain > 0.3 && self.scene.rain <= 0.3 && !s.menu { self.push_caption(Caption { text: if self.around.snow > 0.5 { "Snow begins" } else { "Rain begins" }, sound: sym!("rain"), dir: None, dist: 0.0 }); }
        self.scene = s;
        let (cave, night) = (clean(s.cave, 0.0, 1.0), clean(s.night, 0.0, 1.0));
        let time = if s.time.is_finite() { s.time.rem_euclid(1.0) } else { 0.2 };
        let mood = if s.mood.is_finite() && s.mood > 0.0 { ((s.mood - 100.0) / 100.0).clamp(-1.0, 1.0) } else { 0.0 };
        let water_pan = match self.water_at { Some(p) => { let rel = [p[0] - self.lpos[0], p[2] - self.lpos[2]]; ((rel[0] * -self.lfwd[1] + rel[1] * self.lfwd[0]) / ((rel[0] * rel[0] + rel[1] * rel[1]).sqrt() + 1.5)).clamp(-1.0, 1.0) } None => 0.0 };
        let a = self.around;
        let uw = if s.underwater { 1.0 } else { 0.0 };
        Cmd::Scene(SceneCmd {
            amb: ambience::AmbCtl { time, rain: clean(s.rain, 0.0, 1.0), wind: clean(s.wind, 0.0, 1.0), water: clean(s.water_near, 0.0, 1.0), water_pan, cave, night, underwater: uw, strange: self.strange, strain: self.strain,
                indoor: clean(a.enclosed, 0.0, 1.0) * (1.0 - cave), height: clean(a.height, 0.0, 1.0), snow: clean(a.snow, 0.0, 1.0), prof: self.prof },
            mus: music::MusicCtl { time, night, tension: clean(s.tension, 0.0, 1.0), cave, underwater: uw, strange: self.strange, strain: self.strain, mood, menu: s.menu, prof: self.prof },
            paused: s.paused, menu: s.menu, enclosed: clean(a.enclosed, 0.0, 1.0), room: clean(a.room_size, 1.0, 60.0),
        })
    }
    /// The eight sources that matter most keep their slots from frame to frame.
    fn emitters(&mut self, list: &[Emitter]) -> Cmd {
        let lp = self.lpos;
        let score = |e: &Emitter| { let d = ((e.at.x - lp[0]).powi(2) + (e.at.y - lp[1]).powi(2) + (e.at.z - lp[2]).powi(2)).sqrt(); if e.id == 0 || !e.at.is_finite() || !e.gain.is_finite() { -1.0 } else { e.gain.clamp(0.0, 2.0) * (1.0 - e.occlusion.clamp(0.0, 1.0) * 0.6) * (1.0 - d / e.kind.radius()).max(0.0) } };
        let mut best: [(f32, usize); emit::EMITTERS] = [(0.0, usize::MAX); emit::EMITTERS];
        for (i, e) in list.iter().enumerate() {
            let s = score(e);
            if s <= 0.0 { continue; }
            let mut lo = 0; for k in 1..best.len() { if best[k].0 < best[lo].0 { lo = k; } }
            if s > best[lo].0 { best[lo] = (s, i); }
        }
        let mut slots = [emit::EmitSlot::default(); emit::EMITTERS];
        for id in self.emit_ids.iter_mut() { if *id != 0 && !best.iter().any(|b| b.1 != usize::MAX && list[b.1].id == *id) { *id = 0; } }
        for b in best { if b.1 != usize::MAX && !self.emit_ids.contains(&list[b.1].id) && let Some(free) = self.emit_ids.iter().position(|x| *x == 0) { self.emit_ids[free] = list[b.1].id; } }
        for (k, id) in self.emit_ids.iter().enumerate() {
            if *id == 0 { continue; }
            if let Some(e) = list.iter().find(|e| e.id == *id) { slots[k] = emit::EmitSlot { on: true, kind: e.kind, pos: [e.at.x, e.at.y, e.at.z], gain: e.gain.clamp(0.0, 2.0), occ: e.occlusion.clamp(0.0, 1.0) }; }
        }
        Cmd::Emitters(slots)
    }
    fn volumes(&mut self, s: &AppSettings) -> Cmd {
        self.captions_on = s.captions;
        let v = |x: u8| (x.min(100) as f32 / 100.0).powf(1.6);
        Cmd::Volumes([v(s.vol_master), v(s.vol_music), v(s.vol_world), v(s.vol_voices), v(s.vol_ui)])
    }
    fn push_caption(&mut self, c: Caption) {
        let now = self.now;
        self.recent.retain(|(_, t)| now - *t < 1.5);
        if self.recent.iter().any(|(t, _)| *t == c.text) || self.caps.len() >= 16 { return; }
        self.recent.push((c.text, now));
        self.caps.push(c);
    }
    fn caption(&mut self, s: sounds::Snd, key: Sym, at: Option<[f32; 3]>, radius: f32, bus: patch::Bus) {
        if !self.captions_on || self.scene.paused { return; }
        let text = sounds::caption(s);
        if text.is_empty() { return; }
        let step = matches!(s, sounds::Snd::Impact(sounds::Act::Step, _));
        let c = match at {
            None => { if step || bus == patch::Bus::Ui && !matches!(s, sounds::Snd::Law | sounds::Snd::Gift) { return; } Caption { text, sound: key, dir: None, dist: 0.0 } }
            Some(p) => {
                let rel = [p[0] - self.lpos[0], p[1] - self.lpos[1], p[2] - self.lpos[2]];
                let d = (rel[0] * rel[0] + rel[1] * rel[1] + rel[2] * rel[2]).sqrt();
                if d > radius * 0.8 * (1.0 - 0.5 * self.occ) || (step && d < 2.5) { return; }
                let [fx, fz] = self.lfwd;
                let (right, front) = (rel[0] * -fz + rel[2] * fx, rel[0] * fx + rel[2] * fz);
                Caption { text, sound: key, dir: (d > 1.5).then(|| right.atan2(front)), dist: d }
            }
        };
        self.push_caption(c);
    }
}

/// Facing for a yaw in radians, the game's convention: 0 looks along -Z (north), positive turns right (towards +X).
fn yaw_dir(yaw: f32) -> glam::Vec3 { let y = if yaw.is_finite() { yaw } else { 0.0 }; glam::Vec3::new(y.sin(), 0.0, -y.cos()) }

pub struct Audio {
    front: Front, tx: ring::Producer<Cmd>, shared: std::sync::Arc<device::Shared>, t0: Instant,
    stop: Option<crossbeam_channel::Sender<()>>, thread: Option<std::thread::JoinHandle<()>>,
}
impl Audio {
    /// Works silently when there is no output device.
    pub fn start(s: &AppSettings) -> Audio {
        let (tx, rx) = ring::ring::<Cmd>(256);
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() ^ d.as_secs() as u32).unwrap_or(7);
        let shared = device::Shared::new(Engine::new(48_000.0, seed, Some(rx)));
        let (stop, stop_rx) = crossbeam_channel::bounded(1);
        let sh = shared.clone();
        let thread = std::thread::Builder::new().name("ws-audio".into()).spawn(move || device::run(sh, stop_rx)).ok();
        let mut a = Audio { front: Front::new(seed ^ 0x9E37), tx, shared, t0: Instant::now(), stop: Some(stop), thread };
        a.settings(s);
        a.send(Cmd::Snap);
        a
    }
    fn send(&mut self, c: Cmd) { self.tx.push(c); }
    fn tick(&mut self) { self.front.now = self.t0.elapsed().as_secs_f64(); }
    fn send_play(&mut self, c: Option<Cmd>) {
        // keep room for state updates: when the ring is nearly full, quiet world sounds are the first to go
        if let Some(c @ Cmd::Play { patch, .. }) = c && (self.tx.free() > 48 || (patch.prio >= 150 && self.tx.free() > 8)) { self.tx.push(c); }
        if let Some(s) = self.front.sting.take() { self.send(Cmd::Sting(s)); }
    }
    pub fn settings(&mut self, s: &AppSettings) { let c = self.front.volumes(s); self.send(c); }
    /// `yaw` in radians as the game uses it: 0 faces -Z (north), positive turns right. `listener_facing` takes a direction instead.
    pub fn listener(&mut self, pos: glam::Vec3, yaw: f32) { self.listener_facing(pos, yaw_dir(yaw)); }
    pub fn listener_facing(&mut self, pos: glam::Vec3, forward: glam::Vec3) { if let Some(c) = self.front.listener(pos, forward) { self.send(c); } }
    /// `at` None = in the listener's head (interface, own actions). `gain` 1 = as designed, `pitch` 1 = as designed.
    /// `law`, `gift`, `sleep` and `wake` also play their musical phrase.
    pub fn play(&mut self, at: Option<glam::Vec3>, sound: Sym, gain: f32, pitch: f32) { self.tick(); let c = self.front.play(at, sound, gain, pitch); self.send_play(c); }
    pub fn scene(&mut self, s: Scene) { let c = self.front.scene(s); self.send(c); }
    /// How much stands between the listener and the positional sounds started from now on: 0 open air, 1 solid walls.
    pub fn set_occlusion(&mut self, occ: f32) { self.front.occ = clean(occ, 0.0, 1.0); }
    /// Walls, height and snow around the listener: sets the room's echo and how much weather gets in.
    pub fn surround(&mut self, a: Surround) { if a != self.front.around { self.front.around = a; let s = self.front.scene; self.scene(s); } }
    /// The steady sources near the listener (streams, fires, machines...). Call every frame or when the set changes; the eight that matter most are heard.
    pub fn emitters(&mut self, list: &[Emitter]) { let c = self.front.emitters(list); self.send(c); }
    /// A creature's voice from its body plan and size (1 = normal for the plan; bigger is deeper and longer).
    pub fn creature(&mut self, at: Option<glam::Vec3>, body: BodyPlan, size: f32, call: Call, gain: f32) { self.creature_voice(at, body, size, Sym::NONE, call, gain); }
    /// Like `creature`, coloured by the species' `voice` key (`squeak`, `growl`, `howl`, `bird`, `hum`, ...); other keys leave it to the body.
    pub fn creature_voice(&mut self, at: Option<glam::Vec3>, body: BodyPlan, size: f32, voice: Sym, call: Call, gain: f32) { self.tick(); let c = self.front.creature(at, body, size, voice, call, gain); self.send_play(c); }
    /// One stage of a spell: the verb is the gesture, the subject its element, the form its size.
    pub fn spell(&mut self, at: Option<glam::Vec3>, verb: SpellVerb, form: SpellForm, subject: Option<Prop>, stage: SpellStage, power: f32) { self.tick(); let c = self.front.spell(at, verb, form, subject, stage, power); self.send_play(c); }
    /// Wordless speech for a line of text. `voice` is `voice_low/mid/high` or any key (each key is its own stable voice).
    pub fn say(&mut self, at: Option<glam::Vec3>, voice: Sym, text: &str, mood: Mood) { let c = self.front.say(at, voice, text, mood); self.send_play(c); }
    /// How far the world has drifted from Classic, 0..1. Bends the valley tune, the scales, the timbre and the wildlife.
    pub fn strangeness(&mut self, x: f32) { let x = clean(x, 0.0, 1.0); if x != self.front.strange { self.front.strange = x; let s = self.front.scene; self.scene(s); } }
    /// Magical strain of the place, 0..1: everything drifts off pitch.
    pub fn strain(&mut self, x: f32) { let x = clean(x, 0.0, 1.0); if x != self.front.strain { self.front.strain = x; let s = self.front.scene; self.scene(s); } }
    /// Ask for a piece by name for `secs` seconds (boss fight, a wonder, a death in the village), then back to place and hour.
    pub fn music_cue(&mut self, cue: Cue, secs: f32) { self.send(Cmd::Cue(cue, clean(secs, 1.0, 600.0))); }
    /// A short musical phrase over whatever is playing: a law settling, a gift waking, a death, sleep, waking, a discovery.
    pub fn moment(&mut self, s: Sting) { self.send(Cmd::Sting(s)); }
    /// Silence the birds for a moment (the hush before the Turning).
    pub fn duck_birds(&mut self, secs: f32) { self.send(Cmd::DuckBirds(clean(secs, 0.0, 30.0))); }
    /// Where the nearest running water is, so `Scene::water_near` comes from that side. None = all around.
    pub fn water_source(&mut self, at: Option<glam::Vec3>) { self.front.water_at = at.and_then(vec_ok); }
    /// Start a piece of music now instead of waiting for the next one.
    pub fn music_now(&mut self) { self.send(Cmd::MusicNow); }
    pub fn stop_all(&mut self) { self.send(Cmd::StopAll); }
    /// Moves pending sound captions into `out` (only filled while `AppSettings::captions` is on).
    pub fn captions(&mut self, out: &mut Vec<Caption>) { out.append(&mut self.front.caps); }
    pub fn stats(&self) -> Stats {
        use std::sync::atomic::Ordering::Relaxed;
        let s = &self.shared.stats;
        Stats { voices: s.voices.load(Relaxed), voice_cap: s.cap.load(Relaxed), cpu: f32::from_bits(s.load.load(Relaxed)), peak: f32::from_bits(s.peak.load(Relaxed)), sample_rate: s.rate.load(Relaxed), buffer: s.frames.load(Relaxed), device: s.running.load(Relaxed), lite: s.lite.load(Relaxed) }
    }
}
impl Drop for Audio {
    fn drop(&mut self) { self.stop.take(); if let Some(t) = self.thread.take() { let _ = t.join(); } }
}

/// The engine without a device: same sounds, same mix, rendered into a buffer at 48 kHz stereo.
pub struct Offline { front: Front, engine: Box<Engine> }
impl Offline {
    pub const RATE: u32 = 48_000;
    /// Full volume on every bus; the same seed gives the same samples.
    pub fn new(seed: u32) -> Offline {
        let mut o = Offline { front: Front::new(seed), engine: Engine::new(Self::RATE as f32, seed, None) };
        o.engine.apply(Cmd::Volumes([1.0; 5]));
        o.engine.apply(Cmd::Snap);
        o
    }
    /// Only one-shots: no ambience, no music.
    pub fn dry(seed: u32) -> Offline { let mut o = Offline::new(seed); o.engine.amb_on = false; o.engine.music_on = false; o }
    pub fn ambience(&mut self, on: bool) -> &mut Self { self.engine.amb_on = on; self }
    pub fn music(&mut self, on: bool) -> &mut Self { self.engine.music_on = on; self }
    fn put(&mut self, c: Option<Cmd>) {
        if let Some(c) = c { self.engine.apply(c); }
        if let Some(s) = self.front.sting.take() { self.engine.apply(Cmd::Sting(s)); }
    }
    pub fn settings(&mut self, s: &AppSettings) { let c = self.front.volumes(s); self.engine.apply(c); self.engine.apply(Cmd::Snap); }
    pub fn listener(&mut self, pos: glam::Vec3, yaw: f32) { if let Some(c) = self.front.listener(pos, yaw_dir(yaw)) { self.engine.apply(c); } }
    pub fn play(&mut self, at: Option<glam::Vec3>, sound: Sym, gain: f32, pitch: f32) { let c = self.front.play(at, sound, gain, pitch); self.put(c); }
    pub fn set_occlusion(&mut self, occ: f32) { self.front.occ = clean(occ, 0.0, 1.0); }
    pub fn surround(&mut self, a: Surround) { self.front.around = a; let s = self.front.scene; self.scene(s); }
    pub fn emitters(&mut self, list: &[Emitter]) { let c = self.front.emitters(list); self.engine.apply(c); }
    pub fn creature(&mut self, at: Option<glam::Vec3>, body: BodyPlan, size: f32, call: Call, gain: f32) { self.creature_voice(at, body, size, Sym::NONE, call, gain); }
    pub fn creature_voice(&mut self, at: Option<glam::Vec3>, body: BodyPlan, size: f32, voice: Sym, call: Call, gain: f32) { let c = self.front.creature(at, body, size, voice, call, gain); self.put(c); }
    pub fn spell(&mut self, at: Option<glam::Vec3>, verb: SpellVerb, form: SpellForm, subject: Option<Prop>, stage: SpellStage, power: f32) { let c = self.front.spell(at, verb, form, subject, stage, power); self.put(c); }
    pub fn say(&mut self, at: Option<glam::Vec3>, voice: Sym, text: &str, mood: Mood) { let c = self.front.say(at, voice, text, mood); self.put(c); }
    /// Applies at once (no cross-fade), so a render starts in the scene.
    pub fn scene(&mut self, s: Scene) { let c = self.front.scene(s); self.engine.apply(c); self.engine.apply(Cmd::Snap); }
    /// Like the live path: the engine glides to the new scene.
    pub fn scene_smooth(&mut self, s: Scene) { let c = self.front.scene(s); self.engine.apply(c); }
    pub fn strangeness(&mut self, x: f32) { self.front.strange = clean(x, 0.0, 1.0); let s = self.front.scene; self.scene_smooth(s); }
    pub fn strain(&mut self, x: f32) { self.front.strain = clean(x, 0.0, 1.0); let s = self.front.scene; self.scene_smooth(s); }
    pub fn music_cue(&mut self, cue: Cue, secs: f32) { self.engine.apply(Cmd::Cue(cue, clean(secs, 1.0, 600.0))); }
    pub fn moment(&mut self, s: Sting) { self.engine.apply(Cmd::Sting(s)); }
    pub fn water_source(&mut self, at: Option<glam::Vec3>) { self.front.water_at = at.and_then(vec_ok); }
    pub fn duck_birds(&mut self, secs: f32) { self.engine.apply(Cmd::DuckBirds(secs)); }
    pub fn music_now(&mut self) { self.engine.apply(Cmd::MusicNow); }
    pub fn captions(&mut self, out: &mut Vec<Caption>) { out.append(&mut self.front.caps); }
    pub fn voices(&self) -> u32 { self.engine.active_voices() }
    pub fn music_playing(&self) -> bool { self.engine.music.is_playing() }
    pub fn music_piece(&self) -> PieceId { self.engine.music.piece() }
    /// (ambience, music) gain the ducking applies right now; 1 = untouched.
    pub fn ducking(&self) -> (f32, f32) { self.engine.ducking() }
    /// Lowest gain the limiter applied since the last call (1 = it never worked).
    pub fn limiter_reduction(&mut self) -> f32 { self.engine.limiter_reduction() }
    /// Fills an interleaved stereo buffer. Allocation-free, like the callback.
    pub fn render_into(&mut self, out: &mut [f32]) { self.engine.process(out); self.front.now += out.len() as f64 / 2.0 / Self::RATE as f64; }
    pub fn render(&mut self, secs: f32) -> Vec<f32> {
        let mut out = vec![0.0; (secs.clamp(0.0, 3600.0) * Self::RATE as f32) as usize * 2];
        self.render_into(&mut out);
        out
    }
}

/// Render offline for tests: seconds of one sound at 48 kHz stereo.
pub fn render(sound: Sym, secs: f32) -> Vec<f32> {
    let mut o = Offline::dry(sound.stable_hash() as u32);
    o.play(None, sound, 1.0, 1.0);
    o.render(secs)
}

#[cfg(test)]
mod tests;
