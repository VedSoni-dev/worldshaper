//! The mixer that runs inside the audio callback (and offline). Fixed memory, no locks, no allocation after `new`.
use crate::ambience::{AmbCtl, Ambience};
use crate::dsp::*;
use crate::emit::{EMITTERS, EmitSlot, Emitters};
use crate::music::{Cue, Music, MusicCtl, Sting};
use crate::patch::{Bus, Patch, Voice};
use crate::ring::Consumer;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Physical voice slots; `MAX_VOICES` may sound at once, the rest absorb fade-outs of stolen voices.
pub const SLOTS: usize = 22;
pub const MAX_VOICES: usize = 16;
/// Never shed below this many voices, however slow the machine.
pub const MIN_VOICES: usize = 6;
/// Share of one core the callback may use before it starts dropping the least important voices.
pub const CPU_BUDGET: f32 = 0.038;
/// How many voices of one family (footsteps, digs, one creature's call) may overlap.
pub const SAME_FAMILY: usize = 3;

#[derive(Clone, Copy)]
pub struct SceneCmd { pub amb: AmbCtl, pub mus: MusicCtl, pub paused: bool, pub menu: bool, /** 0 open .. 1 walled in */ pub enclosed: f32, /** metres to the walls */ pub room: f32 }
// Commands are copied whole into the ring so that nothing on the audio side ever touches the heap.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Copy)]
pub enum Cmd {
    Play { patch: Patch, at: Option<[f32; 3]>, gain: f32, seed: u32, occ: f32, tag: u16 },
    Listener { pos: [f32; 3], fwd: [f32; 2] },
    Scene(SceneCmd),
    /// master, music, world, voices, ui (0..1)
    Volumes([f32; 5]),
    Emitters([EmitSlot; EMITTERS]),
    Sting(Sting), Cue(Cue, f32),
    DuckBirds(f32), StopAll, MusicNow,
    /// Jump every smoothed value to its target (offline renders, world load).
    Snap,
}

#[derive(Default)]
pub struct SharedStats { pub voices: AtomicU32, pub cap: AtomicU32, pub lite: AtomicBool, pub load: AtomicU32, pub peak: AtomicU32, pub rate: AtomicU32, pub frames: AtomicU32, pub running: AtomicBool }

/// Where the listener is, for placing a source.
#[derive(Clone, Copy)]
struct Ears { pos: [f32; 3], fwd: [f32; 2], sr: f32 }
impl Ears {
    /// (left gain, right gain, left low-pass, right low-pass, reverb send) for a point in the world.
    fn place(&self, p: [f32; 3], rad: f32, occ: f32, base: f32, send0: f32, wet: f32) -> (f32, f32, f32, f32, f32) {
        let rel = [p[0] - self.pos[0], p[1] - self.pos[1], p[2] - self.pos[2]];
        let d = (rel[0] * rel[0] + rel[1] * rel[1] + rel[2] * rel[2]).sqrt();
        let rad = rad.max(1.0);
        let refd = (rad / 12.0).max(4.0);
        let att = (refd / (refd * 0.5 + d)).min(1.0) * (1.0 - smoothstep(0.7 * rad, rad, d));
        let inv = 1.0 / (d + 0.4);
        let [fx, fz] = self.fwd;
        // walls blur direction as well as level
        let pan = ((rel[0] * -fz + rel[2] * fx) * inv).clamp(-1.0, 1.0) * (1.0 - 0.4 * occ);
        let behind = (-(rel[0] * fx + rel[2] * fz) * inv).max(0.0);
        let g = base * att * (1.0 - 0.15 * behind) * (1.0 - 0.72 * occ);
        let cut = (18_000.0 / (1.0 + d / 40.0) * (1.0 - 0.5 * behind) * 0.022f32.powf(occ)).max(300.0);
        let (cl, cr) = (cut * (1.0 - 0.5 * pan.max(0.0)), cut * (1.0 - 0.5 * (-pan).max(0.0)));
        (g * (1.0 - 0.85 * pan).sqrt(), g * (1.0 + 0.85 * pan).sqrt(), lp_coef(cl, self.sr).min(1.0), lp_coef(cr, self.sr).min(1.0), (send0 + 0.04 + wet * 0.45 + 0.25 * d / rad + 0.15 * occ).min(0.9))
    }
}

