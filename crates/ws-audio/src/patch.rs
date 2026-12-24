//! One-shot sounds are `Patch`es: up to eight layers of an oscillator or noise, a filter and an envelope.
//! A layer can repeat (grains, syllables, chirps); repeats draw their timing and pitch from a counter hash,
//! so the layers of one voice stay in step with each other.
use crate::dsp::*;

pub const MAXL: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Bus { World, Voice, Ui }
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Wave { Sine, Tri, Saw, Pulse, Noise }
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Filt { Off, Lp, Bp, Hp }

#[derive(Clone, Copy, Debug)]
pub struct Layer {
    pub wave: Wave, pub gain: f32,
    /// Pitch runs from `f0` towards `f1` with time constant `glide` (0 = stay on `f0`), then bends by `bend` octaves per second after `bend_at`.
    pub f0: f32, pub f1: f32, pub glide: f32, pub bend_at: f32, pub bend: f32,
    pub fm_ratio: f32, pub fm_index: f32, pub fm_decay: f32,
    pub vib_rate: f32, pub vib_depth: f32, pub trem_rate: f32, pub trem_depth: f32,
    /// Seconds. `decay` is a time constant: the layer is silent after about seven of them.
    pub delay: f32, pub attack: f32, pub hold: f32, pub decay: f32,
    pub filt: Filt, pub cut0: f32, pub cut1: f32, pub cut_glide: f32, pub q: f32,
    pub reps: u8, pub every: f32, pub every_jit: f32, pub rep_gain: f32, pub rep_pitch: f32, pub pitch_jit: f32, pub cut_jit: f32, pub gain_jit: f32,
}
impl Layer {
    pub const fn base() -> Layer {
        Layer { wave: Wave::Sine, gain: 0.0, f0: 440.0, f1: 440.0, glide: 0.0, bend_at: 0.0, bend: 0.0, fm_ratio: 1.0, fm_index: 0.0, fm_decay: 0.0, vib_rate: 0.0, vib_depth: 0.0, trem_rate: 0.0, trem_depth: 0.0,
            delay: 0.0, attack: 0.002, hold: 0.0, decay: 0.1, filt: Filt::Off, cut0: 1000.0, cut1: 1000.0, cut_glide: 0.0, q: 0.7,
            reps: 1, every: 0.1, every_jit: 0.0, rep_gain: 1.0, rep_pitch: 1.0, pitch_jit: 0.0, cut_jit: 0.0, gain_jit: 0.0 }
    }
    pub fn osc(wave: Wave, f: f32, decay: f32, gain: f32) -> Layer { Layer { wave, f0: f, f1: f, decay, gain, ..Layer::base() } }
    pub fn tone(f: f32, decay: f32, gain: f32) -> Layer { Layer::osc(Wave::Sine, f, decay, gain) }
    pub fn noise(filt: Filt, cut: f32, q: f32, decay: f32, gain: f32) -> Layer { Layer { wave: Wave::Noise, filt, cut0: cut, cut1: cut, q, decay, gain, attack: 0.0015, ..Layer::base() } }
    pub fn to(mut self, f1: f32, glide: f32) -> Layer { self.f1 = f1; self.glide = glide; self }
    pub fn bend(mut self, at: f32, oct_per_s: f32) -> Layer { self.bend_at = at; self.bend = oct_per_s; self }
    pub fn fm(mut self, ratio: f32, index: f32, decay: f32) -> Layer { self.fm_ratio = ratio; self.fm_index = index; self.fm_decay = decay; self }
    pub fn vib(mut self, rate: f32, depth: f32) -> Layer { self.vib_rate = rate; self.vib_depth = depth; self }
    pub fn trem(mut self, rate: f32, depth: f32) -> Layer { self.trem_rate = rate; self.trem_depth = depth; self }
    pub fn at(mut self, delay: f32) -> Layer { self.delay = delay; self }
    pub fn a(mut self, attack: f32) -> Layer { self.attack = attack; self }
    pub fn env(mut self, attack: f32, hold: f32, decay: f32) -> Layer { self.attack = attack; self.hold = hold; self.decay = decay; self }
    pub fn filt(mut self, f: Filt, cut: f32, q: f32) -> Layer { self.filt = f; self.cut0 = cut; self.cut1 = cut; self.q = q; self }
    pub fn sweep(mut self, cut1: f32, glide: f32) -> Layer { self.cut1 = cut1; self.cut_glide = glide; self }
    pub fn reps(mut self, n: u8, every: f32, jit: f32) -> Layer { self.reps = n.max(1); self.every = every; self.every_jit = jit; self }
    pub fn rg(mut self, g: f32) -> Layer { self.rep_gain = g; self }
    pub fn rp(mut self, p: f32) -> Layer { self.rep_pitch = p; self }
    pub fn pj(mut self, j: f32) -> Layer { self.pitch_jit = j; self }
    pub fn cj(mut self, j: f32) -> Layer { self.cut_jit = j; self }
    pub fn gj(mut self, j: f32) -> Layer { self.gain_jit = j; self }
    fn freq_at(&self, t: f32) -> f32 {
        let mut f = if self.glide > 0.0 { self.f1 + (self.f0 - self.f1) * (-t / self.glide).exp() } else { self.f0 };
        if self.bend != 0.0 && t > self.bend_at { f *= (self.bend * (t - self.bend_at)).exp2(); }
        f
    }
    fn len(&self) -> f32 { self.delay + (self.reps as f32 - 1.0) * self.every * (1.0 + self.every_jit) + self.attack + self.hold + self.decay * 8.2 }
}

