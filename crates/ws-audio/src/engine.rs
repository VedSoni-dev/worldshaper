//! The mixer that runs inside the audio callback (and offline). Fixed memory, no locks, no allocation after `new`.
use crate::ambience::{AmbCtl, Ambience};
use crate::dsp::*;
use crate::music::{Music, MusicCtl};
use crate::patch::{Bus, Patch, Voice};
use crate::ring::Consumer;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Physical voice slots; `MAX_VOICES` may sound at once, the rest absorb fade-outs of stolen voices.
pub const SLOTS: usize = 22;
pub const MAX_VOICES: usize = 16;
/// Never shed below this many voices, however slow the machine.
pub const MIN_VOICES: usize = 6;
/// Share of one core the callback may use before it starts dropping the least important voices.
pub const CPU_BUDGET: f32 = 0.03;

#[derive(Clone, Copy)]
pub struct SceneCmd { pub amb: AmbCtl, pub mus: MusicCtl, pub paused: bool, pub menu: bool }
// Commands are copied whole into the ring so that nothing on the audio side ever touches the heap.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Copy)]
pub enum Cmd {
    Play { patch: Patch, at: Option<[f32; 3]>, gain: f32, seed: u32 },
    Listener { pos: [f32; 3], fwd: [f32; 2] },
    Scene(SceneCmd),
    /// master, music, world, voices, ui (0..1)
    Volumes([f32; 5]),
    DuckBirds(f32), StopAll, MusicNow,
    /// Jump every smoothed value to its target (offline renders, world load).
    Snap,
}

#[derive(Default)]
pub struct SharedStats { pub voices: AtomicU32, pub cap: AtomicU32, pub load: AtomicU32, pub peak: AtomicU32, pub rate: AtomicU32, pub frames: AtomicU32, pub running: AtomicBool }

pub struct Engine {
    pub sr: f32, voices: [Voice; SLOTS], pub amb: Ambience, pub music: Music, rv_world: Reverb, rv_music: Reverb, lim: Limiter,
    lpos: [f32; 3], lfwd: [f32; 2], vol: [f32; 5], paused: bool, menu: bool,
    g_world: f32, g_voice: f32, g_music: f32, g_ui: f32, g_master: f32, uw_lp: [f32; 2],
    pub amb_on: bool, pub music_on: bool, rx: Option<Consumer<Cmd>>, peak: f32, active: u32, cap: usize, cap_wait: u32,
}

