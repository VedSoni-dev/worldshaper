//! Generative music in twelve pieces. Each piece has its own mode, tempo, chord loop, lead instrument, accompaniment and a
//! written motif; between statements of the motif a phrase generator improvises in the same mode. The valley's own tune
//! (`LEIT`) is stated in full by the menu and quoted by every other piece in its own colour: slowed, inverted, in the
//! bass. As the world grows strange the quote itself bends: wrong notes, then backwards, then upside down.
//! World pieces come and go with long rests; danger, boss, wonder and grief hold while they are called for.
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

/// The valley's tune: (sixteenth, scale degree, length). Two bars.
pub const LEIT: [(u8, i8, u8); 7] = [(0, 4, 6), (6, 2, 2), (8, 4, 4), (12, 7, 4), (16, 6, 8), (24, 5, 4), (28, 4, 4)];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum PieceId { Menu, Dawn, Day, Dusk, Night, Caves, Snow, Sea, Danger, Boss, Wonder, Grief }
pub const PIECES: [PieceId; 12] = [PieceId::Menu, PieceId::Dawn, PieceId::Day, PieceId::Dusk, PieceId::Night, PieceId::Caves, PieceId::Snow, PieceId::Sea, PieceId::Danger, PieceId::Boss, PieceId::Wonder, PieceId::Grief];
/// A piece the game asks for by name; `Auto` follows place and hour.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Cue { #[default] Auto, Boss, Wonder, Grief }
/// A short musical event played over whatever is sounding, in its key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sting { Law, Gift, Death, Sleep, Wake, Discovery }

#[derive(Clone, Copy, PartialEq, Eq)] enum Lead { Pluck, Glass, Flute, Bowed }
type Note = (u8, u8, i8, u8); // bar, step, degree above the piece's melody octave, length in steps
struct Piece {
    id: PieceId, scale: usize, root: f32, bpm: f32, bar: u32, chords: &'static [i8], motif: &'static [Note], lead: Lead, oct: i32,
    arp: u8, perc: u8, pad: f32, bass: f32, dens: f32, rests: bool, /** how the valley tune is quoted: 1 plain, 2 slow, 3 inverted, 4 in the bass */ leit: u8, glass: f32,
}
const P_MENU: Piece = Piece { id: PieceId::Menu, scale: 1, root: 2.0, bpm: 66.0, bar: 16, chords: &[0, 5, 3, 4, 0, 2, 3, 4], lead: Lead::Pluck, oct: 14, arp: 1, perc: 0, pad: 1.0, bass: 1.0, dens: 1.5, rests: false, leit: 1, glass: 0.1,
    motif: &[(0, 0, 4, 6), (0, 6, 2, 2), (0, 8, 4, 4), (0, 12, 7, 4), (1, 0, 6, 8), (1, 8, 5, 4), (1, 12, 4, 4), (2, 0, 5, 6), (2, 6, 3, 2), (2, 8, 5, 4), (2, 12, 8, 4), (3, 0, 7, 6), (3, 6, 6, 2), (3, 8, 4, 8),
        (4, 0, 9, 6), (4, 6, 7, 2), (4, 8, 9, 4), (4, 12, 11, 4), (5, 0, 9, 8), (5, 8, 8, 4), (5, 12, 6, 4), (6, 0, 7, 6), (6, 6, 5, 2), (6, 8, 3, 4), (6, 12, 5, 4), (7, 0, 4, 4), (7, 4, 1, 4), (7, 8, 0, 8)] };
const P_DAWN: Piece = Piece { id: PieceId::Dawn, scale: 0, root: 0.0, bpm: 58.0, bar: 16, chords: &[0, 1, 0, 4], lead: Lead::Flute, oct: 14, arp: 2, perc: 0, pad: 1.0, bass: 0.6, dens: 0.9, rests: true, leit: 2, glass: 0.3,
    motif: &[(0, 0, 0, 4), (0, 4, 2, 4), (0, 8, 4, 8), (1, 0, 5, 12), (2, 0, 4, 4), (2, 4, 5, 4), (2, 8, 7, 8), (3, 0, 8, 14)] };
const P_DAY: Piece = Piece { id: PieceId::Day, scale: 1, root: 0.0, bpm: 72.0, bar: 16, chords: &[0, 3, 5, 4], lead: Lead::Pluck, oct: 14, arp: 1, perc: 1, pad: 0.9, bass: 0.9, dens: 1.0, rests: true, leit: 1, glass: 0.1,
    motif: &[(0, 0, 4, 2), (0, 2, 5, 2), (0, 4, 7, 4), (0, 8, 5, 2), (0, 10, 4, 2), (0, 12, 2, 4), (1, 0, 3, 4), (1, 4, 4, 2), (1, 6, 5, 2), (1, 8, 4, 8), (2, 0, 5, 2), (2, 2, 7, 2), (2, 4, 9, 4), (2, 8, 7, 2), (2, 10, 5, 2), (2, 12, 4, 4), (3, 0, 4, 4), (3, 4, 2, 4), (3, 8, 1, 8)] };
const P_DUSK: Piece = Piece { id: PieceId::Dusk, scale: 3, root: 0.0, bpm: 54.0, bar: 16, chords: &[0, 6, 3, 0], lead: Lead::Bowed, oct: 7, arp: 2, perc: 0, pad: 1.0, bass: 0.9, dens: 0.7, rests: true, leit: 2, glass: 0.15,
    motif: &[(0, 0, 7, 6), (0, 6, 6, 2), (0, 8, 4, 8), (1, 0, 5, 6), (1, 6, 4, 2), (1, 8, 2, 8), (2, 0, 3, 4), (2, 4, 4, 4), (2, 8, 2, 4), (2, 12, 1, 4), (3, 0, 0, 14)] };
const P_NIGHT: Piece = Piece { id: PieceId::Night, scale: 4, root: 0.0, bpm: 48.0, bar: 16, chords: &[0, 5, 0, 3], lead: Lead::Glass, oct: 21, arp: 0, perc: 0, pad: 0.8, bass: 0.7, dens: 0.45, rests: true, leit: 2, glass: 0.7,
    motif: &[(0, 0, 7, 8), (0, 8, 4, 4), (0, 12, 5, 4), (1, 0, 4, 14), (2, 0, 7, 8), (2, 8, 4, 4), (2, 12, 2, 4), (3, 0, 0, 14)] };
const P_CAVES: Piece = Piece { id: PieceId::Caves, scale: 5, root: -2.0, bpm: 44.0, bar: 16, chords: &[0, 0, 1, 0], lead: Lead::Pluck, oct: 7, arp: 0, perc: 0, pad: 0.8, bass: 1.5, dens: 0.4, rests: true, leit: 4, glass: 0.6,
    motif: &[(0, 0, 0, 8), (0, 6, 0, 4), (0, 8, 1, 4), (0, 14, 1, 2), (1, 0, 0, 6), (1, 8, -3, 8), (2, 0, 1, 8), (2, 6, 1, 4), (2, 8, 4, 8), (3, 0, 0, 14)] };