pub struct Engine {
    pub sr: f32, voices: [Voice; SLOTS], pub amb: Ambience, pub music: Music, pub emit: Emitters, rv_world: Reverb, rv_music: Reverb, lim: Limiter,
    lpos: [f32; 3], lfwd: [f32; 2], vol: [f32; 5], paused: bool, menu: bool, enclosed_t: f32, room_t: f32, enclosed: f32, room: f32,
    g_world: f32, g_voice: f32, g_music: f32, g_ui: f32, g_master: f32, uw_lp: [f32; 2],
    /// Envelopes that push other things down: speech, big moments, loud world sounds.
    d_speech: f32, d_big: f32, d_loud: f32, amb_duck: f32, mus_duck: f32,
    pub amb_on: bool, pub music_on: bool, rx: Option<Consumer<Cmd>>, peak: f32, active: u32, cap: usize, cap_wait: u32,
    /// Still over budget with the fewest voices: drop the music's reverb, half the steady sources and the outdoor echo until it passes.
    lite: bool, over: u32,
}

impl Engine {
    pub fn new(sr: f32, seed: u32, rx: Option<Consumer<Cmd>>) -> Box<Engine> {
        Box::new(Engine {
            sr, voices: [Voice::idle(); SLOTS], amb: Ambience::new(sr, seed), music: Music::new(sr, seed), emit: Emitters::new(sr, seed), rv_world: Reverb::new(sr, 0.8), rv_music: Reverb::new(sr, 3.0), lim: Limiter::new(sr),
            lpos: [0.0; 3], lfwd: [0.0, -1.0], vol: [0.8, 0.6, 0.9, 0.8, 0.6], paused: false, menu: false, enclosed_t: 0.0, room_t: 8.0, enclosed: 0.0, room: 8.0,
            g_world: 0.0, g_voice: 0.0, g_music: 0.0, g_ui: 0.0, g_master: 0.0, uw_lp: [0.0; 2], d_speech: 0.0, d_big: 0.0, d_loud: 0.0, amb_duck: 1.0, mus_duck: 1.0,
            amb_on: true, music_on: true, rx, peak: 0.0, active: 0, cap: MAX_VOICES, cap_wait: 0, lite: false, over: 0,
        })
    }
    /// Rebuild the rate-dependent parts for a new device. Allocates: call it outside the callback.
    pub fn set_rate(&mut self, sr: f32) {
        if (sr - self.sr).abs() < 1.0 { return; }
        let (a, m, e) = (self.amb.tgt, self.music.tgt, self.emit.slots);
        self.sr = sr; self.amb = Ambience::new(sr, 77); self.amb.tgt = a; self.amb.snap(); self.music = Music::new(sr, 78); self.music.tgt = m; self.music.snap();
        self.emit = Emitters::new(sr, 79); self.emit.slots = e;
        self.rv_world = Reverb::new(sr, 0.8); self.rv_music = Reverb::new(sr, 3.0); self.lim = Limiter::new(sr);
        for v in &mut self.voices { v.active = false; }
    }
    fn targets(&self) -> [f32; 5] {
        let [ma, mu, wo, vo, ui] = self.vol;
        let w = if self.paused { 0.0 } else if self.menu { 0.3 } else { 1.0 };
        [wo * w, vo * w, mu * if self.paused { 0.6 } else { 1.0 }, ui, ma]
    }
    pub fn apply(&mut self, c: Cmd) {
        match c {
            Cmd::Play { patch, at, gain, seed, occ, tag } => self.start_voice(&patch, at, gain, seed, occ, tag),
            Cmd::Listener { pos, fwd } => { self.lpos = pos; self.lfwd = fwd; }
            Cmd::Scene(s) => { self.amb.tgt = s.amb; self.music.tgt = s.mus; self.paused = s.paused; self.menu = s.menu; self.enclosed_t = s.enclosed.clamp(0.0, 1.0); self.room_t = s.room.clamp(1.0, 60.0); }
            Cmd::Volumes(v) => self.vol = v,
            Cmd::Emitters(e) => self.emit.slots = e,
            Cmd::Sting(s) => { self.music.sting(s); self.d_big = 1.0; }
            Cmd::Cue(c, secs) => { self.music.cue = c; self.music.cue_left = secs.clamp(1.0, 600.0); }
            Cmd::DuckBirds(s) => self.amb.duck = s.clamp(0.0, 30.0),
            Cmd::StopAll => for v in &mut self.voices { if v.active { v.killing = true; } },
            Cmd::MusicNow => self.music.wake(),
            Cmd::Snap => { self.amb.snap(); self.music.snap(); self.enclosed = self.enclosed_t; self.room = self.room_t; let t = self.targets(); self.g_world = t[0]; self.g_voice = t[1]; self.g_music = t[2]; self.g_ui = t[3]; self.g_master = t[4]; }
        }
    }
    /// With no device running: keep the latest state, forget queued one-shots so they do not all fire when a device appears.
    pub fn discard_pending(&mut self) {
        let Some(mut rx) = self.rx.take() else { return };
        while let Some(c) = rx.pop() { if !matches!(c, Cmd::Play { .. } | Cmd::Sting(_)) { self.apply(c); } }
        self.rx = Some(rx);
    }
    fn drain(&mut self) {
        let Some(mut rx) = self.rx.take() else { return };
        while let Some(c) = rx.pop() { self.apply(c); }
        self.rx = Some(rx);
    }

