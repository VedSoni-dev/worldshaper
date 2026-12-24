//! Generative music. A slow sequencer walks chords and sparse melodic phrases over a felt-and-glass pluck, a warm pad and a
//! low drone. Mode, tempo, density and timbre follow time of day, biome, mood, danger, caves and how strange the world is.
//! Pieces come and go with long rests in between. The menu has its own written motif.
use crate::{biome::BiomeProfile, dsp::*};

const MUSIC_G: f32 = 0.2;
const PAD_G: f32 = 0.26;
const SCALES: [[f32; 7]; 10] = [
    [0.0, 2.0, 4.0, 6.0, 7.0, 9.0, 11.0], // 0 lydian
    [0.0, 2.0, 4.0, 5.0, 7.0, 9.0, 11.0], // 1 ionian
    [0.0, 2.0, 4.0, 5.0, 7.0, 9.0, 10.0], // 2 mixolydian
    [0.0, 2.0, 3.0, 5.0, 7.0, 9.0, 10.0], // 3 dorian
    [0.0, 2.0, 3.0, 5.0, 7.0, 8.0, 10.0], // 4 aeolian
    [0.0, 1.0, 3.0, 5.0, 7.0, 8.0, 10.0], // 5 phrygian
    [0.0, 2.0, 4.0, 6.0, 8.0, 9.0, 11.0], // 6 lydian augmented
    [0.0, 2.0, 3.0, 6.0, 7.0, 8.0, 11.0], // 7 hungarian minor
    [0.0, 1.0, 3.0, 4.0, 6.0, 7.0, 9.0],  // 8 octatonic
    [0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 11.0], // 9 whole tone with a leading note
];
/// Where a chord likes to go next (rows and columns are scale degrees).
const NEXT: [[u8; 7]; 7] = [[0, 1, 1, 3, 2, 3, 0], [2, 0, 0, 3, 5, 0, 0], [0, 0, 0, 5, 0, 5, 0], [4, 1, 0, 0, 3, 2, 0], [5, 0, 0, 2, 0, 3, 0], [2, 0, 1, 4, 2, 0, 0], [5, 0, 0, 2, 0, 3, 0]];
const MENU_CHORDS: [i32; 8] = [0, 5, 3, 4, 0, 2, 3, 4];
/// The menu motif: (bar, sixteenth, scale degree above the melody octave, length in sixteenths).
const MOTIF: [(u8, u8, i8, u8); 28] = [
    (0, 0, 4, 6), (0, 6, 2, 2), (0, 8, 4, 4), (0, 12, 7, 4), (1, 0, 6, 8), (1, 8, 5, 4), (1, 12, 4, 4),
    (2, 0, 5, 6), (2, 6, 3, 2), (2, 8, 5, 4), (2, 12, 8, 4), (3, 0, 7, 6), (3, 6, 6, 2), (3, 8, 4, 8),
    (4, 0, 9, 6), (4, 6, 7, 2), (4, 8, 9, 4), (4, 12, 11, 4), (5, 0, 9, 8), (5, 8, 8, 4), (5, 12, 6, 4),
    (6, 0, 7, 6), (6, 6, 5, 2), (6, 8, 3, 4), (6, 12, 5, 4), (7, 0, 4, 4), (7, 4, 1, 4), (7, 8, 0, 8),
];

#[derive(Clone, Copy, Debug)]
pub struct MusicCtl { pub time: f32, pub night: f32, pub tension: f32, pub cave: f32, pub strange: f32, pub strain: f32, /** -1 sad .. 1 bright */ pub mood: f32, pub menu: bool, pub prof: BiomeProfile }
impl Default for MusicCtl { fn default() -> Self { MusicCtl { time: 0.2, night: 0.0, tension: 0.0, cave: 0.0, strange: 0.0, strain: 0.0, mood: 0.0, menu: false, prof: BiomeProfile::default() } } }