#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub layers: [Layer; MAXL], pub n: u8, pub gain: f32,
    /// Metres at which the sound has faded to nothing.
    pub radius: f32, pub bus: Bus, pub prio: u8,
    /// Extra reverb send 0..1 on top of what the place gives.
    pub send: f32,
}
impl Patch {
    pub fn new(bus: Bus, prio: u8, gain: f32) -> Patch { Patch { layers: [Layer::base(); MAXL], n: 0, gain, radius: 32.0, bus, prio, send: 0.0 } }
    pub fn add(&mut self, l: Layer) -> &mut Patch { if (self.n as usize) < MAXL && l.gain > 0.0 { self.layers[self.n as usize] = l; self.n += 1; } self }
    pub fn radius(&mut self, r: f32) -> &mut Patch { self.radius = r; self }
    pub fn send(&mut self, s: f32) -> &mut Patch { self.send = s; self }
    /// Shift everything: oscillators fully, filters by the square root so the body keeps its size.
    pub fn pitch(&mut self, m: f32) {
        if (m - 1.0).abs() < 1e-4 { return; }
        let m = m.clamp(0.2, 5.0); let c = m.sqrt();
        for l in &mut self.layers[..self.n as usize] {
            l.f0 *= m; l.f1 *= m;
            if l.wave == Wave::Noise { l.cut0 *= m; l.cut1 *= m; } else { l.cut0 *= c; l.cut1 *= c; }
        }
    }
    /// Rough peak of the summed layers at the onset, used to level patches built from parts.
    pub fn est_peak(&self) -> f32 {
        self.layers[..self.n as usize].iter().filter(|l| l.delay < 0.03).map(|l| l.gain * match (l.wave, l.filt) { (Wave::Noise, Filt::Bp) => (0.5 / l.q).clamp(0.3, 1.0), (Wave::Noise, Filt::Hp) => 1.5, (Wave::Noise, _) => 0.3, (_, Filt::Off) => 1.0, _ => 0.6 }).sum()
    }
    /// Upper bound of the audible length in seconds.
    pub fn dur(&self) -> f32 { self.layers[..self.n as usize].iter().map(|l| l.len()).fold(0.0, f32::max) }
}

const WAIT: u8 = 0; const ATT: u8 = 1; const HOLD: u8 = 2; const DEC: u8 = 3; const IDLE: u8 = 4; const DONE: u8 = 5;

#[derive(Clone, Copy, Default)]
struct LayerSt { stage: u8, rep: u8, next_in: i32, hold_left: i32, t: f32, env: f32, att_inc: f32, kd: f32, ph: f32, mph: f32, vph: f32, tph: f32, w: f32, mul_f: f32, mul_g: f32, mul_c: f32, cut: f32, svf: Svf }