const P_SNOW: Piece = Piece { id: PieceId::Snow, scale: 0, root: 0.0, bpm: 52.0, bar: 16, chords: &[0, 4, 3, 0], lead: Lead::Glass, oct: 21, arp: 2, perc: 0, pad: 0.6, bass: 0.3, dens: 0.5, rests: true, leit: 3, glass: 1.0,
    motif: &[(0, 0, 4, 4), (0, 4, 8, 4), (0, 8, 7, 8), (1, 0, 4, 4), (1, 4, 9, 4), (1, 8, 8, 8), (2, 0, 7, 4), (2, 4, 4, 4), (2, 8, 2, 8), (3, 0, 4, 14)] };
const P_SEA: Piece = Piece { id: PieceId::Sea, scale: 2, root: 0.0, bpm: 60.0, bar: 12, chords: &[0, 6, 3, 0], lead: Lead::Flute, oct: 14, arp: 3, perc: 0, pad: 1.1, bass: 0.9, dens: 0.7, rests: true, leit: 1, glass: 0.25,
    motif: &[(0, 0, 0, 3), (0, 3, 2, 3), (0, 6, 4, 6), (1, 0, 5, 3), (1, 3, 4, 3), (1, 6, 2, 6), (2, 0, 3, 3), (2, 3, 4, 3), (2, 6, 6, 6), (3, 0, 4, 11)] };
const P_DANGER: Piece = Piece { id: PieceId::Danger, scale: 5, root: 0.0, bpm: 92.0, bar: 16, chords: &[0, 1, 0, 6], lead: Lead::Bowed, oct: 7, arp: 4, perc: 2, pad: 0.45, bass: 0.7, dens: 0.3, rests: false, leit: 3, glass: 0.0,
    motif: &[(0, 0, 0, 2), (0, 2, 1, 2), (0, 4, 0, 4), (0, 12, 4, 4), (1, 0, 3, 2), (1, 2, 1, 2), (1, 4, 0, 8), (2, 0, 0, 2), (2, 2, 1, 2), (2, 4, 3, 4), (2, 12, 5, 4), (3, 0, 4, 2), (3, 2, 3, 2), (3, 4, 1, 4), (3, 8, 0, 8)] };
const P_BOSS: Piece = Piece { id: PieceId::Boss, scale: 7, root: -2.0, bpm: 118.0, bar: 16, chords: &[0, 0, 5, 4], lead: Lead::Bowed, oct: 7, arp: 4, perc: 3, pad: 0.55, bass: 0.9, dens: 0.5, rests: false, leit: 4, glass: 0.0,
    motif: &[(0, 0, 0, 3), (0, 3, 0, 3), (0, 6, 2, 2), (0, 8, 4, 6), (0, 14, 3, 2), (1, 0, 2, 3), (1, 3, 1, 3), (1, 6, 0, 10), (2, 0, 5, 3), (2, 3, 5, 3), (2, 6, 7, 2), (2, 8, 9, 6), (2, 14, 8, 2), (3, 0, 7, 4), (3, 4, 6, 4), (3, 8, 4, 8)] };
const P_WONDER: Piece = Piece { id: PieceId::Wonder, scale: 0, root: 0.0, bpm: 60.0, bar: 16, chords: &[0, 1, 5, 3], lead: Lead::Flute, oct: 14, arp: 5, perc: 0, pad: 1.1, bass: 0.7, dens: 0.8, rests: false, leit: 1, glass: 0.9,
    motif: &[(0, 0, 0, 2), (0, 2, 4, 2), (0, 4, 7, 2), (0, 6, 8, 2), (0, 8, 11, 8), (1, 0, 9, 4), (1, 4, 8, 4), (1, 8, 7, 8), (2, 0, 5, 2), (2, 2, 7, 2), (2, 4, 9, 2), (2, 6, 11, 2), (2, 8, 12, 8), (3, 0, 11, 4), (3, 4, 9, 4), (3, 8, 7, 8)] };
const P_GRIEF: Piece = Piece { id: PieceId::Grief, scale: 4, root: 0.0, bpm: 46.0, bar: 16, chords: &[0, 3, 5, 4], lead: Lead::Bowed, oct: 7, arp: 0, perc: 0, pad: 0.9, bass: 0.8, dens: 0.35, rests: false, leit: 3, glass: 0.2,
    motif: &[(0, 0, 4, 8), (0, 8, 6, 4), (0, 12, 4, 4), (1, 0, 3, 14), (2, 0, 2, 8), (2, 8, 4, 4), (2, 12, 2, 4), (3, 0, 0, 14)] };
fn piece(id: PieceId) -> &'static Piece {
    match id { PieceId::Menu => &P_MENU, PieceId::Dawn => &P_DAWN, PieceId::Day => &P_DAY, PieceId::Dusk => &P_DUSK, PieceId::Night => &P_NIGHT, PieceId::Caves => &P_CAVES, PieceId::Snow => &P_SNOW, PieceId::Sea => &P_SEA,
        PieceId::Danger => &P_DANGER, PieceId::Boss => &P_BOSS, PieceId::Wonder => &P_WONDER, PieceId::Grief => &P_GRIEF }
}

#[derive(Clone, Copy, Debug)]
pub struct MusicCtl { pub time: f32, pub night: f32, pub tension: f32, pub cave: f32, pub underwater: f32, pub strange: f32, pub strain: f32, /** -1 sad .. 1 bright */ pub mood: f32, pub menu: bool, pub prof: BiomeProfile }
impl Default for MusicCtl { fn default() -> Self { MusicCtl { time: 0.2, night: 0.0, tension: 0.0, cave: 0.0, underwater: 0.0, strange: 0.0, strain: 0.0, mood: 0.0, menu: false, prof: BiomeProfile::default() } } }

#[derive(Clone, Copy, Default)]
struct Pluck { on: bool, sting: bool, delay: i32, ph: f32, mph: f32, ph2: f32, w: f32, ratio: f32, idx: f32, idx_k: f32, g2: f32, env: f32, att: f32, rising: bool, k: f32, gl: f32, gr: f32, send: f32 }
/// Sustained voice: chord pads, and the flute and bowed leads (those have a gate length and some feedback for edge).
#[derive(Clone, Copy, Default)]
struct Pad { on: bool, gate: bool, chord: bool, sting: bool, gate_left: i32, pa: f32, pb: f32, pc: f32, w: f32, env: f32, att: f32, rel: f32, gain: f32, gl: f32, gr: f32, bright: f32, fb: f32, last: f32, hl: f32, hr: f32, vph: f32, vw: f32, vd: f32, tph: f32, tw: f32, td: f32, send: f32 }
#[derive(Clone, Copy, Default)]
struct Thump { on: bool, ph: f32, w: f32, wmin: f32, env: f32, g: f32 }
#[derive(Clone, Copy, Default)]
struct Tick { env: f32, k: f32, g: f32, hp: f32, pan: f32 }