    fn score(&self, v: &Voice) -> f32 {
        let far = match v.pos { Some(p) => { let d = ((p[0] - self.lpos[0]).powi(2) + (p[1] - self.lpos[1]).powi(2) + (p[2] - self.lpos[2]).powi(2)).sqrt(); (d / v.patch.radius.max(1.0)).min(1.0) } None => 0.0 };
        v.patch.prio as f32 - 60.0 * far - 30.0 * v.occ - (v.age as f32 / self.sr).min(4.0) * 6.0
    }
    fn start_voice(&mut self, patch: &Patch, at: Option<[f32; 3]>, gain: f32, seed: u32, occ: f32, tag: u16) {
        if patch.n == 0 || gain.is_nan() || gain <= 0.0 { return; }
        if let Some(p) = at { let d2 = (p[0] - self.lpos[0]).powi(2) + (p[1] - self.lpos[1]).powi(2) + (p[2] - self.lpos[2]).powi(2); if d2 > patch.radius * patch.radius { return; } }
        let Some(slot) = self.voices.iter().position(|v| !v.active) else { return };
        // thin out a family before it machine-guns: the oldest of the same kind makes room
        if tag != 0 {
            let (mut count, mut oldest, mut age) = (0, usize::MAX, 0);
            for (i, v) in self.voices.iter().enumerate() { if v.active && !v.killing && v.tag == tag { count += 1; if v.age >= age { age = v.age; oldest = i; } } }
            if count >= SAME_FAMILY && oldest != usize::MAX { self.voices[oldest].killing = true; }
        }
        let sr = self.sr;
        self.voices[slot].start(patch, at, gain.min(4.0), seed, sr, occ, tag);
        let live = self.voices.iter().filter(|v| v.active && !v.killing).count();
        if live > self.cap {
            let mut worst = usize::MAX; let mut ws = f32::MAX;
            for (i, v) in self.voices.iter().enumerate() { if v.active && !v.killing && i != slot { let s = self.score(v); if s < ws { ws = s; worst = i; } } }
            if worst != usize::MAX { if ws <= self.score(&self.voices[slot]) { self.voices[worst].killing = true; } else { self.voices[slot].active = false; } }
        }
    }

    fn ears(&self) -> Ears { Ears { pos: self.lpos, fwd: self.lfwd, sr: self.sr } }
    fn spatial(&self, v: &Voice, wet: f32) -> (f32, f32, f32, f32, f32) {
        let bus = match v.patch.bus { Bus::World => self.g_world, Bus::Voice => self.g_voice, Bus::Ui => self.g_ui };
        let base = v.gain * v.patch.gain * bus;
        if v.patch.bus == Bus::Ui { return (base, base, 1.0, 1.0, v.patch.send); }
        match v.pos { Some(p) => self.ears().place(p, v.patch.radius, v.occ, base, v.patch.send, wet), None => (base, base, 1.0, 1.0, (v.patch.send + 0.04 + wet * 0.4).min(0.9)) }
    }

