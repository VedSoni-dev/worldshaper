//! Continuous beds driven by the scene: wind, surf, rain, running water, cave air and drips, crickets, frogs, birds.
//! Everything is generated per block from a handful of filters and sine blips; nothing is sampled.
use crate::{biome::BiomeProfile, dsp::*};

const WIND_G: f32 = 0.5; const RUSTLE_G: f32 = 0.22; const WHISTLE_G: f32 = 0.11; const SURF_G: f32 = 0.34;
const RAIN_HISS: f32 = 0.15; const RAIN_PAT: f32 = 1.4; const RAIN_LOW: f32 = 0.5;
const BROOK_G: f32 = 0.32; const BUBBLE_G: f32 = 0.07;
const CAVE_DRONE: f32 = 0.02; const CAVE_RUMBLE: f32 = 0.1; const CAVE_MOAN: f32 = 0.22; const DRIP_G: f32 = 0.09;
const CRICKET_G: f32 = 0.045; const KATYDID_G: f32 = 0.05; const FROG_G: f32 = 0.05; const BIRD_G: f32 = 0.085; const UNDERWATER_G: f32 = 0.9; const STRANGE_G: f32 = 0.02;

#[derive(Clone, Copy, Debug)]
pub struct AmbCtl { pub time: f32, pub rain: f32, pub wind: f32, pub water: f32, /** -1 left .. 1 right: where the nearest running water is */ pub water_pan: f32, pub cave: f32, pub night: f32, pub underwater: f32, pub strange: f32, pub strain: f32, /** 0 open sky .. 1 under a roof */ pub indoor: f32, /** 0 valley floor .. 1 high ridge */ pub height: f32, /** 0..1 snowfall instead of rain */ pub snow: f32, pub prof: BiomeProfile }
impl Default for AmbCtl { fn default() -> Self { AmbCtl { time: 0.2, rain: 0.0, wind: 0.2, water: 0.0, water_pan: 0.0, cave: 0.0, night: 0.0, underwater: 0.0, strange: 0.0, strain: 0.0, indoor: 0.0, height: 0.0, snow: 0.0, prof: BiomeProfile::default() } } }

/// How much the birds sing at a time of day (0 = sunrise, 0.5 = sunset): a dawn chorus, a quiet day, a short dusk burst.
pub fn bird_activity(time: f32, night: f32) -> f32 {
    let t = time.rem_euclid(1.0);
    let d0 = (t - 0.02).abs().min(1.02 - t);
    let dawn = (-(d0 / 0.055) * (d0 / 0.055)).exp();
    let day = 0.25 * smoothstep(0.02, 0.1, t) * (1.0 - smoothstep(0.4, 0.5, t));
    let dusk = 0.42 * (-((t - 0.47) / 0.03) * ((t - 0.47) / 0.03)).exp();
    dawn.max(day).max(dusk) * (1.0 - 0.85 * night.clamp(0.0, 1.0) * (1.0 - dawn))
}