/// Brightness of the hour: dawn glows, noon is plain, night is dark.
fn hour_bright(t: f32) -> f32 {
    const P: [(f32, f32); 9] = [(0.0, 1.0), (0.08, 0.8), (0.25, 0.55), (0.42, 0.3), (0.5, 0.0), (0.6, -0.6), (0.9, -0.6), (0.97, 0.4), (1.0, 1.0)];
    let t = t.rem_euclid(1.0);
    for w in P.windows(2) { if t <= w[1].0 { return lerp(w[0].1, w[1].1, (t - w[0].0) / (w[1].0 - w[0].0)); } }
    1.0
}

#[derive(Clone, Copy, Default)]
struct Pluck { on: bool, delay: i32, ph: f32, mph: f32, ph2: f32, w: f32, ratio: f32, idx: f32, idx_k: f32, g2: f32, env: f32, att: f32, rising: bool, k: f32, gl: f32, gr: f32, send: f32 }
#[derive(Clone, Copy, Default)]
struct Pad { on: bool, gate: bool, pa: f32, pb: f32, pc: f32, w: f32, env: f32, att: f32, rel: f32, gain: f32, gl: f32, gr: f32, bright: f32, vph: f32, vw: f32, vd: f32, tph: f32, tw: f32, td: f32 }
#[derive(Clone, Copy, Default)]
struct Thump { on: bool, ph: f32, w: f32, env: f32, g: f32 }

pub struct Music {
    sr: f32, rng: Xs, pub tgt: MusicCtl, c: MusicCtl,
    plucks: [Pluck; 12], pads: [Pad; 16], thumps: [Thump; 2],
    until_step: f32, step: u32, bpm: f32,
    root: f32, scale: usize, degree: i32, chord_left: u32,
    playing: bool, piece_left: f32, was_menu: bool,
    phrase: [(i8, u8); 8], phrase_n: usize, mel_i: usize, note_wait: u32, motif: [(i8, u8); 8], motif_n: usize,
    arp_bars: u32, arp_kind: u8, heart_t: f32, heart_g: f32,
}

impl Music {
    pub fn new(sr: f32, seed: u32) -> Music {
        Music { sr, rng: Xs::new(seed ^ 0x3C6E), tgt: MusicCtl::default(), c: MusicCtl::default(), plucks: [Pluck::default(); 12], pads: [Pad::default(); 16], thumps: [Thump::default(); 2],
            until_step: 0.0, step: 0, bpm: 60.0, root: 50.0, scale: 1, degree: 0, chord_left: 0, playing: false, piece_left: 6.0, was_menu: false,
            phrase: [(0, 0); 8], phrase_n: 0, mel_i: 0, note_wait: 8, motif: [(0, 0); 8], motif_n: 0, arp_bars: 0, arp_kind: 0, heart_t: 0.0, heart_g: 0.0 }
    }
    pub fn snap(&mut self) { self.c = self.tgt; }
    /// Start a piece now instead of waiting out the rest.
    pub fn wake(&mut self) { if !self.playing { self.playing = true; self.piece_left = self.rng.range(80.0, 150.0); self.chord_left = 0; self.note_wait = 4; } }
    pub fn is_playing(&self) -> bool { self.playing }

    /// Brightness of the hour, also dark when the scene says night without a matching clock.
    fn hour(&self) -> f32 { hour_bright(self.c.time).min(1.0 - 1.6 * self.c.night.clamp(0.0, 1.0)) }
    fn midi(&self, deg: i32) -> f32 { self.root + 12.0 * deg.div_euclid(7) as f32 + SCALES[self.scale][deg.rem_euclid(7) as usize] }
    fn detune(&mut self) -> f32 { let c = (self.c.strange * 35.0 + self.c.strain * 25.0) * self.rng.bi(); (c / 1200.0).exp2() }

