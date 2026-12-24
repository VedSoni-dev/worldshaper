//! Looping positional sources: streams, falls, fires, forges, machines, hives, lava, crystals, draughts.
//! The main thread names up to eight of them each frame; each slot fades in and out and is placed like any other sound.
use crate::dsp::*;

pub const EMITTERS: usize = 8;

/// What kind of thing is making a steady sound.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Default)]
pub enum EmitterKind { #[default] Stream, Falls, Fire, Forge, Machine, Hive, Lava, Crystal, Draught }
impl EmitterKind {
    pub const ALL: [EmitterKind; 9] = [EmitterKind::Stream, EmitterKind::Falls, EmitterKind::Fire, EmitterKind::Forge, EmitterKind::Machine, EmitterKind::Hive, EmitterKind::Lava, EmitterKind::Crystal, EmitterKind::Draught];
    /// Metres at which it can no longer be heard.
    pub fn radius(self) -> f32 { match self { EmitterKind::Falls => 44.0, EmitterKind::Stream => 22.0, EmitterKind::Lava => 24.0, EmitterKind::Forge => 20.0, EmitterKind::Fire | EmitterKind::Machine | EmitterKind::Draught => 15.0, EmitterKind::Crystal => 13.0, EmitterKind::Hive => 10.0 } }
}

#[derive(Clone, Copy, Default)]
pub struct EmitSlot { pub on: bool, pub kind: EmitterKind, pub pos: [f32; 3], pub gain: f32, pub occ: f32 }

#[derive(Clone, Copy, Default)]
struct State { kind: EmitterKind, live: bool, pos: [f32; 3], occ: f32, level: f32, f1: Svf, f2: Svf, ph: [f32; 3], lfo: f32, drift: f32, pop: f32, gl: f32, gr: f32, lp: [f32; 2] }

pub struct Emitters { sr: f32, rng: Xs, pub slots: [EmitSlot; EMITTERS], st: [State; EMITTERS] }

impl Emitters {
    pub fn new(sr: f32, seed: u32) -> Emitters { Emitters { sr, rng: Xs::new(seed ^ 0xE417), slots: [EmitSlot::default(); EMITTERS], st: [State::default(); EMITTERS] } }
    pub fn reset(&mut self) { self.st = [State::default(); EMITTERS]; }
    pub fn active(&self) -> usize { self.st.iter().filter(|s| s.live).count() }