/// A sine blip with a pitch slide and a clickless envelope. Birds, bubbles, drips and strange tones are all these.
#[derive(Clone, Copy, Default)]
struct Blip { on: bool, ph: f32, w: f32, wk: f32, p: f32, dp: f32, decay: bool, gl: f32, gr: f32, h2: f32 }
impl Blip {
    fn start(&mut self, f0: f32, f1: f32, dur: f32, gain: f32, pan: f32, decay: bool, sr: f32) {
        let nsamp = (dur * sr).max(8.0);
        let f0 = f0.clamp(20.0, sr * 0.4); let f1 = f1.clamp(20.0, sr * 0.4);
        *self = Blip { on: true, ph: 0.0, w: f0 / sr, wk: (f1 / f0).powf(1.0 / nsamp), p: 0.0, dp: 1.0 / nsamp, decay, gl: gain * (1.0 - 0.8 * pan).max(0.0).sqrt(), gr: gain * (1.0 + 0.8 * pan).max(0.0).sqrt(), h2: 0.0 };
    }
    #[inline] fn tick(&mut self) -> f32 {
        let e = if self.decay { let d = 1.0 - self.p; (self.p * 60.0).min(1.0) * d * d * d } else { 0.5 - 0.5 * fsin(self.p + 0.25) };
        let s = (fsin(self.ph) + self.h2 * fsin(self.ph * 2.0)) * e;
        self.ph += self.w; if self.ph >= 1.0 { self.ph -= 1.0; }
        self.w *= self.wk; self.p += self.dp;
        if self.p >= 1.0 { self.on = false; }
        s
    }
    fn add(&mut self, l: &mut [f32], r: &mut [f32], sl: &mut [f32], sr: &mut [f32], send: f32) {
        for i in 0..l.len() {
            if !self.on { break; }
            let s = self.tick();
            l[i] += s * self.gl; r[i] += s * self.gr; sl[i] += s * self.gl * send; sr[i] += s * self.gr * send;
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Bird { wait: f32, left: u8, idx: u8, gap: f32, style: u8, base: f32, pan: f32, gain: f32, blip: Blip }
#[derive(Clone, Copy, Default)]
struct Cricket { ph: f32, f: f32, t: f32, period: f32, rate: f32, pulses: f32, gl: f32, gr: f32, thresh: f32 }
#[derive(Clone, Copy, Default)]
struct Frog { wait: f32, left: f32, calls: u8, ph: f32, f: f32, am: f32, svf: Svf, gl: f32, gr: f32, env: f32 }

pub struct Ambience {
    sr: f32, rng: Xs, pub c: AmbCtl, pub tgt: AmbCtl,
    gust: f32, gust_tgt: f32, gust_wait: f32, slow: f32, warp: f32,
    wind: [Svf; 2], rustle: [Svf; 2], whistle: Svf,
    surf_p: f32, surf_period: f32, surf_lp: Svf, surf_hiss: [Svf; 2],
    rain_h: [Svf; 2], rain_p: [Svf; 2], rain_low: [f32; 2],
    brook: [Svf; 3], brook_f: [f32; 3], brook_t: [f32; 3], brook_wait: f32, bubbles: [Blip; 5],
    drone: [f32; 2], rumble: [f32; 2], moan: Svf, drips: [Blip; 3], drip_wait: f32,
    crickets: [Cricket; 4], katydid: Svf, kat_ph: f32, frogs: [Frog; 2],
    birds: [Bird; 4], pub duck: f32, duck_g: f32,
    uw: [f32; 2], odd: [Blip; 2], odd_wait: f32,
}

impl Ambience {
    pub fn new(sr: f32, seed: u32) -> Ambience {
        let mut rng = Xs::new(seed ^ 0xA3B1);
        let mut crickets = [Cricket::default(); 4];
        for (i, c) in crickets.iter_mut().enumerate() {
            let pan = [-0.7, 0.55, -0.15, 0.85][i]; let g = [1.0, 0.8, 0.55, 0.45][i];
            *c = Cricket { ph: 0.0, f: rng.range(4050.0, 4900.0), t: -rng.range(0.0, 2.0), period: rng.range(0.42, 0.72), rate: rng.range(25.0, 33.0), pulses: 3.0 + (i % 2) as f32,
                gl: g * (1.0f32 - 0.8 * pan).sqrt(), gr: g * (1.0f32 + 0.8 * pan).sqrt(), thresh: [0.03, 0.2, 0.4, 0.6][i] };
        }
        let mut birds = [Bird::default(); 4];
        for b in birds.iter_mut() { b.wait = rng.range(0.5, 6.0); b.pan = rng.bi(); b.gain = rng.range(0.25, 1.0); }
        let mut frogs = [Frog::default(); 2];
        for (i, f) in frogs.iter_mut().enumerate() { f.wait = rng.range(1.0, 6.0); let pan = if i == 0 { -0.5 } else { 0.6 }; f.gl = (1.0f32 - 0.8 * pan).sqrt(); f.gr = (1.0f32 + 0.8 * pan).sqrt(); f.svf = Svf::new(800.0, 4.0, sr); }
        Ambience {
            sr, rng, c: AmbCtl::default(), tgt: AmbCtl::default(), gust: 0.3, gust_tgt: 0.3, gust_wait: 1.0, slow: 0.0, warp: 0.0,
            wind: [Svf::new(400.0, 1.1, sr); 2], rustle: [Svf::new(4800.0, 0.6, sr); 2], whistle: Svf::new(1200.0, 14.0, sr),
            surf_p: 0.0, surf_period: 9.0, surf_lp: Svf::new(400.0, 0.7, sr), surf_hiss: [Svf::new(3000.0, 0.7, sr); 2],
            rain_h: [Svf::new(3000.0, 0.7, sr); 2], rain_p: [Svf::new(2600.0, 3.0, sr), Svf::new(3400.0, 3.0, sr)], rain_low: [0.0; 2],
            brook: [Svf::new(700.0, 3.0, sr); 3], brook_f: [700.0, 1500.0, 2600.0], brook_t: [700.0, 1500.0, 2600.0], brook_wait: 0.0, bubbles: [Blip::default(); 5],
            drone: [0.0; 2], rumble: [0.0; 2], moan: Svf::new(350.0, 10.0, sr), drips: [Blip::default(); 3], drip_wait: 2.0,
            crickets, katydid: Svf::new(6800.0, 4.0, sr), kat_ph: 0.0, frogs, birds, duck: 0.0, duck_g: 1.0, uw: [0.0; 2], odd: [Blip::default(); 2], odd_wait: 6.0,
        }
    }
    pub fn snap(&mut self) { self.c = self.tgt; }

    fn smooth(&mut self, n: usize) {
        let a = 1.0 - (-(n as f32) / (0.45 * self.sr)).exp();
        let (c, t) = (&mut self.c, &self.tgt);
        macro_rules! s { ($($f:ident),*) => { $( c.$f += (t.$f - c.$f) * a; )* } }
        s!(rain, wind, water, water_pan, cave, night, underwater, strange, strain, indoor, height, snow);
        macro_rules! sp { ($($f:ident),*) => { $( c.prof.$f += (t.prof.$f - c.prof.$f) * a; )* } }
        sp!(birds, insects, frogs, leaves, whistle, surf);
        c.time = t.time;
    }

    fn bird_note(&mut self, bi: usize) {
        let sr = self.sr; let strange = self.c.strange; let warp = 1.0 + self.warp;
        let b = &mut self.birds[bi]; let r = &mut self.rng;
        let i = b.idx as f32;
        let (f0, f1, dur, gap, h2) = match b.style {
            0 => { let f = b.base * if b.idx.is_multiple_of(2) { 1.0 } else { 0.78 }; (f, f * 0.97, 0.1, 0.07, 0.08) }
            1 => { let f = b.base * 0.988f32.powf(i); (f * 1.15, f * 0.85, 0.03, 0.022, 0.0) }
            2 => { let f = b.base * [1.0, 1.189, 1.335, 1.498, 0.891, 1.122][r.below(6) as usize]; (f, f * r.range(0.94, 1.07), r.range(0.16, 0.28), r.range(0.1, 0.16), 0.12) }
            3 => { let f = b.base * r.range(0.7, 1.4); (f, f * r.range(0.75, 1.3), r.range(0.05, 0.09), r.range(0.03, 0.05), 0.05) }
            4 => (b.base, b.base * 0.86, 0.32, 0.17, 0.2),
            _ => (b.base, b.base * 0.955, if b.left == 1 { 0.42 } else { 0.19 }, 0.13, 0.15),
        };
        let bendy = 1.0 + strange * 0.5 * r.bi();
        let soft = if b.style >= 4 { 0.7 } else { 1.0 };
        b.blip.start(f0 * warp, f1 * warp * bendy, dur, BIRD_G * b.gain * soft, b.pan, false, sr);
        b.blip.h2 = h2;
        b.gap = gap; b.idx += 1; b.left -= 1;
    }

    /// Adds one block to the world mix (`l`, `r`) and its reverb send (`sl`, `sr`).
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], sl: &mut [f32], sr_: &mut [f32]) {
        let n = l.len();
        let sr = self.sr; let dt = n as f32 / sr; let isr = 1.0 / sr;
        self.smooth(n);
        let c = self.c;
        let open = 1.0 - c.cave.max(0.75 * c.indoor); let dry = 1.0 - c.underwater;
        let out = (1.0 - 0.85 * c.cave.max(0.65 * c.indoor)) * dry;
        self.slow += dt * 0.07; self.slow -= self.slow.floor();
        self.warp = c.strain * 0.035 * fsin(self.slow * 4.3) + c.strange * 0.012 * fsin(self.slow * 2.3);
        let warp = 1.0 + self.warp;
        self.gust_wait -= dt;
        if self.gust_wait <= 0.0 { let x = self.rng.f(); self.gust_tgt = x * x.sqrt(); self.gust_wait = self.rng.range(1.2, 4.5); }
        self.gust += (self.gust_tgt - self.gust) * (1.0 - (-dt / 1.1).exp());
        let g = self.gust;

        let mut nl = [0f32; BLOCK]; let mut nr = [0f32; BLOCK];
        for i in 0..n { nl[i] = self.rng.white(); nr[i] = self.rng.white(); }

        // --- air and wind
        let wind_eff = (0.1 + 0.9 * c.wind) * out * (1.0 + 0.9 * c.height) * (1.0 - 0.3 * c.night);
        if wind_eff > 1e-4 {
            let fc = 250.0 + 520.0 * g + 220.0 * c.wind;
            self.wind[0].set(fc, 1.1, sr); self.wind[1].set(fc * 1.13, 1.1, sr);
            let wg = WIND_G * wind_eff * (0.35 + 0.65 * g);
            let rg = RUSTLE_G * c.prof.leaves * c.wind.max(0.08) * open * dry * (0.15 + 0.85 * g * g);
            for i in 0..n {
                let a = self.wind[0].bp(nl[i]) * wg; let b = self.wind[1].bp(nr[i]) * wg;
                let ra = self.rustle[0].bp(nr[i]) * rg; let rb = self.rustle[1].bp(nl[i]) * rg;
                l[i] += a + 0.3 * b + ra; r[i] += b + 0.3 * a + rb;
            }
        }
        let wh = WHISTLE_G * ((c.prof.whistle + 0.6 * c.height).min(1.2) * open * c.wind + c.cave * 0.35 * c.wind.max(0.3) + c.indoor * 0.25 * c.wind) * dry * g * g * g * (1.0 - 0.35 * c.night);
        if wh > 1e-4 {
            let fc = lerp(1250.0, 420.0, c.cave) * (1.0 + 0.22 * fsin(self.slow * 9.0) + 0.1 * g) * warp;
            self.whistle.set(fc, 14.0, sr);
            let pan = 0.5 + 0.3 * fsin(self.slow * 5.0);
            for i in 0..n { let s = self.whistle.bp(nl[i]) * wh; l[i] += s * (1.0 - pan); r[i] += s * pan; sl[i] += s * 0.3; sr_[i] += s * 0.3; }
        }

        // --- surf
        let surf = SURF_G * c.prof.surf * out;
        if surf > 1e-4 {
            self.surf_p += dt / self.surf_period;
            if self.surf_p >= 1.0 { self.surf_p -= 1.0; self.surf_period = self.rng.range(7.0, 11.0); }
            let p = self.surf_p;
            let swell = if p < 0.35 { let x = p / 0.35; x * x } else { (-(p - 0.35) / 0.2).exp() };
            let hiss = smoothstep(0.28, 0.36, p) * (-(p - 0.36).max(0.0) / 0.28).exp();
            self.surf_lp.set(220.0 + 1900.0 * swell, 0.7, sr);
            let (gs, gh) = (surf * (0.12 + 0.88 * swell), surf * 0.45 * hiss);
            let pan = 0.5 + 0.25 * fsin(self.slow * 3.0);
            for i in 0..n {
                let s = self.surf_lp.lp(nl[i] + nr[i]) * gs * 0.5;
                l[i] += s * (1.0 - pan) * 1.4 + self.surf_hiss[0].hp(nl[i]) * gh; r[i] += s * pan * 1.4 + self.surf_hiss[1].hp(nr[i]) * gh;
            }
        }

        // --- rain
        let rain = c.rain * (1.0 - 0.93 * c.cave) * (1.0 - 0.5 * c.indoor) * (1.0 - 0.7 * c.underwater);
        if rain > 1e-3 {
            // snow falls as a soft hush with almost no patter; a roof turns rain into a low drumming
            let gh = RAIN_HISS * rain.powf(1.2) * (1.0 - 0.6 * c.cave) * (1.0 - 0.45 * c.snow) * (1.0 - 0.5 * c.indoor);
            let p_drop = rain * 520.0 * isr * (1.0 - 0.92 * c.snow);
            let gp = RAIN_PAT * (0.5 + 0.5 * rain);
            let gl = RAIN_LOW * rain * rain * (1.0 + 2.5 * c.indoor) * (1.0 - c.snow); let a = lp_coef(420.0, sr);
            for i in 0..n {
                let dl = if self.rng.f() < p_drop { self.rng.range(0.3, 1.0) } else { 0.0 };
                let dr = if self.rng.f() < p_drop { self.rng.range(0.3, 1.0) } else { 0.0 };
                self.rain_low[0] += a * (nl[i] - self.rain_low[0]); self.rain_low[1] += a * (nr[i] - self.rain_low[1]);
                l[i] += self.rain_h[0].hp(nl[i]) * gh + self.rain_p[0].bp(dl) * gp + self.rain_low[0] * gl;
                r[i] += self.rain_h[1].hp(nr[i]) * gh + self.rain_p[1].bp(dr) * gp + self.rain_low[1] * gl;
            }
        }

        // --- running water and bubbles
        let water = c.water * (1.0 - 0.7 * c.underwater) * (1.0 - 0.2 * c.night);
        if water > 1e-3 {
            self.brook_wait -= dt;
            if self.brook_wait <= 0.0 {
                self.brook_wait = self.rng.range(0.08, 0.25);
                self.brook_t = [self.rng.range(480.0, 1100.0), self.rng.range(1100.0, 2100.0), self.rng.range(2100.0, 3600.0)];
            }
            for k in 0..3 { self.brook_f[k] += (self.brook_t[k] - self.brook_f[k]) * 0.06; self.brook[k].set(self.brook_f[k], 3.0, sr); }
            let (gl, gr) = (BROOK_G * water * (1.0 - 0.75 * c.water_pan), BROOK_G * water * (1.0 + 0.75 * c.water_pan));
            for i in 0..n {
                let a = self.brook[0].bp(nl[i]); let b = self.brook[1].bp(nl[i] + nr[i]) * 0.6; let d = self.brook[2].bp(nr[i]) * 0.8;
                l[i] += (a * 0.8 + b * 0.5 + d * 0.25) * gl; r[i] += (a * 0.25 + b * 0.5 + d * 0.8) * gr;
            }
        }
        let bub_rate = 16.0 * water + 4.0 * c.underwater;
        if bub_rate > 0.01 && self.rng.f() < bub_rate * dt {
            let deep = c.underwater > 0.5;
            if let Some(b) = self.bubbles.iter_mut().find(|b| !b.on) {
                let f = if deep { self.rng.range(180.0, 520.0) } else { self.rng.range(450.0, 1400.0) };
                b.start(f, f * self.rng.range(1.3, 1.9), self.rng.range(0.02, 0.06), BUBBLE_G * self.rng.range(0.3, 1.0) * (0.4 + 0.6 * water.max(c.underwater)), self.rng.bi(), false, sr);
            }
        }
        for b in self.bubbles.iter_mut() { if b.on { b.add(l, r, sl, sr_, 0.1); } }

        // --- cave
        if c.cave > 0.01 {
            let lfo = 0.7 + 0.3 * fsin(self.slow * 7.0);
            let gd = CAVE_DRONE * c.cave * lfo * dry; let gr = CAVE_RUMBLE * c.cave; let gm = CAVE_MOAN * c.cave * g * g;
            let (w0, w1) = (73.4 * isr * warp, 110.3 * isr * warp);
            let a = lp_coef(85.0, sr);
            self.moan.set((300.0 + 130.0 * fsin(self.slow * 11.0)) * warp, 10.0, sr);
            for i in 0..n {
                let d = (fsin(self.drone[0]) + 0.5 * fsin(self.drone[1])) * gd;
                self.drone[0] += w0; self.drone[1] += w1;
                self.rumble[0] += a * (nl[i] - self.rumble[0]); self.rumble[1] += a * (nr[i] - self.rumble[1]);
                let m = self.moan.bp(nr[i]) * gm;
                l[i] += d + self.rumble[0] * gr + m * 0.8; r[i] += d + self.rumble[1] * gr + m * 0.5;
                sl[i] += m * 0.5; sr_[i] += m * 0.5;
            }
            self.drone[0] -= self.drone[0].floor(); self.drone[1] -= self.drone[1].floor();
            self.drip_wait -= dt * c.cave;
            if self.drip_wait <= 0.0 && c.cave > 0.15 {
                self.drip_wait = self.rng.range(1.2, 6.5);
                if let Some(b) = self.drips.iter_mut().find(|b| !b.on) { let f = self.rng.range(900.0, 2600.0); b.start(f, f * 1.3, 0.13, DRIP_G * self.rng.range(0.35, 1.0) * dry, self.rng.bi(), true, sr); }
            }
        }
        for b in self.drips.iter_mut() { if b.on { b.add(l, r, sl, sr_, 0.9); } }

        // --- insects and frogs
        let wet = 1.0 - c.rain;
        let insects = c.night * wet * wet * open * open * dry * c.prof.insects;
        if insects > 0.01 {
            for k in self.crickets.iter_mut() {
                let lvl = CRICKET_G * smoothstep(k.thresh, k.thresh + 0.3, insects);
                if lvl < 1e-5 { continue; }
                let w = k.f * isr * warp; let on = k.pulses / k.rate;
                for i in 0..n {
                    k.t += isr;
                    if k.t >= k.period { k.t -= k.period; if self.rng.chance(0.05) { k.t = -self.rng.range(1.0, 5.0); } }
                    if k.t >= 0.0 && k.t < on {
                        let x = k.t * k.rate;
                        let e = 0.5 - 0.5 * fsin(x - x.floor() + 0.25);
                        let s = fsin(k.ph) * e * lvl;
                        k.ph += w; if k.ph >= 1.0 { k.ph -= 1.0; }
                        l[i] += s * k.gl; r[i] += s * k.gr;
                    }
                }
            }
            let gk = KATYDID_G * insects;
            let kw = 13.0 * isr;
            for i in 0..n { self.kat_ph += kw; if self.kat_ph >= 1.0 { self.kat_ph -= 1.0; } let s = self.katydid.bp(nr[i]) * gk * (0.55 + 0.45 * fsin(self.kat_ph)); l[i] += s * 0.7; r[i] += s; }
        }
        let frogs = c.prof.frogs * (0.25 + 0.75 * c.night) * open * open * dry * (1.0 + 0.5 * c.rain);
        if frogs > 0.02 {
            for f in self.frogs.iter_mut() {
                if f.left <= 0.0 {
                    f.wait -= dt * frogs;
                    if f.wait <= 0.0 {
                        if f.calls == 0 { f.calls = 1 + self.rng.below(3) as u8; f.f = self.rng.range(135.0, 195.0); f.svf.set(self.rng.range(650.0, 950.0), 4.0, sr); }
                        f.calls -= 1; f.left = self.rng.range(0.22, 0.38);
                        f.wait = if f.calls > 0 { 0.16 } else { self.rng.range(1.5, 7.0) };
                    }
                }
                if f.left > 0.0 || f.env > 1e-4 {
                    let w = f.f * isr * warp; let gf = FROG_G * frogs.min(1.0);
                    for i in 0..n {
                        let tgt = if f.left > 0.0 { 1.0 } else { 0.0 };
                        f.env += (tgt - f.env) * 0.003; f.left -= isr;
                        f.ph += w; if f.ph >= 1.0 { f.ph -= 1.0; } f.am += 23.0 * isr; if f.am >= 1.0 { f.am -= 1.0; }
                        let am = 0.5 - 0.5 * fsin(f.am + 0.25);
                        let s = f.svf.bp(saw(f.ph, w)) * am * am * f.env * gf;
                        l[i] += s * f.gl; r[i] += s * f.gr;
                    }
                }
            }
        }

        // --- birds
        self.duck = (self.duck - dt).max(0.0);
        self.duck_g += ((if self.duck > 0.0 { 0.0 } else { 1.0 }) - self.duck_g) * (1.0 - (-dt / 0.06).exp());
        let habitat = c.prof.birds * open * open * dry * (1.0 - 0.8 * c.rain);
        let act = bird_activity(c.time, c.night) * habitat;
        let owl = c.night * habitat * 0.12 * smoothstep(0.4, 0.8, c.prof.birds);
        for bi in 0..self.birds.len() {
            if self.birds[bi].blip.on {
                let dg = self.duck_g;
                let b = &mut self.birds[bi];
                for i in 0..n { if !b.blip.on { break; } let s = b.blip.tick() * dg; l[i] += s * b.blip.gl; r[i] += s * b.blip.gr; sl[i] += s * b.blip.gl * 0.25; sr_[i] += s * b.blip.gr * 0.25; }
            } else if self.birds[bi].left > 0 {
                self.birds[bi].gap -= dt;
                if self.birds[bi].gap <= 0.0 { self.bird_note(bi); }
            } else {
                let a = act.max(owl);
                self.birds[bi].wait -= dt * a;
                if self.birds[bi].wait <= 0.0 && a > 0.01 {
                    let night_bird = owl > act;
                    let rr = &mut self.rng; let b = &mut self.birds[bi];
                    b.wait = rr.range(1.0, 4.5);
                    if rr.chance(0.3) { b.pan = rr.bi(); b.gain = rr.range(0.2, 1.0); }
                    b.style = if night_bird { 5 } else { [0, 0, 1, 2, 2, 3, 3, 4][rr.below(8) as usize] };
                    let (lo, hi, n0, n1) = [(3600.0, 4600.0, 4, 8), (4800.0, 6200.0, 10, 18), (1900.0, 2700.0, 3, 5), (3000.0, 4500.0, 6, 11), (540.0, 680.0, 2, 3), (360.0, 430.0, 3, 3)][b.style as usize];
                    b.base = rr.range(lo, hi) * (1.0 + c.strange * 0.4 * rr.bi());
                    b.left = (n0 + rr.below(n1 - n0 + 1)) as u8; b.idx = 0; b.gap = 0.0;
                }
            }
        }

        // --- underwater bed and the wrong notes of a strange world
        if c.underwater > 0.01 {
            let a = lp_coef(170.0, sr); let gu = UNDERWATER_G * c.underwater;
            for i in 0..n { self.uw[0] += a * (nl[i] - self.uw[0]); self.uw[1] += a * (nr[i] - self.uw[1]); l[i] += self.uw[0] * gu; r[i] += self.uw[1] * gu; }
        }
        let odd = c.strange.max(c.strain * 0.8);
        if odd > 0.3 {
            self.odd_wait -= dt * odd;
            if self.odd_wait <= 0.0 {
                self.odd_wait = self.rng.range(4.0, 14.0);
                if let Some(b) = self.odd.iter_mut().find(|b| !b.on) { let f = self.rng.range(480.0, 1500.0); b.start(f, f * self.rng.range(0.93, 1.07), self.rng.range(1.8, 4.0), STRANGE_G * odd, self.rng.bi(), false, sr); b.h2 = 0.2; }
            }
        }
        for b in self.odd.iter_mut() { if b.on { b.add(l, r, sl, sr_, 0.7); } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn dawn_chorus_shape() {
        assert!(bird_activity(0.01, 0.2) > 0.85);
        assert!(bird_activity(0.98, 0.6) > 0.4);
        let day = bird_activity(0.25, 0.0); assert!(day > 0.15 && day < 0.4);
        assert!(bird_activity(0.75, 1.0) < 0.01);
        assert!(bird_activity(0.47, 0.2) > day);
    }
}