    fn block(&mut self, out: &mut [f32]) {
        let n = out.len() / 2; let sr = self.sr;
        let (mut wl, mut wr, mut sl, mut sr_) = ([0f32; BLOCK], [0f32; BLOCK], [0f32; BLOCK], [0f32; BLOCK]);
        let (mut ul, mut ur, mut ml, mut mr, mut xl, mut xr) = ([0f32; BLOCK], [0f32; BLOCK], [0f32; BLOCK], [0f32; BLOCK], [0f32; BLOCK], [0f32; BLOCK]);
        let mut mono = [0f32; BLOCK];
        let (wl, wr, sl, sr_, ul, ur, ml, mr, xl, xr, mono) = (&mut wl[..n], &mut wr[..n], &mut sl[..n], &mut sr_[..n], &mut ul[..n], &mut ur[..n], &mut ml[..n], &mut mr[..n], &mut xl[..n], &mut xr[..n], &mut mono[..n]);
        // bus gains
        let t = self.targets();
        let dtb = n as f32 / sr;
        let a = 1.0 - (-dtb / 0.12).exp();
        let (w0, m0, ma0) = (self.g_world * self.amb_duck, self.g_music * self.mus_duck, self.g_master);
        self.g_world += (t[0] - self.g_world) * a; self.g_voice += (t[1] - self.g_voice) * a; self.g_music += (t[2] - self.g_music) * a; self.g_ui += (t[3] - self.g_ui) * a; self.g_master += (t[4] - self.g_master) * a;
        let room_a = 1.0 - (-dtb / 0.5).exp();
        self.enclosed += (self.enclosed_t - self.enclosed) * room_a; self.room += (self.room_t - self.room) * room_a;
        let inv_n = 1.0 / n as f32;
        let (cave, uw) = (self.amb.c.cave, self.amb.c.underwater);
        let wet = cave.max(self.enclosed * 0.55);

        // one-shot voices
        let mut active = 0;
        let (mut pk_speech, mut pk_big, mut pk_loud) = (0f32, 0f32, 0f32);
        for vi in 0..SLOTS {
            if !self.voices[vi].active { continue; }
            let (mut tl, mut tr, al, ar, send) = self.spatial(&self.voices[vi], wet);
            let v = &mut self.voices[vi];
            let alive = v.render(sr, mono);
            if v.killing { tl = 0.0; tr = 0.0; }
            if v.fresh { v.gl = tl; v.gr = tr; v.fresh = false; }
            let (dl, dr) = ((tl - v.gl) * inv_n, (tr - v.gr) * inv_n);
            let ui = v.patch.bus == Bus::Ui;
            let (dry_l, dry_r, snd_l, snd_r): (&mut [f32], &mut [f32], &mut [f32], &mut [f32]) = if ui { (&mut *ul, &mut *ur, &mut *xl, &mut *xr) } else { (&mut *wl, &mut *wr, &mut *sl, &mut *sr_) };
            let mut pk = 0f32;
            for i in 0..n {
                let x = mono[i];
                v.lp_l += al * (x - v.lp_l); v.lp_r += ar * (x - v.lp_r);
                v.gl += dl; v.gr += dr;
                let (a, b) = (v.lp_l * v.gl, v.lp_r * v.gr);
                pk = pk.max(a.abs()).max(b.abs());
                dry_l[i] += a; dry_r[i] += b; snd_l[i] += a * send; snd_r[i] += b * send;
            }
            if v.patch.bus == Bus::Voice { pk_speech = pk_speech.max(pk); } else if v.patch.prio >= 200 { pk_big = pk_big.max(pk); } else if !ui { pk_loud = pk_loud.max(pk); }
            if !alive || v.killing || v.age > v.max_age { v.active = false; } else { active += 1; }
        }
        self.active = active;
        // followers: up at once, down over most of a second
        let rel = (-dtb / 0.7).exp();
        self.d_speech = (pk_speech / 0.05).min(1.0).max(self.d_speech * rel);
        self.d_big = (pk_big / 0.1).min(1.0).max(self.d_big * rel);
        self.d_loud = ((pk_loud - 0.12) / 0.25).clamp(0.0, 1.0).max(self.d_loud * rel);
        let amb_duck = (1.0 - 0.25 * self.d_speech) * (1.0 - 0.35 * self.d_big) * (1.0 - 0.3 * self.d_loud);
        let mus_duck = (1.0 - 0.3 * self.d_speech) * (1.0 - 0.3 * self.d_loud);
        self.amb_duck += (amb_duck - self.amb_duck) * (1.0 - (-dtb / 0.08).exp());
        self.mus_duck += (mus_duck - self.mus_duck) * (1.0 - (-dtb / 0.08).exp());

        // ambience and looping sources, scaled by the world bus
        if self.amb_on {
            let (mut al, mut ar, mut bl, mut br) = ([0f32; BLOCK], [0f32; BLOCK], [0f32; BLOCK], [0f32; BLOCK]);
            let (al, ar, bl, br) = (&mut al[..n], &mut ar[..n], &mut bl[..n], &mut br[..n]);
            self.amb.process(al, ar, bl, br);
            let w1 = self.g_world * self.amb_duck;
            let dg = (w1 - w0) * inv_n; let mut g = w0;
            for i in 0..n { g += dg; wl[i] += al[i] * g; wr[i] += ar[i] * g; sl[i] += bl[i] * g; sr_[i] += br[i] * g; }
        }
        if self.emit.slots.iter().any(|s| s.on) || self.emit.active() > 0 {
            let ears = self.ears();
            let gw = self.g_world * (1.0 - 0.2 * self.d_speech);
            let keep = if self.lite { EMITTERS / 2 } else { EMITTERS };
            self.emit.process(wl, wr, sl, sr_, keep, |p, rad, occ| ears.place(p, rad, occ, gw, 0.0, wet));
        }
        // the room: long in caves, short and close indoors, a trace outdoors
        let room_t60 = (0.25 + 0.11 * self.room).clamp(0.35, 4.5);
        let t60 = (0.7 + 3.3 * cave).max(lerp(0.7, room_t60, self.enclosed)) + 0.8 * uw;
        self.rv_world.set(t60, lerp(4500.0, 6500.0, cave) * (1.0 - 0.6 * uw));
        if !self.lite || wet > 0.2 { self.rv_world.process(sl, sr_, wl, wr, 0.6); }
        if uw > 0.01 {
            let k = lp_coef(20_000.0 * (550.0f32 / 20_000.0).powf(uw), sr).min(1.0);
            for i in 0..n { self.uw_lp[0] += k * (wl[i] - self.uw_lp[0]); self.uw_lp[1] += k * (wr[i] - self.uw_lp[1]); wl[i] = self.uw_lp[0]; wr[i] = self.uw_lp[1]; }
        } else if n > 0 { self.uw_lp = [wl[n - 1], wr[n - 1]]; }

        // music; interface sounds with a tail share its reverb
        if self.music_on {
            let (mut dl, mut dr) = ([0f32; BLOCK], [0f32; BLOCK]);
            let (dl, dr) = (&mut dl[..n], &mut dr[..n]);
            self.music.process(dl, dr, ml, mr);
            let m1 = self.g_music * self.mus_duck;
            let dg = (m1 - m0) * inv_n; let mut g = m0;
            for i in 0..n { g += dg; ul[i] += dl[i] * g; ur[i] += dr[i] * g; xl[i] += ml[i] * g; xr[i] += mr[i] * g; }
        }
        self.rv_music.set(3.0 + 1.2 * cave, 5200.0);
        if !self.lite { self.rv_music.process(xl, xr, ul, ur, 0.85); }

        let dg = (self.g_master - ma0) * inv_n; let mut g = ma0;
        let mut bad = false; let mut peak = 0f32;
        for i in 0..n {
            g += dg;
            let (a, b) = self.lim.tick((wl[i] + ul[i]) * g, (wr[i] + ur[i]) * g);
            bad |= !(a.is_finite() && b.is_finite());
            peak = peak.max(a.abs()).max(b.abs());
            out[2 * i] = a; out[2 * i + 1] = b;
        }
        if bad {
            // a filter blew up: silence this block and start clean rather than send garbage to the speakers
            out.fill(0.0);
            let seed = self.voices[0].age ^ 0x5EED;
            let (at, mt, es) = (self.amb.tgt, self.music.tgt, self.emit.slots);
            self.amb = Ambience::new(sr, seed); self.amb.tgt = at; self.music = Music::new(sr, seed); self.music.tgt = mt;
            self.emit.reset(); self.emit.slots = es;
            for v in &mut self.voices { v.active = false; }
            self.lim = Limiter::new(sr); self.uw_lp = [0.0; 2];
            for l in self.rv_reset() { l.fill(0.0); }
        } else { self.peak = self.peak.max(peak); }
    }
    fn rv_reset(&mut self) -> impl Iterator<Item = &mut Vec<f32>> { self.rv_world.buffers().chain(self.rv_music.buffers()) }