impl Engine {
    pub fn new(sr: f32, seed: u32, rx: Option<Consumer<Cmd>>) -> Box<Engine> {
        Box::new(Engine {
            sr, voices: [Voice::idle(); SLOTS], amb: Ambience::new(sr, seed), music: Music::new(sr, seed), rv_world: Reverb::new(sr, 0.8), rv_music: Reverb::new(sr, 3.0), lim: Limiter::new(sr),
            lpos: [0.0; 3], lfwd: [0.0, -1.0], vol: [0.8, 0.6, 0.9, 0.8, 0.6], paused: false, menu: false,
            g_world: 0.0, g_voice: 0.0, g_music: 0.0, g_ui: 0.0, g_master: 0.0, uw_lp: [0.0; 2], amb_on: true, music_on: true, rx, peak: 0.0, active: 0, cap: MAX_VOICES, cap_wait: 0,
        })
    }
    /// Rebuild the rate-dependent parts for a new device. Allocates: call it outside the callback.
    pub fn set_rate(&mut self, sr: f32) {
        if (sr - self.sr).abs() < 1.0 { return; }
        let (a, m) = (self.amb.tgt, self.music.tgt);
        self.sr = sr; self.amb = Ambience::new(sr, 77); self.amb.tgt = a; self.amb.snap(); self.music = Music::new(sr, 78); self.music.tgt = m; self.music.snap();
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
            Cmd::Play { patch, at, gain, seed } => self.start_voice(&patch, at, gain, seed),
            Cmd::Listener { pos, fwd } => { self.lpos = pos; self.lfwd = fwd; }
            Cmd::Scene(s) => { self.amb.tgt = s.amb; self.music.tgt = s.mus; self.paused = s.paused; self.menu = s.menu; }
            Cmd::Volumes(v) => self.vol = v,
            Cmd::DuckBirds(s) => self.amb.duck = s.clamp(0.0, 30.0),
            Cmd::StopAll => for v in &mut self.voices { if v.active { v.killing = true; } },
            Cmd::MusicNow => self.music.wake(),
            Cmd::Snap => { self.amb.snap(); self.music.snap(); let t = self.targets(); self.g_world = t[0]; self.g_voice = t[1]; self.g_music = t[2]; self.g_ui = t[3]; self.g_master = t[4]; }
        }
    }
    /// With no device running: keep the latest state, forget queued one-shots so they do not all fire when a device appears.
    pub fn discard_pending(&mut self) {
        let Some(mut rx) = self.rx.take() else { return };
        while let Some(c) = rx.pop() { if !matches!(c, Cmd::Play { .. }) { self.apply(c); } }
        self.rx = Some(rx);
    }
    fn drain(&mut self) {
        let Some(mut rx) = self.rx.take() else { return };
        while let Some(c) = rx.pop() { self.apply(c); }
        self.rx = Some(rx);
    }

    fn score(&self, v: &Voice) -> f32 {
        let far = match v.pos { Some(p) => { let d = ((p[0] - self.lpos[0]).powi(2) + (p[1] - self.lpos[1]).powi(2) + (p[2] - self.lpos[2]).powi(2)).sqrt(); (d / v.patch.radius.max(1.0)).min(1.0) } None => 0.0 };
        v.patch.prio as f32 - 60.0 * far - (v.age as f32 / self.sr).min(4.0) * 6.0
    }
    fn start_voice(&mut self, patch: &Patch, at: Option<[f32; 3]>, gain: f32, seed: u32) {
        if patch.n == 0 || gain.is_nan() || gain <= 0.0 { return; }
        if let Some(p) = at { let d2 = (p[0] - self.lpos[0]).powi(2) + (p[1] - self.lpos[1]).powi(2) + (p[2] - self.lpos[2]).powi(2); if d2 > patch.radius * patch.radius { return; } }
        let Some(slot) = self.voices.iter().position(|v| !v.active) else { return };
        let sr = self.sr;
        self.voices[slot].start(patch, at, gain.min(4.0), seed, sr);
        let live = self.voices.iter().filter(|v| v.active && !v.killing).count();
        if live > self.cap {
            let mut worst = usize::MAX; let mut ws = f32::MAX;
            for (i, v) in self.voices.iter().enumerate() { if v.active && !v.killing && i != slot { let s = self.score(v); if s < ws { ws = s; worst = i; } } }
            if worst != usize::MAX { if ws <= self.score(&self.voices[slot]) { self.voices[worst].killing = true; } else { self.voices[slot].active = false; } }
        }
    }

    /// (left gain, right gain, left low-pass, right low-pass, reverb send)
    fn spatial(&self, v: &Voice, cave: f32) -> (f32, f32, f32, f32, f32) {
        let bus = match v.patch.bus { Bus::World => self.g_world, Bus::Voice => self.g_voice, Bus::Ui => self.g_ui };
        let base = v.gain * v.patch.gain * bus;
        if v.patch.bus == Bus::Ui { return (base, base, 1.0, 1.0, v.patch.send); }
        let Some(p) = v.pos else { return (base, base, 1.0, 1.0, (v.patch.send + 0.04 + cave * 0.4).min(0.9)) };
        let rel = [p[0] - self.lpos[0], p[1] - self.lpos[1], p[2] - self.lpos[2]];
        let d = (rel[0] * rel[0] + rel[1] * rel[1] + rel[2] * rel[2]).sqrt();
        let rad = v.patch.radius.max(1.0);
        let refd = (rad / 12.0).max(4.0);
        let att = (refd / (refd * 0.5 + d)).min(1.0) * (1.0 - smoothstep(0.7 * rad, rad, d));
        let inv = 1.0 / (d + 0.4);
        let [fx, fz] = self.lfwd;
        let pan = ((rel[0] * -fz + rel[2] * fx) * inv).clamp(-1.0, 1.0);
        let behind = (-(rel[0] * fx + rel[2] * fz) * inv).max(0.0);
        let g = base * att * (1.0 - 0.15 * behind);
        let cut = 18_000.0 / (1.0 + d / 40.0) * (1.0 - 0.5 * behind);
        let (cl, cr) = (cut * (1.0 - 0.5 * pan.max(0.0)), cut * (1.0 - 0.5 * (-pan).max(0.0)));
        (g * (1.0 - 0.85 * pan).sqrt(), g * (1.0 + 0.85 * pan).sqrt(), lp_coef(cl, self.sr).min(1.0), lp_coef(cr, self.sr).min(1.0), (v.patch.send + 0.04 + cave * 0.45 + 0.25 * d / rad).min(0.9))
    }

    fn block(&mut self, out: &mut [f32]) {
        let n = out.len() / 2; let sr = self.sr;
        let (mut wl, mut wr, mut sl, mut sr_) = ([0f32; BLOCK], [0f32; BLOCK], [0f32; BLOCK], [0f32; BLOCK]);
        let (mut ul, mut ur, mut ml, mut mr, mut xl, mut xr) = ([0f32; BLOCK], [0f32; BLOCK], [0f32; BLOCK], [0f32; BLOCK], [0f32; BLOCK], [0f32; BLOCK]);
        let mut mono = [0f32; BLOCK];
        let (wl, wr, sl, sr_, ul, ur, ml, mr, xl, xr, mono) = (&mut wl[..n], &mut wr[..n], &mut sl[..n], &mut sr_[..n], &mut ul[..n], &mut ur[..n], &mut ml[..n], &mut mr[..n], &mut xl[..n], &mut xr[..n], &mut mono[..n]);
        // bus gains
        let t = self.targets();
        let a = 1.0 - (-(n as f32) / (0.12 * sr)).exp();
        let (w0, m0, ma0) = (self.g_world, self.g_music, self.g_master);
        self.g_world += (t[0] - self.g_world) * a; self.g_voice += (t[1] - self.g_voice) * a; self.g_music += (t[2] - self.g_music) * a; self.g_ui += (t[3] - self.g_ui) * a; self.g_master += (t[4] - self.g_master) * a;
        let inv_n = 1.0 / n as f32;
        let (cave, uw) = (self.amb.c.cave, self.amb.c.underwater);

        // one-shot voices
        let mut active = 0;
        for vi in 0..SLOTS {
            if !self.voices[vi].active { continue; }
            let (mut tl, mut tr, al, ar, send) = self.spatial(&self.voices[vi], cave);
            let v = &mut self.voices[vi];
            let alive = v.render(sr, mono);
            if v.killing { tl = 0.0; tr = 0.0; }
            if v.fresh { v.gl = tl; v.gr = tr; v.fresh = false; }
            let (dl, dr) = ((tl - v.gl) * inv_n, (tr - v.gr) * inv_n);
            let ui = v.patch.bus == Bus::Ui;
            let (dry_l, dry_r, snd_l, snd_r): (&mut [f32], &mut [f32], &mut [f32], &mut [f32]) = if ui { (&mut *ul, &mut *ur, &mut *xl, &mut *xr) } else { (&mut *wl, &mut *wr, &mut *sl, &mut *sr_) };
            for i in 0..n {
                let x = mono[i];
                v.lp_l += al * (x - v.lp_l); v.lp_r += ar * (x - v.lp_r);
                v.gl += dl; v.gr += dr;
                let (a, b) = (v.lp_l * v.gl, v.lp_r * v.gr);
                dry_l[i] += a; dry_r[i] += b; snd_l[i] += a * send; snd_r[i] += b * send;
            }
            if !alive || v.killing || v.age > v.max_age { v.active = false; } else { active += 1; }
        }
        self.active = active;

        // ambience, scaled by the world bus
        if self.amb_on {
            let (mut al, mut ar, mut bl, mut br) = ([0f32; BLOCK], [0f32; BLOCK], [0f32; BLOCK], [0f32; BLOCK]);
            let (al, ar, bl, br) = (&mut al[..n], &mut ar[..n], &mut bl[..n], &mut br[..n]);
            self.amb.process(al, ar, bl, br);
            let dg = (self.g_world - w0) * inv_n; let mut g = w0;
            for i in 0..n { g += dg; wl[i] += al[i] * g; wr[i] += ar[i] * g; sl[i] += bl[i] * g; sr_[i] += br[i] * g; }
        }
        self.rv_world.set(0.7 + 3.3 * cave + 0.8 * uw, lerp(4500.0, 6500.0, cave) * (1.0 - 0.6 * uw));
        self.rv_world.process(sl, sr_, wl, wr, 0.6);
        if uw > 0.01 {
            let k = lp_coef(20_000.0 * (550.0f32 / 20_000.0).powf(uw), sr).min(1.0);
            for i in 0..n { self.uw_lp[0] += k * (wl[i] - self.uw_lp[0]); self.uw_lp[1] += k * (wr[i] - self.uw_lp[1]); wl[i] = self.uw_lp[0]; wr[i] = self.uw_lp[1]; }
        } else if n > 0 { self.uw_lp = [wl[n - 1], wr[n - 1]]; }

        // music; interface sounds with a tail share its reverb
        if self.music_on {
            let (mut dl, mut dr) = ([0f32; BLOCK], [0f32; BLOCK]);
            let (dl, dr) = (&mut dl[..n], &mut dr[..n]);
            self.music.process(dl, dr, ml, mr);
            let dg = (self.g_music - m0) * inv_n; let mut g = m0;
            for i in 0..n { g += dg; ul[i] += dl[i] * g; ur[i] += dr[i] * g; xl[i] += ml[i] * g; xr[i] += mr[i] * g; }
        }
        self.rv_music.set(3.0 + 1.2 * cave, 5200.0);
        self.rv_music.process(xl, xr, ul, ur, 0.85);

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
            let (at, mt) = (self.amb.tgt, self.music.tgt);
            self.amb = Ambience::new(sr, seed); self.amb.tgt = at; self.music = Music::new(sr, seed); self.music.tgt = mt;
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
        stats.peak.store(self.peak.to_bits(), Ordering::Relaxed);
        self.peak *= 0.97;
    }
    /// Tell the engine how much of a core the callback is using; it trims or restores the voice cap a step at a time.
    pub fn governor(&mut self, load: f32, frames: usize) {
        self.cap_wait = self.cap_wait.saturating_add(frames as u32);
        if (self.cap_wait as f32) < self.sr * 0.15 { return; }
        self.cap_wait = 0;
        if load > CPU_BUDGET && self.cap > MIN_VOICES {
            self.cap -= 1;
            let mut worst = usize::MAX; let mut ws = f32::MAX; let mut live = 0;
            for (i, v) in self.voices.iter().enumerate() { if v.active && !v.killing { live += 1; let s = self.score(v); if s < ws { ws = s; worst = i; } } }
            if live > self.cap && worst != usize::MAX { self.voices[worst].killing = true; }
        } else if load < CPU_BUDGET * 0.6 && self.cap < MAX_VOICES { self.cap += 1; }
    }
    pub fn voice_cap(&self) -> usize { self.cap }
    pub fn active_voices(&self) -> u32 { self.active }
    pub fn limiter_reduction(&mut self) -> f32 { let r = self.lim.reduction; self.lim.reduction = 1.0; r }
}
