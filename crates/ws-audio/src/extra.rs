//! Second sound set: tools and gear, food, crates and stations, machines, village life, paper and wax for the book UI,
//! water transitions, giants, and spells built from verb, form and element.
use crate::dsp::Xs;
use crate::patch::{Bus, Filt::*, Layer, Patch, Wave};
use crate::sounds::Snd;
use ws_types::{Prop, SpellForm, SpellVerb};

/// What a spell is made of, heard as a texture on top of the verb's gesture.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Elem { Fire, Frost, Water, Earth, Life, Mind, Light, Storm, Rot, Air, Arcane }
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Stage { #[default] Cast, Travel, Impact }

impl From<Prop> for Elem { fn from(p: Prop) -> Elem { elem_of(Some(p)) } }
pub fn elem_of(p: Option<Prop>) -> Elem {
    use Prop::*;
    match p {
        Some(Heat | Flammable | Fuel | Meltable | Explosive) => Elem::Fire,
        Some(Cold | Freezable | Slick | Brittle) => Elem::Frost,
        Some(Wet | Fluid | Thirsty | Swimming | Buoyant | Porous) => Elem::Water,
        Some(Solid | Hard | Mass | Loose | Opaque | Armor | Burrow | Strength | Size | Sticky) => Elem::Earth,
        Some(Alive | Growth | Spread | Fertile | Edible | Healing | Hunger | Sunfed | Breeds | Aging) => Elem::Life,
        Some(Aggressive | Fearful | Social | Curious | Tameable | Smart | Senses | Stealth | Charm | Loud) => Elem::Mind,
        Some(Glow | Sacred | Value) => Elem::Light,
        Some(Conductive | Charged | Speed | Sharp) => Elem::Storm,
        Some(Decay | Toxic | Corrosive | Dread | Nocturnal) => Elem::Rot,
        Some(Levity | Flying | Jump | Bouncy | Climbable) => Elem::Air,
        Some(Magic) | None => Elem::Arcane,
    }
}
pub const VERBS: [SpellVerb; 12] = [SpellVerb::Raise, SpellVerb::Lower, SpellVerb::Give, SpellVerb::Steal, SpellVerb::Swap, SpellVerb::Fix, SpellVerb::Call, SpellVerb::Send, SpellVerb::Turn, SpellVerb::Reveal, SpellVerb::Bind, SpellVerb::Unbind];
pub const ELEMS: [Elem; 11] = [Elem::Fire, Elem::Frost, Elem::Water, Elem::Earth, Elem::Life, Elem::Mind, Elem::Light, Elem::Storm, Elem::Rot, Elem::Air, Elem::Arcane];

fn element(pa: &mut Patch, e: Elem, f: f32, len: f32, g: f32, at: f32, grains: bool) {
    let n = if grains { 7 } else { 1 };
    match e {
        Elem::Fire => { pa.add(Layer::noise(Lp, 620.0, 0.8, 0.2 * len, g).env(0.03, 0.12 * len, 0.2 * len).trem(7.0, 0.4).at(at)); pa.add(Layer::noise(Bp, 2200.0, 1.0, 0.006, g * 1.3).reps(6 + n, 0.05 * len, 0.9).cj(0.6).gj(0.7).at(at)); }
        Elem::Frost => { pa.add(Layer::tone(f * 4.0, 0.16 * len, g * 0.7).fm(3.52, 1.2, 0.08).a(0.002).reps(n, 0.07, 0.5).pj(0.15).at(at)); pa.add(Layer::noise(Hp, 6500.0, 0.7, 0.012, g * 0.8).reps(3 + n, 0.045, 0.8).gj(0.6).at(at)); }
        Elem::Water => { pa.add(Layer::tone(f * 0.8, 0.035, g).to(f * 2.0, 0.04).a(0.006).reps(4 + n, 0.055, 0.6).pj(0.4).gj(0.4).at(at)); pa.add(Layer::noise(Bp, 1000.0, 0.8, 0.15 * len, g * 0.9).a(0.01).sweep(350.0, 0.12).at(at)); }
        Elem::Earth => { pa.add(Layer::tone(95.0, 0.12 * len, g * 1.3).to(48.0, 0.06).a(0.002).at(at)); pa.add(Layer::noise(Bp, 1900.0, 0.8, 0.012, g).reps(4 + n, 0.04, 0.8).rg(0.85).cj(0.5).gj(0.5).at(at + 0.02)); }
        Elem::Life => { let v = Layer::osc(Wave::Saw, f * 0.5, 0.2 * len, g).to(f * 0.56, 0.2).env(0.08, 0.15 * len, 0.2 * len).vib(5.5, 0.012).at(at); pa.add(v.filt(Bp, 720.0, 4.0)); pa.add(Layer { gain: g * 0.6, ..v }.filt(Bp, 1250.0, 5.0)); }
        Elem::Mind => { pa.add(Layer::tone(f * 2.0, 0.3 * len, g * 0.6).env(0.05, 0.1 * len, 0.3 * len).at(at)); pa.add(Layer::tone(f * 2.07, 0.3 * len, g * 0.6).env(0.05, 0.1 * len, 0.3 * len).vib(0.9, 0.01).at(at)); }
        Elem::Light => { pa.add(Layer::tone(f * 2.0, 0.4 * len, g * 0.8).fm(3.01, 1.6, 0.2).a(0.003).reps(n.min(4), 0.09, 0.3).rp(1.19).at(at)); pa.add(Layer::tone(f * 3.0, 0.3 * len, g * 0.35).a(0.004).at(at + 0.03)); }
        Elem::Storm => { pa.add(Layer::osc(Wave::Saw, 92.0, 0.08 * len, g).env(0.002, 0.08 * len, 0.06).trem(61.0, 0.9).filt(Bp, 1800.0, 1.2).at(at)); pa.add(Layer::noise(Hp, 3500.0, 0.7, 0.01, g * 1.2).reps(3 + n, 0.03, 0.9).gj(0.6).at(at)); }
        Elem::Rot => { pa.add(Layer::osc(Wave::Tri, f * 0.5, 0.25 * len, g).env(0.04, 0.1 * len, 0.25 * len).trem(17.0, 0.5).at(at)); pa.add(Layer::osc(Wave::Tri, f * 0.53, 0.25 * len, g * 0.9).env(0.04, 0.1 * len, 0.25 * len).at(at)); }
        Elem::Air => { pa.add(Layer::noise(Bp, 2600.0, 1.4, 0.2 * len, g * 1.3).env(0.08, 0.1 * len, 0.2 * len).sweep(1200.0, 0.3).at(at)); pa.add(Layer::tone(f * 1.5, 0.15 * len, g * 0.3).to(f * 2.0, 0.2).a(0.06).at(at)); }
        Elem::Arcane => { pa.add(Layer::tone(f * 3.0, 0.35 * len, g * 0.5).vib(6.5, 0.02).fm(2.0, 0.8, 0.2).env(0.03, 0.08 * len, 0.35 * len).at(at)); pa.add(Layer::noise(Hp, 7000.0, 0.7, 0.2 * len, g * 0.12).env(0.05, 0.05, 0.2 * len).at(at)); }
    }
}

/// One stage of a spell: the verb is the gesture, the element its texture, the form its size and length.
pub fn spell(verb: SpellVerb, form: SpellForm, elem: Elem, stage: Stage, power: f32, var: u32, r: &mut Xs) -> Patch {
    let pw = power.clamp(0.0, 1.0);
    let f = 392.0 * [1.0, 1.122, 0.891, 1.189][var as usize % 4] * (1.25 - 0.5 * pw) * r.jit(0.02);
    let (len, big) = match form { SpellForm::Aura | SpellForm::Wall => (1.9, 0.9), SpellForm::Burst => (1.2, 1.35), SpellForm::Rain => (1.5, 0.9), SpellForm::Touch | SpellForm::Self_ => (0.75, 0.8), SpellForm::Kind => (1.4, 1.0), SpellForm::Bolt => (1.0, 1.0) };
    let mut pa = Patch::new(Bus::World, 185, 0.2 * (0.8 + 0.4 * pw));
    pa.radius(36.0 + 30.0 * pw).send(0.2);
    match stage {
        Stage::Travel => {
            pa.gain *= 0.8; pa.prio = 120;
            pa.add(Layer::noise(Bp, 700.0, 2.0, 0.15, 0.9).env(0.08, 0.2 * len, 0.15).sweep(2600.0, 0.2));
            pa.add(Layer::tone(f * 1.5, 0.15, 0.35).to(f * 0.9, 0.3).env(0.05, 0.2 * len, 0.15).vib(11.0, 0.02));
            element(&mut pa, elem, f, len * 0.8, 0.5, 0.0, form == SpellForm::Rain);
            return pa;
        }
        Stage::Impact => {
            pa.gain *= big * 1.25; pa.prio = 195;
            pa.add(Layer::tone(105.0 - 30.0 * pw, 0.12 + 0.2 * pw, 0.9 * big).to(42.0, 0.06).a(0.002));
            pa.add(Layer::noise(Lp, 1800.0, 0.8, 0.1 + 0.15 * pw, 0.6 * big).a(0.002).sweep(260.0, 0.1));
            element(&mut pa, elem, f * 0.75, len, 0.9, 0.0, form == SpellForm::Rain || form == SpellForm::Burst);
        }
        Stage::Cast => {}
    }
    let (g, t0) = if stage == Stage::Impact { (0.45, 0.04) } else { (0.8, 0.0) };
    let d = 0.22 * len;
    match verb {
        SpellVerb::Raise => { pa.add(Layer::tone(f, d, g).to(f * 2.0, 0.22 * len).fm(1.0, 1.0, 0.1).a(0.02).at(t0)); pa.add(Layer::tone(f * 1.5, d, g * 0.5).to(f * 3.0, 0.25 * len).a(0.03).at(t0 + 0.07)); }
        SpellVerb::Lower => { pa.add(Layer::tone(f * 1.5, d, g).to(f * 0.5, 0.2 * len).fm(1.0, 1.0, 0.1).a(0.01).at(t0)); pa.add(Layer::tone(f * 1.0, d, g * 0.5).to(f * 0.33, 0.24 * len).a(0.02).at(t0 + 0.07)); }
        SpellVerb::Give => { for (i, m) in [1.0, 1.26, 1.5].iter().enumerate() { pa.add(Layer::tone(f * m, d * 1.4, g * 0.6).fm(2.0, 0.8, 0.15).a(0.012).at(t0 + 0.045 * i as f32)); } }
        SpellVerb::Steal => { pa.add(Layer::noise(Bp, 500.0, 3.0, 0.02, g).env(0.3 * len, 0.0, 0.02).sweep(3500.0, 0.25 * len).at(t0)); pa.add(Layer::tone(f * 0.8, 0.025, g * 0.8).to(f * 1.4, 0.2 * len).env(0.3 * len, 0.0, 0.025).at(t0)); }
        SpellVerb::Swap => { pa.add(Layer::tone(f, d, g * 0.7).to(f * 1.5, 0.14 * len).a(0.01).at(t0)); pa.add(Layer::tone(f * 1.5, d, g * 0.7).to(f, 0.14 * len).a(0.01).at(t0)); }
        SpellVerb::Fix => { pa.add(Layer::tone(f, 0.14, g * 0.7).a(0.002).at(t0)); pa.add(Layer::tone(f * 1.5, 0.14, g * 0.5).a(0.002).at(t0)); pa.add(Layer::tone(115.0, 0.05, g).to(80.0, 0.03).a(0.001).at(t0)); pa.add(Layer::noise(Hp, 3800.0, 0.7, 0.005, g * 0.5).at(t0)); }
        SpellVerb::Call => { let v = Layer::osc(Wave::Saw, f * 0.5, 0.12, g).env(0.05, 0.2 * len, 0.12).reps(2, 0.32 * len, 0.0).rp(1.498).vib(5.0, 0.01).at(t0); pa.add(v.filt(Bp, 900.0, 2.5)); pa.add(Layer { gain: g * 0.5, ..v }.filt(Lp, 420.0, 0.8)); }
        SpellVerb::Send => { pa.add(Layer::noise(Bp, 1600.0, 2.0, 0.12 * len, g).env(0.02, 0.05, 0.14 * len).sweep(300.0, 0.15 * len).at(t0)); pa.add(Layer::tone(f * 2.0, d, g * 0.6).to(f * 0.6, 0.18 * len).a(0.01).at(t0)); }
        SpellVerb::Turn => { pa.add(Layer::tone(f, d * 1.3, g * 0.8).trem(9.0, 0.9).vib(4.5, 0.03).env(0.03, 0.15 * len, d).at(t0)); pa.add(Layer::noise(Bp, 800.0, 4.0, d, g * 0.5).env(0.1, 0.1, d).sweep(2400.0, 0.2).trem(9.0, 0.7).at(t0)); }
        SpellVerb::Reveal => { pa.add(Layer::tone(f * 2.0, 0.12, g * 0.6).fm(3.01, 1.0, 0.06).a(0.003).reps(7, 0.06 * len, 0.2).rp(1.08).pj(0.04).at(t0)); pa.add(Layer::tone(f * 4.0, 0.3 * len, g * 0.25).a(0.05).at(t0 + 0.3 * len)); }
        SpellVerb::Bind => { pa.add(Layer::tone(f * 1.5, 0.06, g * 0.8).fm(1.41, 1.2, 0.05).a(0.003).reps(4, 0.09 * len, 0.05).rp(0.84).at(t0)); pa.add(Layer::tone(130.0, 0.06, g).to(70.0, 0.03).a(0.001).at(t0 + 0.38 * len)); }
        SpellVerb::Unbind => { pa.add(Layer::noise(Hp, 3000.0, 0.7, 0.008, g).at(t0)); pa.add(Layer::noise(Bp, 800.0, 2.0, d, g * 0.6).env(0.1, 0.05, d).sweep(4200.0, 0.2 * len).at(t0 + 0.02)); pa.add(Layer::tone(f, d, g * 0.6).to(f * 1.6, 0.2 * len).a(0.05).at(t0 + 0.02)); }
    }
    if stage == Stage::Cast { element(&mut pa, elem, f, len, 0.4, 0.05, false); }
    if form == SpellForm::Kind { pa.add(Layer::tone(f * 0.75, 0.3, 0.3).env(0.1, 0.2, 0.3).vib(5.0, 0.01)); }
    pa
}

/// Slow breath of a sleeper; big bodies snore.
pub fn sleep_breath(size: f32, r: &mut Xs) -> Patch {
    let s = size.clamp(0.15, 8.0);
    let fm = s.powf(-0.3).clamp(0.5, 1.8);
    let mut pa = Patch::new(Bus::World, 60, 0.1 + 0.05 * s.min(3.0));
    pa.radius(10.0 + 8.0 * s.min(4.0));
    let slow = 1.0 + 0.25 * s.min(4.0);
    pa.add(Layer::noise(Bp, 520.0 * fm, 1.6, 0.35 * slow, 1.0).env(0.5 * slow, 0.1, 0.3 * slow).sweep(820.0 * fm, 0.4));
    pa.add(Layer::noise(Bp, 900.0 * fm, 1.2, 0.5 * slow, 0.7).env(0.3 * slow, 0.1, 0.5 * slow).sweep(420.0 * fm, 0.5).at(1.1 * slow));
    if s > 1.2 { pa.add(Layer::osc(Wave::Saw, 62.0 * fm * r.jit(0.05), 0.3, 0.8).env(0.4 * slow, 0.15, 0.25).trem(21.0 * fm, 0.85).filt(Bp, 300.0 * fm, 2.0)); }
    pa
}

pub fn build(s: Snd, var: u32, r: &mut Xs, pitch: f32) -> Patch {
    let v = var as usize % 4;
    let vp = [1.0, 0.93, 1.07, 1.15][v];
    let ui = |g: f32| Patch::new(Bus::Ui, 250, g);
    let world = |prio: u8, g: f32| Patch::new(Bus::World, prio, g);
    let mut pa = match s {
        // --- tools, weapons, gear
        Snd::Swing | Snd::SwingHeavy => { let h = s == Snd::SwingHeavy; let mut p = world(120, if h { 0.3 } else { 0.2 }); let c = if h { 500.0 } else { 900.0 } * vp;
            p.add(Layer::noise(Bp, c, 1.6, 0.05, 1.0).env(if h { 0.07 } else { 0.04 }, 0.02, 0.06).sweep(c * 2.6, 0.06)); p.add(Layer::noise(Hp, 4500.0, 0.7, 0.03, 0.15).env(0.05, 0.0, 0.03)); if h { p.add(Layer::tone(120.0, 0.05, 0.3).to(80.0, 0.04).a(0.03)); } p }
        Snd::Throw => { let mut p = world(120, 0.2); p.add(Layer::noise(Bp, 1400.0 * vp, 2.0, 0.07, 1.0).env(0.03, 0.02, 0.08).sweep(500.0, 0.08)); p.add(Layer::tone(300.0 * vp, 0.03, 0.2).to(180.0, 0.03).a(0.01)); p }
        Snd::BowDraw => { let mut p = world(120, 0.16); p.add(Layer::osc(Wave::Saw, 140.0 * vp, 0.05, 0.6).to(210.0 * vp, 0.3).env(0.05, 0.3, 0.05).trem(43.0, 0.8).filt(Bp, 1300.0, 3.0)); p.add(Layer::noise(Bp, 2400.0, 3.0, 0.01, 0.5).reps(6, 0.06, 0.5).cj(0.3).gj(0.5)); p }
        Snd::Armor => { let mut p = world(70, 0.12); p.add(Layer::noise(Bp, 1700.0 * vp, 1.0, 0.03, 1.0).a(0.008).reps(2 + (v as u8 & 1), 0.07, 0.4).cj(0.4).gj(0.4)); p.add(Layer::tone(2900.0 * vp, 0.02, 0.2).a(0.001).reps(2, 0.09, 0.5).pj(0.2).gj(0.6)); p.add(Layer::noise(Lp, 600.0, 0.8, 0.04, 0.5).a(0.01)); p }
        Snd::Chain => { let mut p = world(90, 0.16); p.add(Layer::tone(3100.0 * vp, 0.02, 0.8).a(0.0006).reps(7, 0.045, 0.7).pj(0.25).gj(0.5)); p.add(Layer::tone(4700.0 * vp, 0.015, 0.5).a(0.0006).reps(7, 0.045, 0.7).pj(0.25).gj(0.6)); p.add(Layer::noise(Hp, 5000.0, 0.7, 0.004, 0.5).reps(7, 0.045, 0.7)); p }
        Snd::Coin => { let mut p = world(120, 0.14); p.add(Layer::tone(4200.0 * vp, 0.07, 0.8).a(0.0005).reps(2, 0.06, 0.3).pj(0.03)); p.add(Layer::tone(6300.0 * vp, 0.05, 0.5).a(0.0005).reps(2, 0.06, 0.3)); p.add(Layer::noise(Hp, 6000.0, 0.7, 0.003, 0.4)); p }
        // --- food and drink
        Snd::EatCrunch => { let mut p = world(140, 0.28); let n = 3 + (v as u8 & 1); p.add(Layer::noise(Bp, 2300.0 * vp, 1.0, 0.02, 1.0).a(0.002).reps(n, 0.17, 0.2).cj(0.4).gj(0.3)); p.add(Layer::noise(Hp, 4500.0, 0.7, 0.005, 0.8).reps(n * 3, 0.057, 0.6).gj(0.7)); p.add(Layer::tone(210.0, 0.025, 0.5).to(130.0, 0.02).reps(n, 0.17, 0.2)); p }
        Snd::EatSoft => { let mut p = world(140, 0.24); let n = 3 + (v as u8 & 1); p.add(Layer::noise(Lp, 800.0 * vp, 1.2, 0.04, 1.0).a(0.01).reps(n, 0.19, 0.2).cj(0.3).gj(0.3)); p.add(Layer::tone(300.0 * vp, 0.03, 0.5).to(620.0, 0.04).a(0.01).reps(n, 0.19, 0.2).pj(0.2)); p }
        Snd::EatMeat => { let mut p = world(140, 0.26); let n = 3; p.add(Layer::noise(Bp, 900.0 * vp, 1.4, 0.05, 1.0).a(0.012).reps(n, 0.22, 0.2).cj(0.4).sweep(500.0, 0.05)); p.add(Layer::noise(Bp, 2600.0, 2.0, 0.008, 0.5).reps(n * 2, 0.11, 0.6).gj(0.7)); p.add(Layer::tone(160.0, 0.03, 0.5).to(110.0, 0.02).reps(n, 0.22, 0.2)); p }
        Snd::Drink => { let mut p = world(140, 0.2); let n = 3 + (v as u8 & 1); p.add(Layer::tone(260.0 * vp, 0.05, 1.0).to(520.0 * vp, 0.05).a(0.012).reps(n, 0.24, 0.12).pj(0.1)); p.add(Layer::noise(Lp, 700.0, 1.5, 0.04, 0.5).a(0.01).reps(n, 0.24, 0.12)); p.add(Layer::noise(Bp, 1800.0, 1.0, 0.08, 0.25).env(0.05, 0.05, 0.1).at(0.24 * n as f32 + 0.1)); p }
        // --- crates and stations
        Snd::CrateOpen | Snd::CrateClose => { let op = s == Snd::CrateOpen; let mut p = world(140, 0.24);
            if op { p.add(Layer::osc(Wave::Saw, 170.0 * vp, 0.05, 0.5).to(260.0 * vp, 0.12).env(0.02, 0.12, 0.05).trem(37.0, 0.8).filt(Bp, 1200.0, 3.0)); p.add(Layer::tone(900.0, 0.02, 0.4).a(0.0008)); p.add(Layer::noise(Bp, 2400.0, 1.5, 0.01, 0.4)); }
            else { p.add(Layer::tone(190.0 * vp, 0.06, 1.0).to(130.0, 0.03).a(0.001)); p.add(Layer::tone(410.0 * vp, 0.05, 0.6).a(0.0008)); p.add(Layer::noise(Bp, 1200.0, 1.2, 0.015, 0.6)); p.add(Layer::tone(2400.0, 0.02, 0.2).a(0.0006).at(0.02)); }
            p }
        Snd::Station(k) => { let mut p = world(160, 0.26); match k {
            1 => { p.add(Layer::tone(430.0 * vp, 0.05, 0.9).a(0.0008).reps(3, 0.13, 0.1).pj(0.04)); p.add(Layer::tone(850.0 * vp, 0.035, 0.5).a(0.0008).reps(3, 0.13, 0.1)); p.add(Layer::noise(Bp, 1300.0, 1.2, 0.012, 0.6).reps(3, 0.13, 0.1)); p.add(Layer::noise(Bp, 2200.0, 2.0, 0.05, 0.4).env(0.03, 0.08, 0.04).sweep(3200.0, 0.1).trem(38.0, 0.7).at(0.45)); }
            2 => { p.add(Layer::noise(Lp, 520.0, 0.8, 0.3, 0.8).env(0.1, 0.5, 0.3).trem(6.3, 0.4)); p.add(Layer::noise(Bp, 2100.0, 1.0, 0.006, 1.0).reps(9, 0.09, 0.9).cj(0.6).gj(0.7)); p.add(Layer::tone(380.0, 0.04, 0.5).to(700.0, 0.05).a(0.01).reps(4, 0.13, 0.5).pj(0.3).at(0.3)); p.add(Layer::tone(600.0 * vp, 0.05, 0.4).a(0.001).at(0.75)); }
            3 => { p.add(Layer::noise(Lp, 300.0, 0.8, 0.4, 1.0).env(0.15, 0.5, 0.3)); p.add(Layer::noise(Bp, 900.0, 1.0, 0.3, 0.3).env(0.2, 0.4, 0.3).trem(4.0, 0.5)); p.add(Layer::tone(1900.0 * vp, 0.07, 0.4).a(0.0007).at(0.7)); p.add(Layer::tone(3350.0 * vp, 0.05, 0.3).a(0.0007).at(0.7)); p.add(Layer::tone(150.0, 0.05, 0.6).to(100.0, 0.03).at(0.7)); }
            4 => { p.gain = 0.3; p.add(Layer::tone(1385.0 * vp, 0.16, 0.7).a(0.0006).reps(3, 0.26, 0.05).rg(0.85)); p.add(Layer::tone(2740.0 * vp, 0.1, 0.5).a(0.0006).reps(3, 0.26, 0.05)); p.add(Layer::tone(523.0 * vp, 0.2, 0.5).a(0.0008).reps(3, 0.26, 0.05)); p.add(Layer::tone(160.0, 0.04, 0.8).to(110.0, 0.02).reps(3, 0.26, 0.05)); p.add(Layer::noise(Hp, 4500.0, 0.7, 0.01, 0.5).reps(3, 0.26, 0.05)); p.add(Layer::noise(Hp, 3000.0, 0.7, 0.15, 0.4).env(0.01, 0.1, 0.2).sweep(6000.0, 0.2).at(0.85)); }
            5 => { p.add(Layer::tone(310.0 * vp, 0.03, 0.8).a(0.001).reps(4, 0.17, 0.05)); p.add(Layer::noise(Bp, 1500.0, 1.0, 0.012, 0.7).reps(4, 0.17, 0.05)); p.add(Layer::noise(Bp, 2800.0, 2.0, 0.05, 0.5).env(0.03, 0.03, 0.05).sweep(1500.0, 0.06).reps(4, 0.17, 0.05).at(0.08)); p.add(Layer::noise(Lp, 700.0, 0.8, 0.04, 0.4).reps(2, 0.34, 0.0).at(0.04)); }
            6 => { p.send(0.3); p.add(Layer::tone(660.0 * vp, 0.5, 0.6).fm(2.0, 0.7, 0.3).vib(5.0, 0.004).env(0.1, 0.3, 0.4)); p.add(Layer::tone(990.0 * vp, 0.5, 0.4).env(0.15, 0.3, 0.4).vib(5.5, 0.004)); p.add(Layer::tone(1320.0 * vp, 0.4, 0.25).env(0.2, 0.25, 0.35)); p.add(Layer::noise(Hp, 7000.0, 0.7, 0.3, 0.05).env(0.2, 0.2, 0.3)); p.add(Layer::tone(82.0, 0.3, 0.4).env(0.1, 0.3, 0.3).trem(8.0, 0.3)); }
            _ => { p.add(Layer::noise(Bp, 2200.0 * vp, 1.0, 0.03, 0.8).env(0.02, 0.02, 0.03).reps(2, 0.14, 0.2).cj(0.3)); p.add(Layer::tone(500.0 * vp, 0.03, 0.6).a(0.001).at(0.3)); p.add(Layer::noise(Bp, 1400.0, 1.2, 0.012, 0.5).at(0.3)); p.add(Layer::noise(Lp, 500.0, 0.8, 0.03, 0.4).at(0.3)); }
        } p }
        // --- water and breath
        Snd::Dive => { let mut p = world(150, 0.36); p.add(Layer::noise(Lp, 2500.0, 0.8, 0.18, 1.0).a(0.004).sweep(260.0, 0.12)); p.add(Layer::tone(120.0, 0.12, 0.8).to(55.0, 0.08)); p.add(Layer::tone(300.0 * vp, 0.04, 0.35).to(700.0, 0.05).a(0.006).reps(7, 0.07, 0.6).pj(0.4).gj(0.5).at(0.12)); p }
        Snd::Surface => { let mut p = world(150, 0.3); p.add(Layer::noise(Bp, 500.0, 1.0, 0.12, 0.9).a(0.02).sweep(2600.0, 0.1)); p.add(Layer::noise(Hp, 3000.0, 0.7, 0.08, 0.5).a(0.02).at(0.05)); p.add(Layer::noise(Bp, 2400.0, 1.0, 0.012, 0.3).reps(6, 0.07, 0.8).cj(0.5).gj(0.6).at(0.15)); p }
        Snd::Breath => { let mut p = Patch::new(Bus::Ui, 90, 0.07); p.add(Layer::noise(Bp, 900.0 * vp, 1.2, 0.12, 1.0).env(0.14, 0.03, 0.12).sweep(1500.0, 0.15)); p.add(Layer::noise(Bp, 1300.0 * vp, 1.2, 0.16, 0.8).env(0.1, 0.02, 0.18).sweep(650.0, 0.2).at(0.36)); p }
        Snd::Gasp => { let mut p = Patch::new(Bus::Ui, 180, 0.16); p.add(Layer::noise(Bp, 800.0, 1.5, 0.05, 1.0).env(0.22, 0.02, 0.05).sweep(2800.0, 0.2)); let vv = Layer::osc(Wave::Saw, 170.0 * vp, 0.05, 0.4).to(240.0 * vp, 0.2).env(0.2, 0.02, 0.05); p.add(vv.filt(Bp, 900.0, 3.0)); p }
        // --- giants and heavy things
        Snd::Stomp => { let mut p = world(210, 0.55); p.radius(160.0).send(0.2); p.add(Layer::tone(58.0 * vp, 0.22, 1.0).to(27.0, 0.12).a(0.003)); p.add(Layer::noise(Lp, 220.0, 0.8, 0.25, 0.9).a(0.004).sweep(70.0, 0.2)); p.add(Layer::noise(Bp, 1400.0, 0.8, 0.02, 0.2).reps(6, 0.05, 0.8).rg(0.8).cj(0.5).gj(0.5).at(0.04)); p.add(Layer::tone(34.0, 0.4, 0.6).env(0.02, 0.1, 0.35).trem(11.0, 0.4)); p }
        Snd::Rockfall => { let mut p = world(160, 0.4); p.radius(90.0).send(0.3); p.add(Layer::noise(Lp, 400.0, 0.8, 0.5, 1.0).env(0.05, 0.4, 0.5).trem(9.0, 0.5)); p.add(Layer::tone(150.0 * vp, 0.03, 0.8).a(0.001).reps(9, 0.11, 0.9).pj(0.5).rg(0.9).gj(0.5)); p.add(Layer::noise(Bp, 2200.0, 1.0, 0.012, 0.6).reps(14, 0.07, 0.9).cj(0.5).gj(0.6)); p.add(Layer::tone(60.0, 0.3, 0.6).to(35.0, 0.2).at(0.15)); p }
        Snd::Echo => { let mut p = world(40, 0.1); p.radius(400.0).send(0.8); let f = [180.0, 260.0, 140.0, 320.0][v] * r.jit(0.2); p.add(Layer::tone(f, 0.25, 0.8).to(f * 0.85, 0.5).env(0.2, 0.2, 0.3)); p.add(Layer::noise(Bp, f * 2.5, 4.0, 0.3, 0.6).env(0.25, 0.1, 0.3).reps(2, 0.7, 0.2).rg(0.5)); p.add(Layer::tone(90.0, 0.2, 0.5).to(60.0, 0.1).reps(2, 0.9, 0.2).rg(0.4).at(0.1)); p }
        Snd::Gust => { let mut p = world(40, 0.3); p.add(Layer::noise(Bp, 280.0, 1.2, 0.5, 1.0).env(0.5, 0.2, 0.6).sweep(900.0 * vp, 0.5)); p.add(Layer::noise(Bp, 3800.0, 0.7, 0.4, 0.2).env(0.6, 0.1, 0.4)); p }
        Snd::Leaves => { let mut p = world(50, 0.16); p.add(Layer::noise(Hp, 3200.0 * vp, 0.7, 0.03, 1.0).a(0.01).reps(6, 0.045, 0.8).cj(0.3).gj(0.5)); p.add(Layer::noise(Bp, 1800.0, 1.0, 0.1, 0.4).env(0.05, 0.1, 0.12)); p }
        // --- machines
        Snd::MachineClick => { let mut p = world(110, 0.17); p.radius(18.0); p.add(Layer::tone(2100.0 * vp, 0.008, 0.8).a(0.0005)); p.add(Layer::tone(760.0 * vp, 0.02, 0.7).a(0.0006)); p.add(Layer::noise(Bp, 3200.0, 1.5, 0.004, 0.6)); p.add(Layer::tone(1500.0 * vp, 0.006, 0.4).a(0.0005).at(0.035)); p }
        Snd::MachineThunk => { let mut p = world(130, 0.3); p.radius(26.0); p.add(Layer::tone(140.0 * vp, 0.07, 1.0).to(75.0, 0.03).a(0.001)); p.add(Layer::tone(430.0 * vp, 0.05, 0.5).a(0.0008)); p.add(Layer::noise(Bp, 1100.0, 1.2, 0.015, 0.6)); p.add(Layer::tone(1900.0 * vp, 0.03, 0.2).a(0.0006)); p.add(Layer::tone(96.0, 0.08, 0.3).vib(31.0, 0.05).at(0.02)); p }
        Snd::Lever => { let mut p = world(140, 0.22); p.add(Layer::osc(Wave::Saw, 210.0 * vp, 0.03, 0.5).to(150.0 * vp, 0.06).env(0.01, 0.07, 0.03).trem(47.0, 0.8).filt(Bp, 1500.0, 3.0)); p.add(Layer::tone(620.0 * vp, 0.03, 0.8).a(0.0006).at(0.1)); p.add(Layer::tone(170.0, 0.05, 0.8).to(110.0, 0.02).at(0.1)); p.add(Layer::noise(Bp, 2400.0, 1.5, 0.006, 0.6).at(0.1)); p }
        Snd::Gear => { let mut p = world(90, 0.15); p.radius(20.0); p.add(Layer::tone(900.0 * vp, 0.01, 0.8).a(0.0006).reps(8, 0.07, 0.08).pj(0.05)); p.add(Layer::noise(Bp, 2600.0, 2.0, 0.005, 0.6).reps(8, 0.07, 0.08)); p.add(Layer::osc(Wave::Saw, 70.0 * vp, 0.2, 0.5).env(0.05, 0.45, 0.1).filt(Lp, 300.0, 1.0).trem(14.0, 0.5)); p }
        Snd::Piston => { let mut p = world(130, 0.28); p.radius(26.0); p.add(Layer::noise(Bp, 900.0, 1.5, 0.05, 0.8).env(0.03, 0.05, 0.05).sweep(2800.0 * vp, 0.06)); p.add(Layer::tone(150.0 * vp, 0.07, 1.0).to(80.0, 0.03).a(0.001).at(0.11)); p.add(Layer::tone(520.0 * vp, 0.04, 0.5).a(0.0008).at(0.11)); p.add(Layer::noise(Hp, 3500.0, 0.7, 0.06, 0.3).env(0.005, 0.02, 0.08).at(0.13)); p }
        Snd::Spring => { let mut p = world(120, 0.2); p.add(Layer::tone(330.0 * vp, 0.12, 1.0).to(520.0 * vp, 0.05).fm(1.0, 2.0, 0.1).vib(27.0, 0.06).a(0.001)); p.add(Layer::tone(1900.0 * vp, 0.05, 0.3).a(0.0006)); p.add(Layer::noise(Bp, 2600.0, 2.0, 0.006, 0.4)); p }
        Snd::Spark => { let mut p = world(120, 0.2); p.add(Layer::osc(Wave::Saw, 95.0, 0.03, 1.0).env(0.001, 0.03, 0.02).trem(67.0, 0.9).filt(Bp, 2200.0, 1.2).reps(2 + (v as u8 & 1), 0.06, 0.6).gj(0.5)); p.add(Layer::noise(Hp, 4000.0, 0.7, 0.006, 1.0).reps(4, 0.03, 0.9).gj(0.6)); p }
        Snd::MachineHum => { let mut p = world(70, 0.13); p.radius(16.0); let f = 55.0 * vp * pitch; let vv = Layer::osc(Wave::Saw, f, 0.25, 1.0).env(0.2, 1.0, 0.3).trem(8.0, 0.25);
            p.add(vv.filt(Lp, 380.0, 1.2)); p.add(Layer { f0: f * 1.5, f1: f * 1.5, gain: 0.5, ..vv }.filt(Lp, 500.0, 1.0)); p.add(Layer::tone(f * 8.0, 0.25, 0.08).env(0.3, 0.9, 0.3).vib(0.7, 0.004)); return p; }
        // --- village life
        Snd::Hammer => { let mut p = world(90, 0.26); p.radius(40.0); let n = 2 + v as u8 % 3; p.add(Layer::tone(430.0 * vp, 0.05, 0.9).a(0.0008).reps(n, 0.31, 0.06).pj(0.03)); p.add(Layer::tone(880.0 * vp, 0.035, 0.5).a(0.0008).reps(n, 0.31, 0.06)); p.add(Layer::noise(Bp, 1500.0, 1.2, 0.012, 0.7).reps(n, 0.31, 0.06)); p.add(Layer::tone(150.0, 0.04, 0.6).to(100.0, 0.02).reps(n, 0.31, 0.06)); p }
        Snd::Anvil => { let mut p = world(100, 0.26); p.radius(50.0); let n = 2 + (v as u8 & 1); p.add(Layer::tone(1420.0 * vp, 0.2, 0.7).a(0.0006).reps(n, 0.42, 0.05).rg(0.9)); p.add(Layer::tone(2810.0 * vp, 0.12, 0.5).a(0.0006).reps(n, 0.42, 0.05)); p.add(Layer::tone(3900.0 * vp, 0.07, 0.3).a(0.0005).reps(n, 0.42, 0.05)); p.add(Layer::tone(170.0, 0.04, 0.7).to(110.0, 0.02).reps(n, 0.42, 0.05)); p.add(Layer::noise(Hp, 4500.0, 0.7, 0.008, 0.5).reps(n, 0.42, 0.05)); p.add(Layer::tone(1420.0 * vp, 0.05, 0.25).a(0.0006).reps(n, 0.42, 0.05).at(0.11)); p }
        Snd::Saw => { let mut p = world(80, 0.17); p.radius(30.0); p.add(Layer::noise(Bp, 1700.0 * vp, 1.4, 0.05, 1.0).env(0.05, 0.12, 0.05).trem(55.0, 0.6).reps(4, 0.3, 0.05).cj(0.25)); p.add(Layer::noise(Hp, 3800.0, 0.7, 0.04, 0.3).env(0.05, 0.1, 0.05).reps(4, 0.3, 0.05)); p }
        Snd::Sweep => { let mut p = world(60, 0.13); p.radius(20.0); p.add(Layer::noise(Bp, 3000.0 * vp, 0.8, 0.08, 1.0).env(0.08, 0.06, 0.1).sweep(1700.0, 0.12).reps(3, 0.5, 0.1)); p }
        Snd::Oven => { let mut p = world(70, 0.2); p.radius(20.0); p.add(Layer::osc(Wave::Saw, 180.0 * vp, 0.04, 0.5).to(240.0, 0.1).env(0.02, 0.1, 0.04).trem(41.0, 0.8).filt(Bp, 900.0, 2.5)); p.add(Layer::noise(Lp, 500.0, 0.8, 0.3, 0.7).env(0.15, 0.5, 0.3).trem(6.0, 0.4).at(0.15)); p.add(Layer::noise(Bp, 2100.0, 1.0, 0.006, 0.8).reps(8, 0.1, 0.9).cj(0.6).gj(0.7).at(0.2)); p.add(Layer::tone(200.0, 0.05, 0.8).to(140.0, 0.03).at(1.0)); p.add(Layer::tone(520.0, 0.04, 0.4).a(0.001).at(1.0)); p }
        Snd::Laughter => { let mut p = Patch::new(Bus::Voice, 100, 0.3); p.radius(28.0); let f = [150.0, 215.0, 118.0, 250.0][v] * pitch * r.jit(0.06); let n = 4 + (v as u8 & 1) * 2;
            let vv = Layer::osc(Wave::Saw, f * 1.25, 0.035, 1.0).to(f, 0.04).env(0.012, 0.035, 0.035).reps(n, 0.17, 0.12).rp(0.955).rg(0.9).pj(0.06);
            p.add(vv.filt(Bp, 760.0, 4.0)); p.add(Layer { gain: 0.7, ..vv }.filt(Bp, 1250.0, 5.0)); p.add(Layer { gain: 0.25, ..vv }.filt(Lp, 330.0, 0.8)); p.add(Layer::noise(Bp, 1800.0, 1.2, 0.03, 0.2).a(0.01).reps(n, 0.17, 0.12)); return p; }
        Snd::Song => { // a villager humming the valley tune: four notes of it, a different cut each time
            let mut p = Patch::new(Bus::Voice, 100, 0.26); p.radius(36.0).send(0.15); let f = [196.0, 147.0, 220.0, 165.0][v] * pitch;
            let cuts = [[1.498, 1.26, 1.498, 2.0], [1.888, 1.682, 1.498, 1.498], [1.498, 1.26, 1.122, 1.0], [1.0, 1.26, 1.498, 1.682]][v];
            for (i, m) in cuts.iter().enumerate() {
                let len = if i == 3 { 0.5 } else { 0.26 };
                let vv = Layer::osc(Wave::Saw, f * m, 0.12, 1.0).env(0.06, len, 0.12).vib(5.3, 0.012).at(i as f32 * 0.42);
                p.add(vv.filt(Bp, 520.0, 3.5)); p.add(Layer { gain: 0.35, ..vv }.filt(Bp, 1050.0, 5.0));
            }
            return p; }
        // --- book, paper, wax
        Snd::Quill => { let mut p = ui(0.13); let n = 4 + v as u8; p.add(Layer::noise(Bp, 3600.0 * vp, 1.6, 0.03, 1.0).env(0.012, 0.02, 0.03).reps(n, 0.085, 0.5).cj(0.35).gj(0.4).sweep(4600.0, 0.03)); p.add(Layer::noise(Hp, 6000.0, 0.7, 0.01, 0.3).reps(n, 0.085, 0.5).gj(0.7)); p.add(Layer::tone(900.0, 0.008, 0.15).a(0.001).at(n as f32 * 0.085)); p }
        Snd::Seal => { let mut p = ui(0.24); p.add(Layer::tone(150.0 * vp, 0.06, 1.0).to(85.0, 0.03).a(0.002)); p.add(Layer::noise(Lp, 700.0, 1.0, 0.04, 0.7).a(0.003)); p.add(Layer::tone(330.0, 0.04, 0.3).to(520.0, 0.06).a(0.02).at(0.09)); p.add(Layer::noise(Bp, 1500.0, 1.5, 0.03, 0.25).a(0.02).at(0.1)); p.add(Layer::tone(1320.0 * vp, 0.25, 0.12).fm(2.0, 0.6, 0.1).a(0.004).at(0.16)); p }
        Snd::SignCreak => { let mut p = ui(0.15); p.add(Layer::osc(Wave::Saw, 190.0 * vp, 0.06, 0.8).to(250.0 * vp, 0.15).env(0.04, 0.16, 0.06).trem(29.0 * r.jit(0.15), 0.85).filt(Bp, 1150.0, 3.5)); p.add(Layer::osc(Wave::Saw, 240.0 * vp, 0.06, 0.6).to(180.0 * vp, 0.12).env(0.04, 0.12, 0.06).trem(33.0, 0.85).filt(Bp, 1300.0, 3.5).at(0.3)); p.add(Layer::tone(380.0, 0.03, 0.3).a(0.001).at(0.52)); p }
        Snd::Paper => { let mut p = ui(0.15); p.add(Layer::noise(Bp, 3000.0 * vp, 0.9, 0.02, 1.0).env(0.01, 0.01, 0.025).reps(2 + (v as u8 & 1), 0.05, 0.6).cj(0.4).gj(0.4)); p.add(Layer::noise(Hp, 5500.0, 0.7, 0.012, 0.5).reps(3, 0.035, 0.7).gj(0.6)); p.add(Layer::noise(Lp, 500.0, 0.8, 0.02, 0.3).at(0.06)); p }
        Snd::BookOpen | Snd::BookClose => { let op = s == Snd::BookOpen; let mut p = ui(0.22);
            if op { p.add(Layer::osc(Wave::Saw, 120.0 * vp, 0.04, 0.3).to(170.0, 0.1).env(0.03, 0.08, 0.04).trem(31.0, 0.8).filt(Bp, 800.0, 2.5)); p.add(Layer::noise(Bp, 1800.0, 0.9, 0.06, 0.8).env(0.05, 0.03, 0.06).sweep(4200.0, 0.07).at(0.05)); p.add(Layer::noise(Lp, 400.0, 0.8, 0.03, 0.5).at(0.18)); }
            else { p.add(Layer::noise(Bp, 3500.0, 0.9, 0.03, 0.6).env(0.03, 0.01, 0.03).sweep(1500.0, 0.04)); p.add(Layer::tone(130.0 * vp, 0.07, 1.0).to(80.0, 0.03).a(0.002).at(0.07)); p.add(Layer::noise(Lp, 600.0, 0.8, 0.04, 0.8).at(0.07)); p.add(Layer::noise(Hp, 4000.0, 0.7, 0.01, 0.2).at(0.07)); }
            p }
        // --- moments (the tune itself comes from the music engine; these are the body of the event)
        Snd::Gift => { let mut p = Patch::new(Bus::Ui, 250, 0.2); p.send(0.5); p.add(Layer::noise(Bp, 600.0, 3.0, 0.5, 0.25).env(0.5, 0.1, 0.5).sweep(5000.0, 0.6)); p.add(Layer::tone(73.4, 0.5, 0.6).env(0.3, 0.3, 0.5)); p.add(Layer::tone(2349.0 * vp, 0.1, 0.25).fm(3.01, 1.0, 0.05).a(0.003).reps(9, 0.07, 0.4).rp(1.06).pj(0.05).rg(0.92).at(0.35)); p.add(Layer::noise(Hp, 7000.0, 0.7, 0.4, 0.06).env(0.4, 0.2, 0.4).at(0.3)); p }
        Snd::SleepIn => { let mut p = Patch::new(Bus::Ui, 240, 0.16); p.send(0.4); p.add(Layer::noise(Bp, 1200.0, 1.5, 0.6, 0.5).env(0.5, 0.3, 0.7).sweep(300.0, 0.8)); p.add(Layer::tone(110.0, 0.6, 0.6).env(0.6, 0.3, 0.7)); p.add(Layer::tone(165.0, 0.5, 0.3).env(0.8, 0.2, 0.6)); p }
        Snd::Wake => { let mut p = Patch::new(Bus::Ui, 240, 0.14); p.send(0.4); p.add(Layer::noise(Bp, 500.0, 1.5, 0.4, 0.5).env(0.5, 0.2, 0.4).sweep(2600.0, 0.6)); p.add(Layer::tone(294.0, 0.5, 0.4).env(0.4, 0.2, 0.5)); p.add(Layer::tone(441.0, 0.5, 0.3).env(0.6, 0.2, 0.5)); p.add(Layer::tone(3300.0, 0.03, 0.3).to(4100.0, 0.02).a(0.006).reps(4, 0.13, 0.3).pj(0.2).at(0.7)); p }
        _ => { let mut p = world(60, 0.1); p.add(Layer::tone(660.0 * vp, 0.04, 1.0).a(0.004)); p.add(Layer::tone(1320.0 * vp, 0.02, 0.2).a(0.004)); p }
    };
    pa.pitch(pitch);
    pa
}