pub struct Music {
    sr: f32, rng: Xs, pub tgt: MusicCtl, c: MusicCtl,
    plucks: [Pluck; 14], pads: [Pad; 18], thumps: [Thump; 2], ticks: [Tick; 2],
    cur: PieceId, in_piece: f32, pub cue: Cue, pub cue_left: f32,
    until_step: f32, step: u32, bpm: f32, root: f32, scale: usize, degree: i32,
    playing: bool, piece_left: f32,
    phrase: [(i8, u8); 8], phrase_n: usize, mel_i: usize, note_wait: u32, last_phrase: [(i8, u8); 8], last_n: usize,
    heart_t: f32, heart_g: f32, quote: [(u8, i8, u8); 7], quote_mode: u8,
    stings: [(i32, f32, f32, u8); 12], sting_n: usize, pub duck: f32,
}

impl Music {
    pub fn new(sr: f32, seed: u32) -> Music {
        Music { sr, rng: Xs::new(seed ^ 0x3C6E), tgt: MusicCtl::default(), c: MusicCtl::default(), plucks: [Pluck::default(); 14], pads: [Pad::default(); 18], thumps: [Thump::default(); 2], ticks: [Tick::default(); 2],
            cur: PieceId::Day, in_piece: 0.0, cue: Cue::Auto, cue_left: 0.0, until_step: 0.0, step: 0, bpm: 60.0, root: 50.0, scale: 1, degree: 0, playing: false, piece_left: 6.0,
            phrase: [(0, 0); 8], phrase_n: 0, mel_i: 0, note_wait: 8, last_phrase: [(0, 0); 8], last_n: 0, heart_t: 0.0, heart_g: 0.0, quote: LEIT, quote_mode: 1,
            stings: [(0, 0.0, 0.0, 0); 12], sting_n: 0, duck: 0.0 }
    }
    pub fn snap(&mut self) { self.c = self.tgt; let w = self.want(); if w != self.cur { self.enter(w); } }
    /// Start a piece now instead of waiting out the rest.
    pub fn wake(&mut self) { if !self.playing { self.playing = true; self.piece_left = self.rng.range(80.0, 140.0); self.step = 0; self.note_wait = 4; } }
    pub fn is_playing(&self) -> bool { self.playing }
    pub fn piece(&self) -> PieceId { self.cur }

    /// Which piece the world calls for right now.
    fn want(&self) -> PieceId {
        let c = &self.c;
        if c.menu { return PieceId::Menu; }
        if self.cue == Cue::Boss { return PieceId::Boss; }
        if c.tension > if self.cur == PieceId::Danger { 0.3 } else { 0.5 } { return PieceId::Danger; }
        match self.cue { Cue::Grief => return PieceId::Grief, Cue::Wonder => return PieceId::Wonder, _ => {} }
        if c.cave > 0.5 { return PieceId::Caves; }
        if c.underwater > 0.5 || c.prof.surf > 0.6 { return PieceId::Sea; }
        if c.prof.glass > 0.85 && c.prof.birds < 0.2 && c.prof.whistle > 0.9 { return PieceId::Snow; }
        let t = c.time.rem_euclid(1.0);
        if c.night > 0.6 || (0.56..0.93).contains(&t) { PieceId::Night } else if !(0.09..0.93).contains(&t) { PieceId::Dawn } else if t < 0.4 { PieceId::Day } else { PieceId::Dusk }
    }
    fn enter(&mut self, id: PieceId) {
        let was_menu = self.cur == PieceId::Menu;
        self.cur = id; self.in_piece = 0.0; self.step = 0; self.phrase_n = 0; self.mel_i = 0; self.last_n = 0; self.note_wait = 0;
        self.release_all();
        let p = piece(id);
        if !p.rests { self.playing = true; }
        else if self.playing && self.piece_left <= 0.0 { self.piece_left = self.rng.range(40.0, 90.0); }
        else if was_menu { self.playing = false; self.piece_left = self.rng.range(4.0, 9.0); }
        else if !self.playing { self.piece_left = self.piece_left.min(self.rng.range(8.0, 16.0)); }
    }

    fn midi(&self, deg: i32) -> f32 { self.root + 12.0 * deg.div_euclid(7) as f32 + SCALES[self.scale][deg.rem_euclid(7) as usize] }
    fn detune(&mut self) -> f32 { let c = (self.c.strange * 35.0 + self.c.strain * 25.0) * self.rng.bi(); (c / 1200.0).exp2() }