    fn pluck(&mut self, midi: f32, vel: f32, pan: f32, dark: f32) {
        let c = self.c;
        let f = (midi_hz(midi) * self.detune()).min(self.sr * 0.2);
        let sr = self.sr;
        let glass = (c.prof.glass * 0.8 + c.strange * 0.5).min(1.0);
        let swell = self.rng.chance(c.strange * 0.3);
        let delay = (self.rng.range(0.0, 0.014) * sr) as i32;
        let ratio = if c.strange > 0.45 && self.rng.chance(c.strange) { [1.41, 2.76, 3.52][self.rng.below(3) as usize] } else if glass > 0.5 { 3.0 } else { 1.0 };
        let slot = match self.plucks.iter().position(|p| !p.on) { Some(i) => i, None => { let mut b = 0; for i in 1..self.plucks.len() { if self.plucks[i].env < self.plucks[b].env { b = i; } } b } };
        let long = 1.0 + 0.6 * c.cave + 0.5 * glass;
        let tcs = ((0.95 * (440.0 / f).powf(0.4)).clamp(0.3, 2.4) * long * (1.0 - 0.3 * dark)).min(3.2);
        // long ringing notes pile up, so they start quieter
        let g = vel * MUSIC_G * (1.0 - 0.25 * glass) / long.sqrt();
        self.plucks[slot] = Pluck { on: true, delay, ph: 0.0, mph: 0.0, ph2: 0.0, w: f / sr, ratio, idx: (0.9 + 1.1 * vel) * (1.0 - 0.55 * dark) * (0.6 + 0.9 * glass + c.strange * 0.6) / std::f32::consts::TAU,
            idx_k: (-1.0 / ((0.07 + 0.25 * glass) * sr)).exp(), g2: 0.14 * (1.0 - dark), env: 0.0, att: 1.0 / ((if swell { 0.35 } else { 0.004 + 0.004 * dark }) * sr), rising: true,
            k: (-1.0 / (tcs * sr)).exp(), gl: g * (1.0 - 0.7 * pan).sqrt(), gr: g * (1.0 + 0.7 * pan).sqrt(), send: 0.34 + 0.25 * c.cave };
    }

    fn pad_on(&mut self, midi: f32, gain: f32, pan: f32, att: f32, rel: f32, trem: f32) {
        let c = self.c;
        let f = midi_hz(midi) * self.detune();
        let sr = self.sr;
        let slot = match self.pads.iter().position(|p| !p.on) { Some(i) => i, None => { let mut b = 0; for i in 1..self.pads.len() { if self.pads[i].env < self.pads[b].env { b = i; } } b } };
        let ph = self.rng.f();
        self.pads[slot] = Pad { on: true, gate: true, pa: ph, pb: ph + 0.37, pc: ph + 0.71, w: f / sr, env: 0.0, att: tc(att, sr), rel: tc(rel, sr), gain: gain * MUSIC_G * PAD_G, gl: (1.0 - 0.6 * pan).sqrt(), gr: (1.0 + 0.6 * pan).sqrt(),
            bright: 0.1 + 0.25 * c.prof.glass + 0.1 * self.hour().max(0.0), vph: self.rng.f(), vw: self.rng.range(0.18, 0.33) / sr, vd: 0.0015 + 0.012 * c.strange + 0.008 * c.strain, tph: 0.0, tw: 6.3 / sr, td: trem };
    }
    fn pads_off(&mut self) { for p in &mut self.pads { p.gate = false; } }

    fn pick_mode(&mut self) {
        let c = self.c;
        let b = self.hour() + c.prof.bright + c.mood * 0.8 - c.tension * 1.6 - c.cave * 0.4;
        self.scale = if b > 0.95 { 0 } else if b > 0.3 { 1 } else if b > -0.1 { 2 } else if b > -0.55 { 3 } else if b > -1.15 { 4 } else { 5 };
        if c.strange > 0.35 && self.rng.chance(c.strange) { self.scale = if c.strange < 0.6 { 6 + self.rng.below(2) as usize } else { 6 + self.rng.below(4) as usize }; }
    }