    /// `place` gives (left gain, right gain, left low-pass, right low-pass, send) for a position, radius and occlusion.
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], sl: &mut [f32], sr_: &mut [f32], keep: usize, place: impl Fn([f32; 3], f32, f32) -> (f32, f32, f32, f32, f32)) {
        let n = l.len(); let sr = self.sr; let isr = 1.0 / sr; let dt = n as f32 * isr;
        for i in 0..EMITTERS {
            let slot = self.slots[i]; let s = &mut self.st[i];
            // a slot changes kind only while silent, so a new source never jumps in mid-sound
            if slot.on && (!s.live || (s.kind != slot.kind && s.level < 1e-3)) { s.kind = slot.kind; s.live = true; s.f1 = Svf::new(800.0, 1.0, sr); s.f2 = Svf::new(2000.0, 1.0, sr); }
            if slot.on && s.kind == slot.kind { s.pos = slot.pos; s.occ = slot.occ; }
            let want = if slot.on && s.kind == slot.kind && i < keep { slot.gain.clamp(0.0, 2.0) } else { 0.0 };
            let before = s.level;
            s.level += (want - s.level) * (1.0 - (-dt / 0.35).exp());
            if !s.live { continue; }
            if want == 0.0 && s.level < 1e-4 { s.live = false; s.level = 0.0; continue; }
            let (tl, tr, al, ar, send) = place(s.pos, s.kind.radius(), s.occ);
            if tl + tr < 1e-5 && s.gl + s.gr < 1e-5 { s.gl = tl; s.gr = tr; continue; }
            s.lfo += dt; s.drift += (self.rng.bi() - s.drift) * 0.04;
            let (dl, dr) = ((tl - s.gl) / n as f32, (tr - s.gr) / n as f32);
            let dlev = (s.level - before) / n as f32; let mut lev = before;
            let rng = &mut self.rng;
            macro_rules! out { ($i:expr, $x:expr) => {{
                let x = $x * lev; lev += dlev; s.gl += dl; s.gr += dr;
                s.lp[0] += al * (x - s.lp[0]); s.lp[1] += ar * (x - s.lp[1]);
                let (a, b) = (s.lp[0] * s.gl, s.lp[1] * s.gr);
                l[$i] += a; r[$i] += b; sl[$i] += a * send; sr_[$i] += b * send;
            }}; }
            match s.kind {
                EmitterKind::Stream | EmitterKind::Falls => {
                    let falls = s.kind == EmitterKind::Falls;
                    s.f1.set(if falls { 500.0 } else { 800.0 + 300.0 * s.drift }, if falls { 0.6 } else { 2.2 }, sr);
                    s.f2.set(if falls { 2600.0 } else { 2100.0 + 700.0 * fsin(s.lfo * 0.37) }, if falls { 0.6 } else { 2.5 }, sr);
                    let (ga, gb) = if falls { (0.38, 0.2) } else { (0.42, 0.27) };
                    for i in 0..n { let w = rng.white(); let x = if falls { s.f1.lp(w) * ga + s.f2.hp(w) * gb * 0.4 + s.f2.bp(w) * gb } else { s.f1.bp(w) * ga + s.f2.bp(rng.white()) * gb }; out!(i, x); }
                }
                EmitterKind::Fire | EmitterKind::Forge => {
                    let forge = s.kind == EmitterKind::Forge;
                    s.f1.set(if forge { 320.0 } else { 520.0 }, 0.8, sr); s.f2.set(2100.0 + 600.0 * s.drift, 1.2, sr);
                    let breathe = if forge { 0.55 + 0.45 * fsin(s.lfo * 0.45) } else { 0.75 + 0.25 * fsin(s.lfo * 1.3) };
                    let p_pop = (if forge { 5.0 } else { 9.0 }) * isr;
                    for i in 0..n {
                        if rng.f() < p_pop { s.pop = rng.range(0.4, 1.0); }
                        let x = s.f1.lp(rng.white()) * 0.5 * breathe * if forge { 1.8 } else { 1.0 } + s.f2.bp(s.pop * rng.white()) * 0.8;
                        s.pop *= 0.997;
                        out!(i, x);
                    }
                }
                EmitterKind::Machine | EmitterKind::Hive => {
                    let hive = s.kind == EmitterKind::Hive;
                    let f = if hive { 188.0 + 14.0 * s.drift } else { 55.0 };
                    let (w0, w1) = (f * isr, f * if hive { 1.031 } else { 1.5 } * isr);
                    s.f1.set(if hive { 900.0 } else { 380.0 }, 1.0, sr); s.f2.set(1900.0, 3.0, sr);
                    let tick_w = 3.7 * isr;
                    for i in 0..n {
                        s.ph[0] += w0; if s.ph[0] >= 1.0 { s.ph[0] -= 1.0; } s.ph[1] += w1; if s.ph[1] >= 1.0 { s.ph[1] -= 1.0; }
                        let mut x = s.f1.lp(saw(s.ph[0], w0) + 0.6 * saw(s.ph[1], w1)) * if hive { 0.075 } else { 0.05 };
                        if hive { x *= 0.75 + 0.25 * fsin(s.lfo * 23.0 + i as f32 * isr * 23.0); }
                        else { s.ph[2] += tick_w; let imp = if s.ph[2] >= 1.0 { s.ph[2] -= 1.0; 1.0 } else { 0.0 }; x += s.f2.bp(imp) * 0.3; }
                        out!(i, x);
                    }
                }
                EmitterKind::Lava => {
                    s.f1.set(150.0, 0.8, sr);
                    let p_pop = 2.2 * isr;
                    for i in 0..n {
                        if rng.f() < p_pop { s.pop = 1.0; s.ph[1] = rng.range(90.0, 240.0) * isr; }
                        s.ph[0] += s.ph[1] * (1.0 + 2.0 * (1.0 - s.pop)); if s.ph[0] >= 1.0 { s.ph[0] -= 1.0; }
                        let x = s.f1.lp(rng.white()) * 0.45 * (0.8 + 0.2 * fsin(s.lfo * 0.2)) + fsin(s.ph[0]) * s.pop * (1.0 - s.pop) * 0.75;
                        s.pop *= 0.9996;
                        out!(i, x);
                    }
                }
                EmitterKind::Crystal => {
                    let (w0, w1, w2) = (1320.0 * isr, 1983.0 * isr, 2640.5 * isr);
                    let shimmer = 0.6 + 0.4 * fsin(s.lfo * 0.31);
                    for i in 0..n {
                        s.ph[0] += w0; if s.ph[0] >= 1.0 { s.ph[0] -= 1.0; } s.ph[1] += w1; if s.ph[1] >= 1.0 { s.ph[1] -= 1.0; } s.ph[2] += w2; if s.ph[2] >= 1.0 { s.ph[2] -= 1.0; }
                        out!(i, fsin(s.ph[0]) * 0.03 + fsin(s.ph[1]) * 0.024 * shimmer + fsin(s.ph[2]) * 0.012 * (1.6 - shimmer));
                    }
                }
                EmitterKind::Draught => {
                    s.f1.set(430.0 + 160.0 * s.drift + 60.0 * fsin(s.lfo * 0.23), 9.0, sr); s.f2.set(300.0, 0.9, sr);
                    let g = 0.5 + 0.5 * fsin(s.lfo * 0.17);
                    for i in 0..n { let w = rng.white(); out!(i, s.f1.bp(w) * 0.75 * g + s.f2.lp(w) * 0.3); }
                }
            }
        }
    }
}