    fn pluck(&mut self, midi: f32, vel: f32, pan: f32, dark: f32, glass_min: f32, sting: bool) {
        let c = self.c;
        let f = (midi_hz(midi) * self.detune()).min(self.sr * 0.2);
        let sr = self.sr;
        let glass = (c.prof.glass * 0.6 + c.strange * 0.5).max(glass_min).min(1.0);
        let swell = !sting && self.rng.chance(c.strange * 0.3);
        let delay = (self.rng.range(0.0, 0.014) * sr) as i32;
        let ratio = if c.strange > 0.45 && self.rng.chance(c.strange) { [1.41, 2.76, 3.52][self.rng.below(3) as usize] } else if glass > 0.5 { 3.0 } else { 1.0 };
        let slot = match self.plucks.iter().position(|p| !p.on) { Some(i) => i, None => { let mut b = 0; for i in 1..self.plucks.len() { if self.plucks[i].env < self.plucks[b].env { b = i; } } b } };
        let long = 1.0 + 0.6 * c.cave + 0.5 * glass;
        let tcs = ((0.95 * (440.0 / f).powf(0.4)).clamp(0.3, 2.4) * long * (1.0 - 0.3 * dark)).min(3.2);
        let g = vel * MUSIC_G * (1.0 - 0.25 * glass) / long.sqrt();
        self.plucks[slot] = Pluck { on: true, sting, delay, ph: 0.0, mph: 0.0, ph2: 0.0, w: f / sr, ratio, idx: (0.9 + 1.1 * vel) * (1.0 - 0.55 * dark) * (0.6 + 0.9 * glass + c.strange * 0.6) / std::f32::consts::TAU,
            idx_k: (-1.0 / ((0.07 + 0.25 * glass) * sr)).exp(), g2: 0.14 * (1.0 - dark), env: 0.0, att: 1.0 / ((if swell { 0.35 } else { 0.004 + 0.004 * dark }) * sr), rising: true,
            k: (-1.0 / (tcs * sr)).exp(), gl: g * (1.0 - 0.7 * pan).sqrt(), gr: g * (1.0 + 0.7 * pan).sqrt(), send: 0.34 + 0.25 * c.cave };
    }
    /// A sustained voice. `gate` seconds, or negative for a chord tone held until the next chord.
    fn hold(&mut self, midi: f32, gain: f32, pan: f32, att: f32, rel: f32, trem: f32, gate: f32, bright: f32, fb: f32, vib: f32, sting: bool) {
        let c = self.c;
        let f = midi_hz(midi) * self.detune();
        let sr = self.sr;
        let slot = match self.pads.iter().position(|p| !p.on) { Some(i) => i, None => { let mut b = 0; for i in 1..self.pads.len() { if self.pads[i].env < self.pads[b].env { b = i; } } b } };
        let ph = self.rng.f();
        let chord = gate < 0.0;
        self.pads[slot] = Pad { on: true, gate: true, chord, sting, gate_left: if chord { -1 } else { (gate * sr) as i32 }, pa: ph, pb: ph + 0.37, pc: ph + 0.71, w: f / sr, env: 0.0, att: tc(att, sr), rel: tc(rel, sr),
            gain: gain * MUSIC_G * if chord { PAD_G } else { 0.6 }, gl: (1.0 - 0.6 * pan).sqrt(), gr: (1.0 + 0.6 * pan).sqrt(), bright, fb, last: 0.0, hl: 0.0, hr: 0.0,
            vph: self.rng.f(), vw: if chord { self.rng.range(0.18, 0.33) } else { 5.2 } / sr, vd: vib + 0.012 * c.strange + 0.008 * c.strain, tph: 0.0, tw: 6.3 / sr, td: trem, send: if chord { 0.12 } else { 0.3 } };
    }
    fn chord_off(&mut self) { for p in &mut self.pads { if p.chord { p.gate = false; } } }
    fn release_all(&mut self) { for p in &mut self.pads { if !p.sting { p.gate = false; } } }

    fn lead(&mut self, midi: f32, vel: f32, steps: u32, pan: f32) {
        let p = piece(self.cur);
        let secs = steps as f32 * 60.0 / self.bpm / 4.0;
        match p.lead {
            Lead::Pluck => self.pluck(midi, vel, pan, 0.0, p.glass, false),
            Lead::Glass => self.pluck(midi, vel * 0.9, pan, 0.0, p.glass.max(0.8), false),
            Lead::Flute => self.hold(midi, vel * 0.9, pan, 0.06, 0.2, 0.0, secs * 0.9, 0.12, 0.2, 0.004, false),
            Lead::Bowed => self.hold(midi, vel, pan, 0.14, 0.3, 0.0, secs * 0.95, 0.1, 0.85, 0.005, false),
        }
    }

    fn set_harmony(&mut self) {
        let c = self.c; let p = piece(self.cur);
        self.root = if p.id == PieceId::Menu { 50.0 } else { 48.0 + c.prof.root + p.root };
        let mut s = p.scale;
        if p.id == PieceId::Day { s = if c.prof.bright > 0.4 { 0 } else if c.prof.bright < -0.5 { 3 } else if c.prof.bright < -0.2 { 2 } else { 1 }; }
        if c.mood < -0.4 && s <= 2 { s += 2; } else if c.mood > 0.5 && (3..=4).contains(&s) { s -= 1; }
        if c.strange > 0.35 && p.id != PieceId::Menu && self.rng.chance(c.strange) { s = if c.strange < 0.6 { 6 + self.rng.below(2) as usize } else { 6 + self.rng.below(4) as usize }; }
        self.scale = s;
    }

    fn chord(&mut self, bar: u32) {
        let c = self.c; let p = piece(self.cur);
        if bar.is_multiple_of(p.chords.len() as u32) { self.set_harmony(); }
        self.degree = p.chords[bar as usize % p.chords.len()] as i32;
        self.chord_off();
        let d = self.degree;
        let slow = match p.id { PieceId::Menu => 1.2, PieceId::Danger | PieceId::Boss => 0.5, _ => 2.2 + 1.2 * c.night };
        let open = c.prof.wide || matches!(p.id, PieceId::Night | PieceId::Caves | PieceId::Snow | PieceId::Danger);
        let rel = if matches!(p.id, PieceId::Danger | PieceId::Boss) { 1.2 } else { 2.8 };
        let low = if p.id == PieceId::Caves { -7 } else { 0 };
        let m = [self.midi(d + low), self.midi(d + 4 + low), self.midi(d + if open { 8 } else { 9 }), self.midi(d + if open { 11 } else { 13 }), self.midi(d - 7)];
        let bright = 0.1 + 0.25 * p.glass.max(c.prof.glass * 0.6);
        self.hold(m[0], 0.5 * p.pad, -0.3, slow, rel, 0.0, -1.0, bright, 0.0, 0.0015, false);
        self.hold(m[1], 0.36 * p.pad, 0.35, slow * 1.2, rel, 0.0, -1.0, bright, 0.0, 0.0015, false);
        self.hold(m[2], 0.3 * p.pad, -0.55, slow * 1.4, rel * 1.1, 0.0, -1.0, bright, 0.0, 0.0015, false);
        if matches!(p.id, PieceId::Dawn | PieceId::Day | PieceId::Wonder | PieceId::Sea | PieceId::Menu) { self.hold(m[3], 0.16 * p.pad, 0.6, slow * 1.8, rel * 1.2, 0.0, -1.0, bright, 0.0, 0.0015, false); }
        self.hold(m[4].max(31.0), 0.36 * p.bass, 0.0, slow, rel, 0.0, -1.0, 0.1, 0.0, 0.001, false);
        if matches!(p.id, PieceId::Danger | PieceId::Boss) {
            let t = if p.id == PieceId::Boss { 1.0 } else { smoothstep(0.3, 0.9, c.tension) };
            let (a, b) = (self.root + 1.0, self.root + 18.0);
            self.hold(a, 0.5 * t, -0.5, 0.8, 1.6, 0.65, -1.0, 0.2, 0.3, 0.002, false);
            self.hold(b, 0.3 * t, 0.5, 1.0, 1.6, 0.75, -1.0, 0.2, 0.3, 0.002, false);
        }
    }

    /// The valley tune as this world now remembers it.
    fn prepare_quote(&mut self) {
        let s = self.c.strange;
        let p = piece(self.cur);
        self.quote = LEIT; self.quote_mode = p.leit;
        if s > 0.6 { let n = LEIT.len(); for i in 0..n { self.quote[i].1 = LEIT[n - 1 - i].1; } }
        if s > 0.85 || p.leit == 3 { for q in &mut self.quote { q.1 = 8 - q.1; } }
        if s > 0.3 { let k = 1 + (s * 3.0) as u32; for _ in 0..k { let i = self.rng.below(7) as usize; self.quote[i].1 += if self.rng.chance(0.5) { 1 } else { -1 }; } }
    }