    fn next_chord(&mut self) {
        let c = self.c;
        if c.menu {
            self.root = 50.0; self.scale = 1; self.degree = MENU_CHORDS[(self.step / 16 % 8) as usize]; self.chord_left = 16;
        } else {
            self.root = 48.0 + c.prof.root - if c.cave > 0.5 { 2.0 } else { 0.0 };
            self.pick_mode();
            let row = NEXT[self.degree.rem_euclid(7) as usize];
            let total: u32 = row.iter().map(|&x| x as u32).sum();
            let mut pick = self.rng.below(total.max(1));
            for (i, &wt) in row.iter().enumerate() { if pick < wt as u32 { self.degree = i as i32; break; } pick -= wt as u32; }
            if c.cave > 0.6 && self.rng.chance(0.5) { self.degree = 0; }
            self.chord_left = if c.tension > 0.5 { 16 } else { 32 };
        }
        self.pads_off();
        let d = self.degree;
        let slow = if c.menu { 1.2 } else { 2.2 + 1.5 * c.night };
        let open = c.prof.wide || c.night > 0.6 || c.cave > 0.5;
        let quiet = 1.0 - 0.45 * c.tension;
        let rel = if c.tension > 0.5 { 2.2 } else { 4.0 };
        let low = if c.cave > 0.5 { -7 } else { 0 };
        let m = [self.midi(d + low), self.midi(d + 4 + low), self.midi(d + if open { 8 } else { 9 }), self.midi(d + if open { 11 } else { 13 }), self.midi(d - 7)];
        self.pad_on(m[0], 0.5 * quiet, -0.3, slow, rel, 0.0);
        self.pad_on(m[1], 0.36 * quiet, 0.35, slow * 1.2, rel, 0.0);
        self.pad_on(m[2], 0.3 * quiet, -0.55, slow * 1.4, rel * 1.1, 0.0);
        if !c.menu && c.tension < 0.5 && self.hour() > -0.3 { self.pad_on(m[3], 0.16, 0.6, slow * 1.8, 5.0, 0.0); }
        self.pad_on(m[4].max(31.0), 0.36 + 0.2 * c.cave, 0.0, slow, rel, 0.0);
        if c.tension > 0.3 && !c.menu {
            let t = smoothstep(0.3, 0.9, c.tension);
            let (a, b) = (self.root + 1.0, self.root + 18.0);
            self.pad_on(a, 0.5 * t, -0.5, 1.2, 2.0, 0.65);
            self.pad_on(b, 0.3 * t, 0.5, 1.5, 2.0, 0.75);
        }
    }

    fn new_phrase(&mut self) {
        let c = self.c;
        let dens = (c.prof.density * (1.0 - 0.75 * c.tension) * (1.0 - 0.5 * c.cave) * (1.0 - 0.35 * c.night)).max(0.15) * if c.menu { 1.6 } else { 1.0 };
        let centre = 17 - if c.cave > 0.5 { 7 } else { 0 } + if c.prof.glass > 0.7 { 3 } else { 0 };
        let rest = (self.rng.range(12.0, 40.0) / dens) as u32;
        if self.motif_n > 0 && self.rng.chance(0.45) {
            // answer the last idea, moved and with a new ending
            let shift = [-2, -1, 1, 2, 0][self.rng.below(5) as usize];
            self.phrase = self.motif; self.phrase_n = self.motif_n;
            for p in &mut self.phrase[..self.phrase_n] { p.0 = (p.0 as i32 + shift).clamp(centre - 9, centre + 9) as i8; }
            let last = self.phrase_n - 1;
            self.phrase[last].0 = self.chord_tone(self.phrase[last].0 as i32) as i8;
        } else {
            let n = 3 + self.rng.below(5) as usize;
            let rise = self.hour() > 0.7;
            let start = centre + self.rng.below(5) as i32 - 2;
            let mut d = self.chord_tone(start);
            for i in 0..n {
                let odd = self.rng.chance(c.strange * 0.4);
                let dur = if i == n - 1 { 8 + 2 * self.rng.below(3) as u8 } else if odd { [3, 5, 7][self.rng.below(3) as usize] } else { [2, 2, 4, 4, 4, 6, 8][self.rng.below(7) as usize] };
                self.phrase[i] = (d as i8, dur);
                let mut stp = if c.prof.wide && self.rng.chance(0.35) { [-4, -3, 3, 4][self.rng.below(4) as usize] } else { [-2, -1, -1, 1, 1, 2, 0, -4, 4][self.rng.below(9) as usize] };
                if rise && stp < 0 && self.rng.chance(0.5) { stp = -stp; }
                if d + stp > centre + 6 { stp = -stp.abs(); } else if d + stp < centre - 6 { stp = stp.abs(); }
                d += stp;
            }
            let last = n - 1;
            self.phrase[last].0 = self.chord_tone(self.phrase[last].0 as i32) as i8;
            self.phrase_n = n; self.motif = self.phrase; self.motif_n = n;
        }
        self.mel_i = 0; self.note_wait = rest;
    }
    /// Nearest degree that belongs to the current triad.
    fn chord_tone(&self, d: i32) -> i32 {
        let mut best = d; let mut bd = 99;
        for x in d - 2..=d + 2 { let rel = (x - self.degree).rem_euclid(7); if (rel == 0 || rel == 2 || rel == 4) && (x - d).abs() < bd { bd = (x - d).abs(); best = x; } }
        best
    }