/// A playing patch. Spatial state lives here too; the engine fills it in.
#[derive(Clone, Copy)]
pub struct Voice {
    pub active: bool, pub patch: Patch, st: [LayerSt; MAXL], seed: u32, rng: Xs,
    pub pos: Option<[f32; 3]>, pub gain: f32, pub gl: f32, pub gr: f32, pub lp_l: f32, pub lp_r: f32, pub send: f32,
    pub age: u32, pub max_age: u32, pub killing: bool, pub fresh: bool,
    /// 0 open air .. 1 behind solid walls.
    pub occ: f32,
    /// Sounds of one family share a tag so they can be thinned out.
    pub tag: u16, pub peak: f32,
}
impl Voice {
    pub fn idle() -> Voice {
        Voice { active: false, patch: Patch::new(Bus::World, 0, 0.0), st: [LayerSt::default(); MAXL], seed: 0, rng: Xs::new(1), pos: None, gain: 0.0, gl: 0.0, gr: 0.0, lp_l: 0.0, lp_r: 0.0, send: 0.0, age: 0, max_age: 0, killing: false, fresh: false, occ: 0.0, tag: 0, peak: 0.0 }
    }
    pub fn start(&mut self, patch: &Patch, pos: Option<[f32; 3]>, gain: f32, seed: u32, sr: f32, occ: f32, tag: u16) {
        self.occ = occ.clamp(0.0, 1.0); self.tag = tag; self.peak = 0.0;
        self.active = true; self.patch = *patch; self.seed = seed; self.rng = Xs::new(seed); self.pos = pos; self.gain = gain;
        self.gl = 0.0; self.gr = 0.0; self.lp_l = 0.0; self.lp_r = 0.0; self.send = 0.0; self.age = 0; self.max_age = ((patch.dur() + 0.5) * sr) as u32; self.killing = false; self.fresh = true;
        for i in 0..MAXL {
            self.st[i] = LayerSt::default();
            if i < patch.n as usize { self.st[i].next_in = (patch.layers[i].delay * sr) as i32; self.st[i].stage = WAIT; } else { self.st[i].stage = DONE; }
        }
    }
    /// Mono output of one block, before gain and panning. Returns false once every layer has finished.
    pub fn render(&mut self, sr: f32, out: &mut [f32]) -> bool {
        let n = out.len();
        out.fill(0.0);
        let dt = 1.0 / sr;
        let mut alive = false;
        let mut tmp = [0f32; BLOCK];
        for li in 0..self.patch.n as usize {
            let l = &self.patch.layers[li];
            let s = &mut self.st[li];
            if s.stage == DONE { continue; }
            if s.next_in >= 0 {
                if (s.next_in as usize) < n {
                    let k = if s.stage == WAIT { 0 } else { s.rep as u32 + 1 };
                    s.rep = k as u8; s.t = 0.0;
                    s.att_inc = 1.0 / (l.attack.max(0.0004) * sr);
                    s.hold_left = (l.hold * sr) as i32;
                    s.kd = (-1.0 / (l.decay.max(0.0005) * sr)).exp();
                    s.mul_f = l.rep_pitch.powi(k as i32) * (1.0 + l.pitch_jit * hbi(self.seed, k, 1));
                    s.mul_g = l.rep_gain.powi(k as i32) * (1.0 - l.gain_jit * h01(self.seed, k, 10 + li as u32));
                    s.mul_c = 1.0 + l.cut_jit * hbi(self.seed, k, 20 + li as u32);
                    s.w = (l.freq_at(0.0) * s.mul_f * dt).clamp(1e-5, 0.45);
                    s.stage = ATT;
                    s.next_in = if k + 1 < l.reps as u32 { ((l.every * (1.0 + l.every_jit * hbi(self.seed, k, 3))).max(0.004) * sr) as i32 } else { -1 };
                } else { s.next_in -= n as i32; }
            }
            if s.stage == WAIT { alive = true; continue; }
            if s.stage == IDLE { if s.next_in < 0 { s.stage = DONE; } else { alive = true; } continue; }
            alive = true;
            let t1 = s.t + n as f32 * dt;
            let tmp = &mut tmp[..n];
            if l.wave == Wave::Noise {
                for x in tmp.iter_mut() { *x = self.rng.white(); }
            } else {
                let mut f = l.freq_at(t1);
                if l.vib_depth > 0.0 { s.vph += l.vib_rate * n as f32 * dt; s.vph -= s.vph.floor(); f *= 1.0 + l.vib_depth * fsin(s.vph); }
                let w1 = (f * s.mul_f * dt).clamp(1e-5, 0.45);
                let dw = (w1 - s.w) / n as f32;
                let mut w = s.w; let mut ph = s.ph;
                match l.wave {
                    Wave::Sine if l.fm_index > 0.0 => {
                        let idx = l.fm_index * if l.fm_decay > 0.0 { (-s.t / l.fm_decay).exp() } else { 1.0 } * (1.0 / std::f32::consts::TAU);
                        let mut mph = s.mph;
                        for x in tmp.iter_mut() { *x = fsin(ph + idx * fsin(mph)); w += dw; ph += w; mph += w * l.fm_ratio; }
                        s.mph = mph - mph.floor();
                    }
                    Wave::Sine => for x in tmp.iter_mut() { *x = fsin(ph); w += dw; ph += w; },
                    Wave::Tri => for x in tmp.iter_mut() { let p = ph - ph.floor(); *x = 1.0 - 4.0 * (p - 0.5).abs(); w += dw; ph += w; },
                    Wave::Saw => for x in tmp.iter_mut() { let p = ph - ph.floor(); *x = saw(p, w); w += dw; ph += w; },
                    _ => for x in tmp.iter_mut() { let p = ph - ph.floor(); *x = pulse(p, w); w += dw; ph += w; },
                }
                s.ph = ph - ph.floor(); s.w = w1;
            }
            if l.filt != Filt::Off {
                let cut = if l.cut_glide > 0.0 { l.cut1 + (l.cut0 - l.cut1) * (-s.t / l.cut_glide).exp() } else { l.cut0 };
                let cut = (cut * s.mul_c).clamp(25.0, 0.45 * sr);
                if cut != s.cut { s.cut = cut; s.svf.set(cut, l.q, sr); }
                match l.filt {
                    Filt::Lp => for x in tmp.iter_mut() { *x = s.svf.lp(*x); },
                    Filt::Bp => for x in tmp.iter_mut() { *x = s.svf.bp(*x); },
                    _ => for x in tmp.iter_mut() { *x = s.svf.hp(*x); },
                }
            }
            let g = l.gain * s.mul_g;
            let trem = l.trem_depth > 0.0; let tw = l.trem_rate * dt;
            if s.stage == DEC && !trem {
                // most of a sound's life is plain decay: no branches per sample
                let mut e = s.env * g; let kd = s.kd;
                for i in 0..n { e *= kd; out[i] += tmp[i] * e; }
                s.env *= kd.powi(n as i32);
                if s.env < 2.5e-4 { s.env = 0.0; s.stage = IDLE; }
                s.t = t1;
                continue;
            }
            for i in 0..n {
                match s.stage {
                    ATT => { s.env += s.att_inc; if s.env >= 1.0 { s.env = 1.0; s.stage = if s.hold_left > 0 { HOLD } else { DEC }; } }
                    HOLD => { s.hold_left -= 1; if s.hold_left <= 0 { s.stage = DEC; } }
                    DEC => { s.env *= s.kd; if s.env < 2.5e-4 { s.env = 0.0; s.stage = IDLE; } }
                    _ => {}
                }
                let mut a = s.env * g;
                if trem { s.tph += tw; if s.tph >= 1.0 { s.tph -= 1.0; } a *= 1.0 - l.trem_depth * (0.5 + 0.5 * fsin(s.tph)); }
                out[i] += tmp[i] * a;
            }
            s.t = t1;
        }
        self.age = self.age.saturating_add(n as u32);
        alive
    }
}