    fn new_phrase(&mut self) {
        let c = self.c; let p = piece(self.cur);
        let dens = (p.dens * c.prof.density.max(0.5) * (1.0 - 0.3 * c.night)).max(0.15);
        let centre = p.oct + 3;
        let rest = (self.rng.range(10.0, 30.0) / dens) as u32;
        if self.last_n > 0 && self.rng.chance(0.45) {
            let shift = [-2, -1, 1, 2, 0][self.rng.below(5) as usize];
            self.phrase = self.last_phrase; self.phrase_n = self.last_n;
            for q in &mut self.phrase[..self.phrase_n] { q.0 = (q.0 as i32 + shift).clamp(centre - 9, centre + 9) as i8; }
            let last = self.phrase_n - 1;
            self.phrase[last].0 = self.chord_tone(self.phrase[last].0 as i32) as i8;
        } else {
            let n = 3 + self.rng.below(4) as usize;
            let start = centre + self.rng.below(5) as i32 - 2;
            let mut d = self.chord_tone(start);
            for i in 0..n {
                let odd = self.rng.chance(c.strange * 0.4);
                let dur = if i == n - 1 { 8 + 2 * self.rng.below(3) as u8 } else if odd { [3, 5, 7][self.rng.below(3) as usize] } else { [2, 2, 4, 4, 4, 6, 8][self.rng.below(7) as usize] };
                self.phrase[i] = (d as i8, dur);
                let mut stp = if c.prof.wide && self.rng.chance(0.35) { [-4, -3, 3, 4][self.rng.below(4) as usize] } else { [-2, -1, -1, 1, 1, 2, 0, -4, 4][self.rng.below(9) as usize] };
                if p.id == PieceId::Dawn && stp < 0 && self.rng.chance(0.5) { stp = -stp; }
                if d + stp > centre + 6 { stp = -stp.abs(); } else if d + stp < centre - 6 { stp = stp.abs(); }
                d += stp;
            }
            let last = n - 1;
            self.phrase[last].0 = self.chord_tone(self.phrase[last].0 as i32) as i8;
            self.phrase_n = n; self.last_phrase = self.phrase; self.last_n = n;
        }
        self.mel_i = 0; self.note_wait = rest;
    }
    /// Nearest degree that belongs to the current triad.
    fn chord_tone(&self, d: i32) -> i32 {
        let mut best = d; let mut bd = 99;
        for x in d - 2..=d + 2 { let rel = (x - self.degree).rem_euclid(7); if (rel == 0 || rel == 2 || rel == 4) && (x - d).abs() < bd { bd = (x - d).abs(); best = x; } }
        best
    }
    fn improvise(&mut self, vel_scale: f32) {
        if self.note_wait > 0 { self.note_wait -= 1; return; }
        if self.mel_i >= self.phrase_n { self.new_phrase(); return; }
        let (d, dur) = self.phrase[self.mel_i];
        self.mel_i += 1;
        self.note_wait = dur as u32 - 1;
        let first = self.mel_i == 1; let last = self.mel_i == self.phrase_n;
        let vel = (if first { 0.78 } else { self.rng.range(0.5, 0.72) }) * vel_scale * (1.0 - 0.2 * self.c.night);
        let pan = self.rng.range(-0.35, 0.35);
        let m = self.midi(d as i32);
        self.lead(m, vel, dur as u32, pan);
        if last { let after = self.note_wait; self.new_phrase(); self.note_wait += after; }
    }

    fn thump(&mut self, g: f32, f: f32, fmin: f32) {
        let i = if self.thumps[0].on && !self.thumps[1].on { 1 } else { 0 };
        self.thumps[i] = Thump { on: true, ph: 0.0, w: f / self.sr, wmin: fmin / self.sr, env: 1.0, g: g * MUSIC_G };
    }
    fn tick(&mut self, g: f32, secs: f32, pan: f32) {
        let i = if self.ticks[0].env > self.ticks[1].env { 1 } else { 0 };
        self.ticks[i] = Tick { env: 1.0, k: (-1.0 / (secs * self.sr)).exp(), g: g * MUSIC_G, hp: 0.0, pan };
    }