    fn thump(&mut self, g: f32, f: f32) {
        let i = if self.thumps[0].on && !self.thumps[1].on { 1 } else { 0 };
        self.thumps[i] = Thump { on: true, ph: 0.0, w: f / self.sr, env: 1.0, g: g * MUSIC_G * 0.55 };
    }

    fn do_step(&mut self) {
        let c = self.c;
        let step_s = 60.0 / self.bpm / 4.0;
        if c.menu != self.was_menu {
            self.was_menu = c.menu; self.step = 0; self.chord_left = 0; self.mel_i = 0; self.phrase_n = 0; self.motif_n = 0; self.arp_bars = 0;
            if c.menu { self.playing = true; self.note_wait = 0; } else { self.playing = false; self.piece_left = self.rng.range(4.0, 9.0); self.pads_off(); }
        }
        if !c.menu {
            self.piece_left -= step_s;
            if self.playing && self.piece_left <= 0.0 && c.tension < 0.35 { self.playing = false; self.piece_left = self.rng.range(35.0, 80.0) * (1.0 + 0.5 * c.night); self.pads_off(); }
            else if !self.playing && (self.piece_left <= 0.0 || c.tension > 0.45) { self.wake(); }
        }
        if !self.playing { return; }
        if self.chord_left == 0 { self.next_chord(); }
        self.chord_left -= 1;
        let s16 = self.step % 16; let bar = self.step / 16;
        if c.menu {
            let b16 = bar % 16;
            if b16 < 8 {
                for &(mb, ms, d, dur) in MOTIF.iter() { if mb as u32 == b16 && ms as u32 == s16 { let m = self.midi(14 + d as i32); self.pluck(m, 0.6 + 0.1 * (dur as f32 / 8.0), 0.15, 0.0); } }
                self.note_wait = 6;
            } else { self.melody_step(0.8); }
            if s16.is_multiple_of(2) {
                let pat = [0, 4, 9, 4, 7, 4, 9, 11][(s16 / 2) as usize];
                let m = self.midi(self.degree + 7 + pat);
                let pan = if s16.is_multiple_of(4) { -0.4 } else { 0.4 };
                self.pluck(m, if s16 == 0 { 0.3 } else { 0.2 }, pan, 0.5);
            }
        } else {
            let calm = 1.0 - smoothstep(0.3, 0.8, c.tension);
            if calm > 0.05 { self.melody_step(calm); }
            if s16 == 0 {
                if self.arp_bars > 0 { self.arp_bars -= 1; }
                else if self.rng.chance(0.16 * c.prof.density * calm * (1.0 - 0.6 * c.night)) { self.arp_bars = 2 + 2 * self.rng.below(2); self.arp_kind = self.rng.below(3) as u8; }
            }
            if self.arp_bars > 0 {
                let hit = match self.arp_kind { 0 => s16.is_multiple_of(4), 1 => matches!(s16, 0 | 3 | 6 | 8 | 11 | 14), _ => s16.is_multiple_of(2) };
                if hit { let k = (self.step / 2) as usize; let off = [0, 4, 9, 7, 4, 11, 9, 4][k % 8]; let m = self.midi(self.degree + 7 + off); let pan = self.rng.range(-0.5, 0.5); self.pluck(m, 0.2, pan, 0.5); }
            }
            let stars = c.night.max(c.cave * 0.6) * calm;
            if stars > 0.2 && self.rng.chance(0.03 * stars) {
                let d = 28 + [0, 1, 2, 4, 5, 7][self.rng.below(6) as usize] - if c.cave > 0.5 { 21 } else { 0 };
                let m = self.midi(d); let pan = self.rng.bi(); self.pluck(m, 0.2, pan, 0.0);
            }
            if c.tension > 0.6 && s16.is_multiple_of(2) {
                let d = [0, 0, 1, 0, 4, 0, 1, 0][(s16 / 2) as usize];
                let m = self.midi(d); self.pluck(m, 0.34 * c.tension, 0.0, 0.8);
            }
        }
        self.step += 1;
    }

