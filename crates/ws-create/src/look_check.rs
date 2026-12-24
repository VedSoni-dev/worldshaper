//! Does it look right? Silhouette, contrast against grass, snow and night, not a twin of something that exists,
//! the colours that were named, a sane size. Pure: colours are compared in Oklab. Fixes live in `repair.rs`.
use crate::{color, make, promise::{Fault, Verdict}};
use ws_types::*;
use Prop as P;

/// Least Oklab distance from the ground for a thing to read against it.
pub const GROUND_GAP: f32 = 0.11;
/// Lightness below which a thing with no light of its own is lost at night.
pub const NIGHT_L: f32 = 0.27;
/// Two looks closer than this (base) with the same pattern and shape are twins.
pub const TWIN_GAP: f32 = 0.04;

pub fn grass(reg: &Registry) -> u32 { reg.block_by_key(sym!("meadow_turf")).map(|b| if b.look.top != 0 { b.look.top } else { b.look.base }).unwrap_or(0x7E9A5B) }
pub fn snow(reg: &Registry) -> u32 { reg.block_by_key(sym!("snow")).map(|b| b.look.base).unwrap_or(0xE8EEF2) }

fn glow(c: &Creation) -> u8 { let g = make::props(c).get(P::Glow); if let Creation::Species(d) = c && d.body.glow_eyes { g.max(20) } else { g } }
/// How far a look stands from a ground colour: the base carries it, a strong accent helps.
pub fn gap(l: Look, ground: u32) -> f32 { color::dist(l.base, ground).max(color::dist(l.accent, ground) * (l.contrast.min(100) as f32 / 100.0) * 0.7) }

/// The closest existing thing of the same kind by look, and how close (smaller = more alike).
pub fn twin(c: &Creation, reg: &Registry) -> Option<(Thing, f32)> {
    let me = c.thing(); let l = make::look(c);
    let score = |o: Look| color::dist(l.base, o.base) + 0.5 * color::dist(l.accent, o.accent) + if l.pattern == o.pattern { 0.0 } else { 0.05 };
    let mut best: Option<(Thing, f32)> = None;
    let mut see = |t: Thing, s: f32| if t != me && best.is_none_or(|b| s < b.1 || (s == b.1 && t < b.0)) { best = Some((t, s)); };
    match c {
        Creation::Block(d) => for o in reg.blocks.iter().skip(1).filter(|o| o.key.is_some() && o.shape == d.shape) { see(Thing::block(o.key), score(o.look)); },
        Creation::Item(d) => for o in reg.items.iter().filter(|o| o.role == d.role && o.icon == d.icon) { see(Thing::item(o.key), score(o.look)); },
        Creation::Species(d) => for o in reg.species.iter().filter(|o| o.body.plan == d.body.plan) {
            let b = (&d.body, &o.body);
            let shape = (b.0.wings != b.1.wings) as u8 + (b.0.horns.min(1) != b.1.horns.min(1)) as u8 + (b.0.spikes != b.1.spikes) as u8 + (b.0.shell != b.1.shell) as u8 + (b.0.mane != b.1.mane) as u8 + (b.0.eyes != b.1.eyes) as u8 + (b.0.glow_eyes != b.1.glow_eyes) as u8
                + (b.0.leg_pct.abs_diff(b.1.leg_pct) >= 30) as u8 + (b.0.tail_pct.abs_diff(b.1.tail_pct) >= 40) as u8 + (b.0.head_pct.abs_diff(b.1.head_pct) >= 30) as u8 + (d.props.get(P::Size).abs_diff(o.props.get(P::Size)) >= 15) as u8;
            see(Thing::creature(o.key), score(o.look) + shape as f32 * 0.03);
        },
        Creation::Spell(d) => for o in reg.spells.iter().filter(|o| o.form == d.form) { see(Thing::spell(o.key), color::dist(d.color, o.color) + if o.verb == d.verb && o.subject == d.subject { 0.0 } else { 0.1 }); },
        Creation::Building(_) => {}
    }
    best
}

/// One look check. `colours` are the colours the words named.
pub fn check(c: &Creation, fault: Fault, colours: &[u32], reg: &Registry) -> Verdict {
    let l = make::look(c); let g = glow(c);
    let broken = |s: &str| Verdict::Broken(s.to_string());
    match fault {
        Fault::Silhouette => match c {
            Creation::Species(d) => {
                let b = &d.body;
                let legless = matches!(b.plan, BodyPlan::Fish | BodyPlan::Serpent | BodyPlan::Blob | BodyPlan::Wisp | BodyPlan::Ray);
                if b.neck_pct < 20 || b.head_pct < 20 || b.girth_pct < 20 || (!legless && b.leg_pct < 20) { return broken("part of its body shrank to nothing"); }
                if b.head_pct > 220 || b.girth_pct > 230 || b.neck_pct > 240 || b.leg_pct > 240 { return broken("its proportions ran away"); }
                if color::dist(l.base, l.accent) < 0.05 || l.contrast < 12 { return broken("its markings do not show"); }
                Verdict::Kept
            }
            Creation::Block(_) | Creation::Item(_) => if l.pattern != Pattern::Flat && (color::dist(l.base, l.accent) < 0.035 || l.contrast < 8) { broken("its surface is one flat colour") } else { Verdict::Kept },
            _ => Verdict::Kept,
        },
        Fault::Grass => if g >= 30 || gap(l, grass(reg)) >= GROUND_GAP { Verdict::Kept } else { broken("it is the colour of the grass") },
        Fault::Snow => if g >= 30 || gap(l, snow(reg)) >= GROUND_GAP { Verdict::Kept } else { broken("it disappears on snow") },
        Fault::Night => { let lit = color::lightness(l.base).max(color::lightness(l.accent) - 0.12); if g >= 12 || lit >= NIGHT_L || matches!(c, Creation::Spell(_)) && color::lightness(l.base) >= 0.2 { Verdict::Kept } else { broken("it is too dark to see at night") } }
        Fault::Twin => match twin(c, reg) { Some((t, s)) if s < TWIN_GAP => Verdict::Broken(format!("it looks just like {}", reg.name(t).to_lowercase())), _ => Verdict::Kept },
        Fault::Words => { for col in colours { if crate::promise::holds(&crate::promise::Check::Colour(*col), c, reg) != Some(Verdict::Kept) { return broken("a colour you named does not show"); } } Verdict::Kept }
        Fault::Size => match c {
            Creation::Species(d) => { let s = d.props.get(P::Size); if s > 96 { broken("it is too big to walk the valley") } else if s > 0 && s < 3 { broken("it is too small to see") } else { Verdict::Kept } }
            Creation::Building(d) => { let n: usize = d.layers.iter().flat_map(|l| l.iter()).map(|r| r.bytes().filter(|b| *b != b'.').count()).sum(); if n < 4 { broken("there is almost nothing of it") } else if d.size.0 > 40 || d.size.1 > 40 || d.size.2 > 40 { broken("it is too large to raise") } else { Verdict::Kept } }
            Creation::Item(d) => if d.reach_dm > 60 || d.reach_dm < 10 { broken("its reach is off") } else { Verdict::Kept },
            _ => Verdict::Kept,
        },
    }
}