    fn do_step(&mut self) {
        let step_s = 60.0 / self.bpm / 4.0;
        self.in_piece += step_s;
        if self.cue != Cue::Auto { self.cue_left -= step_s; if self.cue_left <= 0.0 { self.cue = Cue::Auto; } }
        let c = self.c;
        let want = self.want();
        if want != self.cur {
            let urgent = matches!(want, PieceId::Menu | PieceId::Danger | PieceId::Boss | PieceId::Wonder | PieceId::Grief) || matches!(self.cur, PieceId::Menu | PieceId::Boss | PieceId::Wonder | PieceId::Grief);
            if urgent || (self.in_piece > 16.0 && self.step.is_multiple_of(piece(self.cur).bar)) { self.enter(want); }
        }
        let p = piece(self.cur);
        if p.rests {
            self.piece_left -= step_s;
            if self.playing && self.piece_left <= 0.0 { self.playing = false; self.piece_left = self.rng.range(35.0, 75.0) * (1.0 + 0.5 * c.night); self.release_all(); }
            else if !self.playing && self.piece_left <= 0.0 { self.wake(); }
        }
        if !self.playing { return; }
        let st = self.step % p.bar; let bar = self.step / p.bar;
        let loop_len = p.chords.len() as u32;
        let round = bar / loop_len; let lbar = bar % loop_len;
        if st == 0 { self.chord(bar); if lbar == 0 { self.prepare_quote(); } }
        // what the lead does this round: the motif, a free answer, the motif again a third up, the valley tune
        let section = if p.id == PieceId::Menu { [0u8, 1][round as usize % 2] } else { [0u8, 1, 2, 3][round as usize % 4] };
        let intensity = if p.id == PieceId::Danger { smoothstep(0.3, 0.9, c.tension) } else { 1.0 };
        match section {
            0 | 2 => {
                let lift = if section == 2 { 2 } else { 0 };
                for &(mb, ms, d, len) in p.motif.iter() {
                    if mb as u32 == lbar && ms as u32 == st {
                        let m = self.midi(p.oct + d as i32 + lift);
                        let vel = (0.62 + 0.1 * (len as f32 / 8.0).min(1.0)) * if p.id == PieceId::Danger { 0.5 + 0.5 * intensity } else { 1.0 };
                        self.lead(m, vel, len as u32, 0.15);
                        if section == 2 && len >= 8 { let m2 = self.midi(p.oct + d as i32 + lift - 7); self.pluck(m2, vel * 0.4, -0.3, 0.3, p.glass, false); }
                    }
                }
                self.note_wait = 4;
            }
            1 => self.improvise(0.85),
            _ => {
                // the valley tune, as this piece hears it
                let (stretch, oct) = match self.quote_mode { 2 => (2u32, p.oct), 4 => (1, p.oct - 14), _ => (1, p.oct) };
                let pos = lbar * p.bar + st;
                for i in 0..self.quote.len() {
                    let (qs, d, len) = self.quote[i];
                    let at = qs as u32 * stretch * p.bar / 16;
                    if at == pos && at < loop_len * p.bar {
                        let m = self.midi(oct + d as i32);
                        if self.quote_mode == 4 { self.hold(m, 0.8, 0.0, 0.1, 0.4, 0.0, len as f32 * step_s * 0.95, 0.1, 0.9, 0.004, false); self.pluck(m + 12.0, 0.4, 0.0, 0.5, 0.0, false); }
                        else { self.pluck(m, 0.7, -0.1, 0.0, p.glass.max(0.35), false); if len >= 6 { self.pluck(m - 12.0, 0.3, 0.2, 0.4, p.glass, false); } }
                    }
                }
                self.note_wait = 6;
            }
        }
        // accompaniment
        match p.arp {
            1 if st.is_multiple_of(2) && (p.id == PieceId::Menu || round % 4 != 1) => {
                let pat = [0, 4, 9, 4, 7, 4, 9, 11][(st / 2) as usize % 8];
                let m = self.midi(self.degree + 7 + pat);
                self.pluck(m, if st == 0 { 0.3 } else { 0.2 }, if st.is_multiple_of(4) { -0.4 } else { 0.4 }, 0.5, p.glass, false);
            }
            2 if matches!(st, 0 | 6 | 12) => {
                let off = [7, 11, 9][(st / 6) as usize % 3] + if self.rng.chance(0.3) { 7 } else { 0 };
                let m = self.midi(self.degree + 14 + off); let pan = self.rng.range(-0.6, 0.6);
                self.pluck(m, 0.2, pan, 0.0, p.glass.max(0.6), false);
            }
            3 if st.is_multiple_of(2) => {
                let pat = [0, 4, 7, 9, 7, 4][(st / 2) as usize % 6];
                let m = self.midi(self.degree + 7 + pat);
                self.pluck(m, 0.18 + 0.06 * (1.0 - (st as f32 / p.bar as f32 - 0.5).abs() * 2.0), if st.is_multiple_of(4) { -0.35 } else { 0.35 }, 0.4, p.glass, false);
            }
            4 if st.is_multiple_of(2) => {
                let d = [0, 0, 1, 0, 4, 0, 1, 0][(st / 2) as usize % 8];
                let m = self.midi(self.degree.min(1) + d);
                self.pluck(m, (0.2 + 0.2 * intensity) * if st.is_multiple_of(8) { 1.3 } else { 1.0 }, 0.0, 0.8, 0.0, false);
            }
            5 if st < 8 => {
                let m = self.midi(self.degree + 14 + [0, 2, 4, 7, 9, 11, 14, 16][st as usize]);
                self.pluck(m, 0.14 + 0.012 * st as f32, st as f32 / 8.0 - 0.5, 0.0, 1.0, false);
            }
            _ => {}
        }
        match p.perc {
            1 => { if st % 4 == 2 && round % 4 != 3 { let pan = if st == 2 || st == 10 { -0.3 } else { 0.3 }; self.tick(0.1, 0.02, pan); }
                if st == 0 && bar.is_multiple_of(2) { self.thump(0.35, 120.0, 70.0); } }
            3 => {
                if matches!(st, 0 | 6 | 8) { self.thump(if st == 0 { 1.1 } else { 0.8 }, 130.0, 52.0); }
                if matches!(st, 4 | 12) { self.tick(0.55, 0.05, 0.0); }
                if st % 2 == 1 { self.tick(0.12, 0.012, if st % 4 == 1 { -0.5 } else { 0.5 }); }
            }
            _ => {}
        }
        // single high notes under the stars and in the deep
        if matches!(p.id, PieceId::Night | PieceId::Caves) && self.rng.chance(0.03) {
            let d = if p.id == PieceId::Caves { 7 } else { 28 } + [0, 1, 2, 4, 5, 7][self.rng.below(6) as usize];
            let m = self.midi(d); let pan = self.rng.bi(); self.pluck(m, 0.18, pan, 0.0, 0.8, false);
        }
        self.step += 1;
    }