    /// Interleaved stereo.
    pub fn process(&mut self, out: &mut [f32]) {
        self.drain();
        for ch in out.chunks_mut(BLOCK * 2) { self.block(ch); }
    }
    /// Any channel layout: mono gets the sum, extra channels stay silent.
    pub fn process_device(&mut self, data: &mut [f32], channels: usize, stats: &SharedStats) {
        if channels == 2 { self.process(data); }
        else {
            self.drain();
            let mut tmp = [0f32; BLOCK * 2];
            for fr in data.chunks_mut(BLOCK * channels.max(1)) {
                let n = fr.len() / channels.max(1);
                self.block(&mut tmp[..n * 2]);
                for i in 0..n {
                    let f = &mut fr[i * channels..(i + 1) * channels];
                    if channels == 1 { f[0] = 0.5 * (tmp[2 * i] + tmp[2 * i + 1]); } else { f[0] = tmp[2 * i]; f[1] = tmp[2 * i + 1]; for x in &mut f[2..] { *x = 0.0; } }
                }
            }
        }
        stats.voices.store(self.active, Ordering::Relaxed);
        stats.cap.store(self.voice_cap() as u32, Ordering::Relaxed);
        stats.lite.store(self.lite(), Ordering::Relaxed);
        stats.peak.store(self.peak.to_bits(), Ordering::Relaxed);
        self.peak *= 0.97;
    }
    /// Tell the engine how much of a core the callback is using; it trims or restores the voice cap a step at a time.
    pub fn governor(&mut self, load: f32, frames: usize) {
        self.cap_wait = self.cap_wait.saturating_add(frames as u32);
        if (self.cap_wait as f32) < self.sr * 0.15 { return; }
        self.cap_wait = 0;
        if load > CPU_BUDGET && self.cap == MIN_VOICES { self.over += 1; if self.over > 6 { self.lite = true; } }
        else if load < CPU_BUDGET * 0.6 { self.over = 0; self.lite = false; }
        if load > CPU_BUDGET && self.cap > MIN_VOICES {
            self.cap -= 1;
            let mut worst = usize::MAX; let mut ws = f32::MAX; let mut live = 0;
            for (i, v) in self.voices.iter().enumerate() { if v.active && !v.killing { live += 1; let s = self.score(v); if s < ws { ws = s; worst = i; } } }
            if live > self.cap && worst != usize::MAX { self.voices[worst].killing = true; }
        } else if load < CPU_BUDGET * 0.6 && self.cap < MAX_VOICES { self.cap += 1; }
    }
    pub fn voice_cap(&self) -> usize { self.cap }
    pub fn lite(&self) -> bool { self.lite }
    pub fn active_voices(&self) -> u32 { self.active }
    pub fn limiter_reduction(&mut self) -> f32 { let r = self.lim.reduction; self.lim.reduction = 1.0; r }
    /// (ambience, music) gain factors the ducking is applying right now.
    pub fn ducking(&self) -> (f32, f32) { (self.amb_duck, self.mus_duck) }
}