    fn melody_step(&mut self, vel_scale: f32) {
        if self.note_wait > 0 { self.note_wait -= 1; return; }
        if self.mel_i >= self.phrase_n { self.new_phrase(); return; }
        let (d, dur) = self.phrase[self.mel_i];
        self.mel_i += 1;
        self.note_wait = dur as u32 - 1;
        let first = self.mel_i == 1; let last = self.mel_i == self.phrase_n;
        let vel = (if first { 0.78 } else { self.rng.range(0.5, 0.72) }) * vel_scale * (1.0 - 0.25 * self.c.night);
        let pan = self.rng.range(-0.35, 0.35);
        let m = self.midi(d as i32);
        self.pluck(m, vel, pan, 0.0);
        if last && self.rng.chance(0.3) { let m2 = self.midi(d as i32 - 7); self.pluck(m2, vel * 0.5, -pan, 0.3); }
        else if !first && self.rng.chance(0.14) { let m2 = self.midi(d as i32 - 2); self.pluck(m2, vel * 0.45, -pan, 0.3); }
        if last { let after = self.note_wait; self.new_phrase(); self.note_wait += after; }
    }

    /// Adds one block of music to the dry (`l`, `r`) and reverb (`sl`, `sr`) buses.
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], sl: &mut [f32], sr_: &mut [f32]) {
        let n = l.len(); let sr = self.sr; let dt = n as f32 / sr;
        // controls
        let a = 1.0 - (-dt / 1.2).exp();
        { let (c, t) = (&mut self.c, &self.tgt);
          c.night += (t.night - c.night) * a; c.tension += (t.tension - c.tension) * a; c.cave += (t.cave - c.cave) * a; c.strange += (t.strange - c.strange) * a; c.strain += (t.strain - c.strain) * a; c.mood += (t.mood - c.mood) * a;
          c.time = t.time; c.menu = t.menu; c.prof = t.prof; }
        let c = self.c;
        let hb = self.hour();
        self.bpm = if c.menu { 66.0 } else { (60.0 + c.prof.tempo + 5.0 * hb + c.tension * 24.0 + c.mood * 6.0 - 4.0 * c.cave).clamp(40.0, 110.0) };
        self.until_step -= n as f32;
        while self.until_step <= 0.0 { self.do_step(); self.until_step += 60.0 / self.bpm / 4.0 * sr; }

        // heartbeat under danger
        let hg = if self.playing && !c.menu { smoothstep(0.25, 0.65, c.tension) } else { 0.0 };
        self.heart_g += (hg - self.heart_g) * a;
        if self.heart_g > 0.02 {
            let period = 1.15 - 0.45 * c.tension;
            let before = self.heart_t; self.heart_t += dt;
            if self.heart_t >= period { self.heart_t -= period; self.thump(self.heart_g, 105.0); }
            else if before < period * 0.26 && self.heart_t >= period * 0.26 { self.thump(self.heart_g * 0.7, 92.0); }
        }
        for t in self.thumps.iter_mut() {
            if !t.on { continue; }
            let k = (-1.0 / (0.09 * sr)).exp(); let wk = (-1.0 / (0.05 * sr)).exp(); let wmin = 52.0 / sr;
            for i in 0..n { let s = fsin(t.ph) * t.env * t.g * (1.0 - t.env).min(0.08) * 12.5; t.ph += t.w; t.w = wmin + (t.w - wmin) * wk; t.env *= k; l[i] += s; r[i] += s; }
            t.ph -= t.ph.floor();
            if t.env < 1e-3 { t.on = false; }
        }

        // pads
        for p in self.pads.iter_mut() {
            if !p.on { continue; }
            p.vph += p.vw * n as f32; p.vph -= p.vph.floor();
            let w = p.w * (1.0 + p.vd * fsin(p.vph));
            let (wa, wb, wc) = (w, w * 1.0031, w * 2.0015);
            let coef = if p.gate { p.att } else { p.rel };
            let tgt = if p.gate { 1.0 } else { 0.0 };
            let g = p.gain; let br = p.bright;
            for i in 0..n {
                p.env += (tgt - p.env) * coef;
                let mut e = p.env * g;
                if p.td > 0.0 { p.tph += p.tw; if p.tph >= 1.0 { p.tph -= 1.0; } e *= 1.0 - p.td * (0.5 + 0.5 * fsin(p.tph)); }
                let sa = fsin(p.pa); let sb = fsin(p.pb); let sc = fsin(p.pc) * br;
                p.pa += wa; p.pb += wb; p.pc += wc;
                let xl = (sa * 0.75 + sb * 0.25 + sc) * e * p.gl; let xr = (sa * 0.25 + sb * 0.75 + sc) * e * p.gr;
                l[i] += xl; r[i] += xr; sl[i] += xl * 0.12; sr_[i] += xr * 0.12;
            }
            p.pa -= p.pa.floor(); p.pb -= p.pb.floor(); p.pc -= p.pc.floor();
            if !p.gate && p.env < 2e-4 { p.on = false; p.env = 0.0; }
        }

        // plucks
        for p in self.plucks.iter_mut() {
            if !p.on { continue; }
            let mut i0 = 0;
            if p.delay > 0 { if p.delay as usize >= n { p.delay -= n as i32; continue; } i0 = p.delay as usize; p.delay = 0; }
            let (w, wm, w2) = (p.w, p.w * p.ratio, p.w * 2.004);
            for i in i0..n {
                if p.rising { p.env += p.att; if p.env >= 1.0 { p.env = 1.0; p.rising = false; } } else { p.env *= p.k; }
                let s = (fsin(p.ph + p.idx * fsin(p.mph)) + p.g2 * fsin(p.ph2)) * p.env;
                p.ph += w; p.mph += wm; p.ph2 += w2; p.idx *= p.idx_k;
                let xl = s * p.gl; let xr = s * p.gr;
                l[i] += xl; r[i] += xr; sl[i] += xl * p.send; sr_[i] += xr * p.send;
            }
            p.ph -= p.ph.floor(); p.mph -= p.mph.floor(); p.ph2 -= p.ph2.floor();
            if !p.rising && p.env < 3e-4 { p.on = false; }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn hours() { assert!(hour_bright(0.0) > 0.9 && hour_bright(0.25) > 0.4 && hour_bright(0.75) < -0.5 && hour_bright(0.5).abs() < 0.05); }
    #[test] fn motif_fits_its_bars() { for &(b, s, d, len) in MOTIF.iter() { assert!(b < 8 && s as u32 + len as u32 <= 16 && (0..=11).contains(&d)); } }
    #[test] fn chord_tones() { let mut m = Music::new(48_000.0, 1); m.degree = 3; for d in 10..24 { let t = m.chord_tone(d); assert!((t - d).abs() <= 1); assert!([0, 2, 4].contains(&(t - 3).rem_euclid(7))); } }
}