    /// Play a musical event now, in the current key, over (and ducking) whatever is sounding.
    pub fn sting(&mut self, s: Sting) {
        if self.c.menu && s != Sting::Discovery { return; }
        let sr = self.sr;
        let root = if self.playing { self.root } else { 48.0 + self.c.prof.root };
        let note = |scale: usize, deg: i32| root + 12.0 * deg.div_euclid(7) as f32 + SCALES[scale][deg.rem_euclid(7) as usize];
        // (seconds, midi, velocity, instrument: 0 glass, 1 bowed, 2 flute, 3 low swell)
        let mut seq: [(f32, f32, f32, u8); 12] = [(0.0, 0.0, 0.0, 0); 12];
        let n = match s {
            Sting::Law => { let sc = if self.scale >= 3 { 3 } else { 1 }; for (i, (t, d)) in [(0.0, 4), (0.55, 2), (0.85, 4), (1.4, 7)].iter().enumerate() { seq[i] = (*t, note(sc, 7 + d), 0.95, 0); }
                seq[4] = (1.4, note(sc, 14), 0.5, 0); seq[5] = (0.0, note(sc, 0) - 12.0, 0.9, 3); seq[6] = (0.0, note(sc, 4) - 12.0, 0.6, 3); seq[7] = (1.4, note(sc, 7), 0.6, 1); 8 }
            Sting::Gift => { for (i, d) in [0, 2, 4, 7, 9, 11].iter().enumerate() { seq[i] = (0.1 * i as f32, note(0, 14 + d), 0.6 + 0.05 * i as f32, 0); }
                seq[6] = (0.9, note(0, 20), 0.85, 0); seq[7] = (1.2, note(0, 19), 0.8, 0); seq[8] = (1.5, note(0, 18), 0.9, 0); seq[9] = (0.0, note(0, 0), 0.8, 3); seq[10] = (0.6, note(0, 4), 0.6, 3); seq[11] = (1.5, note(0, 11), 0.5, 2); 12 }
            Sting::Death => { for (i, (t, d)) in [(0.0, 7), (0.7, 6), (1.4, 4), (2.1, 3), (3.0, 0)].iter().enumerate() { seq[i] = (*t, note(4, 7 + d), 0.9, 1); }
                seq[5] = (0.0, note(4, 0) - 12.0, 0.9, 3); seq[6] = (3.0, note(4, 2), 0.5, 3); seq[7] = (3.0, note(4, 7), 0.4, 0); 8 }
            Sting::Sleep => { for (i, (t, d)) in [(0.0, 4), (0.8, 2), (1.7, 0)].iter().enumerate() { seq[i] = (*t, note(1, 14 + d), 0.6, 0); }
                seq[3] = (0.0, note(1, 0), 0.7, 3); seq[4] = (0.0, note(1, 4), 0.5, 3); seq[5] = (1.7, note(1, 9), 0.4, 3); 6 }
            Sting::Wake => { for (i, d) in [0, 2, 4, 7].iter().enumerate() { seq[i] = (0.28 * i as f32, note(0, 14 + d), 0.6, 2); } seq[4] = (0.0, note(0, 0), 0.5, 3); seq[5] = (0.84, note(0, 18), 0.4, 0); 6 }
            Sting::Discovery => { for (i, d) in [0, 4, 7, 9].iter().enumerate() { seq[i] = (0.09 * i as f32, note(0, 14 + d), 0.6, 0); } seq[4] = (0.0, note(0, 0), 0.5, 3); seq[5] = (0.36, note(0, 18), 0.45, 2); 6 }
        };
        for i in 0..n { self.stings[i] = ((seq[i].0 * sr) as i32, seq[i].1, seq[i].2, seq[i].3); }
        self.sting_n = n;
        self.duck = 1.0;
    }
    fn run_stings(&mut self, n: usize) {
        if self.sting_n == 0 { return; }
        let mut left = 0;
        for i in 0..self.sting_n {
            let (d, m, v, inst) = self.stings[i];
            if d < 0 { continue; }
            if d < n as i32 {
                self.stings[i].0 = -1;
                match inst {
                    0 => self.pluck(m, v * 0.95, 0.0, 0.0, 0.85, true),
                    1 => self.hold(m, v * 0.9, 0.0, 0.12, 0.6, 0.0, 0.6, 0.1, 0.85, 0.005, true),
                    2 => self.hold(m, v * 0.85, 0.1, 0.06, 0.5, 0.0, 0.7, 0.12, 0.2, 0.004, true),
                    _ => self.hold(m, v * 0.8, 0.0, 0.5, 2.5, 0.0, 2.2, 0.15, 0.0, 0.001, true),
                }
            } else { self.stings[i].0 = d - n as i32; left += 1; }
        }
        if left == 0 { self.sting_n = 0; }
    }

    /// Adds one block of music to the dry (`l`, `r`) and reverb (`sl`, `sr`) buses.
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], sl: &mut [f32], sr_: &mut [f32]) {
        let n = l.len(); let sr = self.sr; let dt = n as f32 / sr;
        let a = 1.0 - (-dt / 1.2).exp();
        { let (c, t) = (&mut self.c, &self.tgt);
          c.night += (t.night - c.night) * a; c.tension += (t.tension - c.tension) * a; c.cave += (t.cave - c.cave) * a; c.underwater += (t.underwater - c.underwater) * a;
          c.strange += (t.strange - c.strange) * a; c.strain += (t.strain - c.strain) * a; c.mood += (t.mood - c.mood) * a;
          c.time = t.time; c.menu = t.menu; c.prof = t.prof; }
        let c = self.c;
        let p = piece(self.cur);
        self.bpm = if p.id == PieceId::Menu { p.bpm } else { (p.bpm + c.prof.tempo * 0.5 + c.mood * 4.0 + if p.id == PieceId::Danger { (c.tension - 0.5) * 28.0 } else { 0.0 }).clamp(38.0, 132.0) };
        self.until_step -= n as f32;
        while self.until_step <= 0.0 { self.do_step(); self.until_step += 60.0 / self.bpm / 4.0 * sr * if p.bar == 12 { 4.0 / 3.0 } else { 1.0 }; }
        self.run_stings(n);
        self.duck = (self.duck - dt / 4.5).max(0.0);
        let lvl = 1.0 - 0.6 * smoothstep(0.0, 0.5, self.duck);

        // heartbeat under danger
        let hg = if self.playing && p.perc == 2 { smoothstep(0.25, 0.65, c.tension) } else { 0.0 };
        self.heart_g += (hg - self.heart_g) * a;
        if self.heart_g > 0.02 {
            let period = 1.15 - 0.45 * c.tension;
            let before = self.heart_t; self.heart_t += dt;
            if self.heart_t >= period { self.heart_t -= period; let g = self.heart_g * 0.55; self.thump(g, 105.0, 52.0); }
            else if before < period * 0.26 && self.heart_t >= period * 0.26 { let g = self.heart_g * 0.4; self.thump(g, 92.0, 52.0); }
        }
        for t in self.thumps.iter_mut() {
            if !t.on { continue; }
            let k = (-1.0 / (0.09 * sr)).exp(); let wk = (-1.0 / (0.05 * sr)).exp();
            for i in 0..n { let s = fsin(t.ph) * t.env * t.g * lvl * (1.0 - t.env).min(0.08) * 12.5; t.ph += t.w; t.w = t.wmin + (t.w - t.wmin) * wk; t.env *= k; l[i] += s; r[i] += s; }
            t.ph -= t.ph.floor();
            if t.env < 1e-3 { t.on = false; }
        }
        for t in self.ticks.iter_mut() {
            if t.env < 1e-3 { continue; }
            let (gl, gr) = (t.g * lvl * (1.0 - 0.6 * t.pan), t.g * lvl * (1.0 + 0.6 * t.pan));
            for i in 0..n { let x = self.rng.white(); t.hp += 0.35 * (x - t.hp); let s = (x - t.hp) * t.env * (1.0 - t.env).min(0.1) * 10.0; t.env *= t.k; l[i] += s * gl; r[i] += s * gr; sl[i] += s * gl * 0.15; sr_[i] += s * gr * 0.15; }
        }

        // sustained voices
        for p in self.pads.iter_mut() {
            if !p.on { continue; }
            if p.gate_left >= 0 { p.gate_left -= n as i32; if p.gate_left < 0 { p.gate = false; p.gate_left = -1; if p.chord { p.gate = true; } } }
            p.vph += p.vw * n as f32; p.vph -= p.vph.floor();
            let w = p.w * (1.0 + p.vd * fsin(p.vph));
            let (wa, wb, wc) = (w, w * 1.0031, w * 2.0015);
            let coef = if p.gate { p.att } else { p.rel };
            let tgt = if p.gate { 1.0 } else { 0.0 };
            let g = p.gain * if p.sting { 1.0 } else { lvl }; let br = p.bright; let fb = p.fb * 0.16; let send = p.send;
            // the envelope moves slowly: one step per block, ramped
            let e0 = p.env * g;
            p.env += (tgt - p.env) * (1.0 - (1.0 - coef).powi(n as i32));
            let de = (p.env * g - e0) / n as f32;
            let (gl, gr) = (p.gl, p.gr);
            if p.td > 0.0 || fb > 0.0 {
                for i in 0..n {
                    let mut e = e0 + de * i as f32;
                    if p.td > 0.0 { p.tph += p.tw; if p.tph >= 1.0 { p.tph -= 1.0; } e *= 1.0 - p.td * (0.5 + 0.5 * fsin(p.tph)); }
                    let sa = fsin(p.pa + fb * p.last); p.last = sa;
                    let sb = fsin(p.pb);
                    p.pa += wa; p.pb += wb;
                    let xl = (sa * 0.75 + sb * 0.25) * e * gl; let xr = (sa * 0.25 + sb * 0.75) * e * gr;
                    l[i] += xl; r[i] += xr; sl[i] += xl * send; sr_[i] += xr * send;
                }
            } else if n.is_multiple_of(2) {
                // chord tones are slow, low sines: computed at half rate and joined with straight lines
                let (mut pa, mut pb, mut pc) = (p.pa, p.pb, p.pc);
                let (mut hl, mut hr) = (p.hl, p.hr);
                for i in (0..n).step_by(2) {
                    let e = e0 + de * (i + 1) as f32;
                    let sa = fsin(pa); let sb = fsin(pb); let sc = fsin(pc) * br;
                    pa += wa * 2.0; pb += wb * 2.0; pc += wc * 2.0;
                    let xl = (sa * 0.75 + sb * 0.25 + sc) * e * gl; let xr = (sa * 0.25 + sb * 0.75 + sc) * e * gr;
                    let (ml, mr) = (0.5 * (hl + xl), 0.5 * (hr + xr));
                    l[i] += ml; r[i] += mr; sl[i] += ml * send; sr_[i] += mr * send;
                    l[i + 1] += xl; r[i + 1] += xr; sl[i + 1] += xl * send; sr_[i + 1] += xr * send;
                    hl = xl; hr = xr;
                }
                p.pa = pa; p.pb = pb; p.pc = pc; p.hl = hl; p.hr = hr;
            } else {
                let (mut pa, mut pb, mut pc) = (p.pa, p.pb, p.pc);
                for i in 0..n {
                    let e = e0 + de * i as f32;
                    let sa = fsin(pa); let sb = fsin(pb); let sc = fsin(pc) * br;
                    pa += wa; pb += wb; pc += wc;
                    let xl = (sa * 0.75 + sb * 0.25 + sc) * e * gl; let xr = (sa * 0.25 + sb * 0.75 + sc) * e * gr;
                    l[i] += xl; r[i] += xr; sl[i] += xl * send; sr_[i] += xr * send;
                }
                p.pa = pa; p.pb = pb; p.pc = pc;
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
            let g = if p.sting { 1.0 } else { lvl };
            for i in i0..n {
                if p.rising { p.env += p.att; if p.env >= 1.0 { p.env = 1.0; p.rising = false; } } else { p.env *= p.k; }
                let s = (fsin(p.ph + p.idx * fsin(p.mph)) + p.g2 * fsin(p.ph2)) * p.env * g;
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
    #[test] fn motifs_fit_their_bars() {
        for id in PIECES { let p = piece(id); assert_eq!(p.id, id); for &(b, s, d, len) in p.motif.iter() { assert!((b as usize) < p.chords.len() && s as u32 + len as u32 <= p.bar && (-7..=14).contains(&d) && len > 0, "{id:?}"); } assert!(p.motif.len() >= 8, "{id:?} needs a tune"); }
    }
    #[test] fn every_piece_has_its_own_tune() {
        let mut seen = std::collections::HashSet::new();
        for id in PIECES { let p = piece(id); let key: Vec<(u8, u8, i8)> = p.motif.iter().take(6).map(|n| (n.0, n.1, n.2)).collect(); assert!(seen.insert(key), "{id:?} repeats a motif"); }
    }
    #[test] fn chord_tones() { let mut m = Music::new(48_000.0, 1); m.degree = 3; for d in 10..24 { let t = m.chord_tone(d); assert!((t - d).abs() <= 1); assert!([0, 2, 4].contains(&(t - 3).rem_euclid(7))); } }
    #[test] fn the_world_picks_the_piece() {
        let mut m = Music::new(48_000.0, 1);
        let mut at = |f: &dyn Fn(&mut MusicCtl), cue: Cue| { let mut c = MusicCtl::default(); f(&mut c); m.tgt = c; m.c = c; m.cue = cue; m.cur = PieceId::Day; m.want() };
        assert_eq!(at(&|c| c.menu = true, Cue::Auto), PieceId::Menu);
        assert_eq!(at(&|c| c.time = 0.0, Cue::Auto), PieceId::Dawn);
        assert_eq!(at(&|c| c.time = 0.25, Cue::Auto), PieceId::Day);
        assert_eq!(at(&|c| c.time = 0.48, Cue::Auto), PieceId::Dusk);
        assert_eq!(at(&|c| { c.time = 0.75; c.night = 1.0; }, Cue::Auto), PieceId::Night);
        assert_eq!(at(&|c| c.cave = 1.0, Cue::Auto), PieceId::Caves);
        assert_eq!(at(&|c| c.prof = crate::biome::profile("snowfell"), Cue::Auto), PieceId::Snow);
        assert_eq!(at(&|c| c.prof = crate::biome::profile("shore"), Cue::Auto), PieceId::Sea);
        assert_eq!(at(&|c| c.tension = 0.8, Cue::Auto), PieceId::Danger);
        assert_eq!(at(&|c| c.tension = 0.8, Cue::Boss), PieceId::Boss);
        assert_eq!(at(&|_| {}, Cue::Wonder), PieceId::Wonder);
        assert_eq!(at(&|_| {}, Cue::Grief), PieceId::Grief);
    }
    #[test] fn the_valley_tune_bends_with_the_world() {
        let mut m = Music::new(48_000.0, 4); m.cur = PieceId::Day;
        m.prepare_quote(); assert_eq!(m.quote, LEIT);
        m.c.strange = 0.5; m.prepare_quote(); let wrong = m.quote.iter().zip(LEIT.iter()).filter(|(a, b)| a.1 != b.1).count(); assert!((1..=3).contains(&wrong), "{wrong}");
        m.c.strange = 1.0; m.prepare_quote(); assert!(m.quote.iter().zip(LEIT.iter()).filter(|(a, b)| a.1 != b.1).count() >= 4);
        assert!(m.quote.iter().zip(LEIT.iter()).all(|(a, b)| a.0 == b.0 && a.2 == b.2), "the rhythm stays, so it is still recognisable");
    }
}
