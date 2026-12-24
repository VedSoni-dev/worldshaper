//! The trials: one tour per kind of thing (what the visitor does to it, in which order), the reading of the log
//! against each promise, and the wild run that measures what it does to animals, crops and a house.
use super::arena::{self, Ctx, Lab, Obs, Role, Seen, Stim, C, G};
use crate::{ops, world::World};
use glam::Vec3;
use std::sync::Arc;
use ws_create::{acts::{Act, When}, make, promise::{Check, Deed, Facet, Promise, Risk, Verdict, Whom}, repair};
use ws_types::*;

/// Which moments a trial has to stage, from the promises and from the thing's own rules.
#[derive(Clone, Default, Debug)]
pub struct Needs { pub whens: Vec<When>, pub folk: bool, /** something happens when it strikes */ pub strikes: bool }
impl Needs {
    pub fn of(c: &Creation, promises: &[Promise]) -> Needs {
        let mut n = Needs::default();
        let mut add = |w: When| if !n.whens.contains(&w) { n.whens.push(w); };
        for p in promises { if let Check::Deed(d) = &p.check { for w in &d.whens { add(*w); } if d.whom == Whom::Folk || matches!(d.act, Act::Cheer | Act::Scare | Act::Anger | Act::Sadden | Act::Awe | Act::Halo | Act::Haunt | Act::Sing | Act::Howl) { n.folk = true; } } }
        n.strikes = make::rules(c).iter().any(|r| matches!(r.on, Trigger::Strikes { .. }));
        for r in make::rules(c) { if let Some(d) = ws_create::promise::deed_of(r) { for w in d.whens { add(w); } } if r.effects.iter().any(|e| matches!(e, Effect::Feel { .. })) { n.folk = true; } }
        n
    }
    fn has(&self, w: &[When]) -> bool { self.whens.iter().any(|x| w.contains(x)) }
    fn dark(&self) -> bool { self.has(&[When::Night, When::Dark, When::Dusk, When::Midnight, When::Moonrise]) }
    fn day_marks(&self) -> bool { self.has(&[When::Dawn, When::Day, When::Noon, When::Lit]) }
}

/// What the trial measured besides the log.
#[derive(Clone, Default, Debug)]
pub struct Facts {
    pub ran: bool, pub lived: bool, pub died_of: Option<DamageKind>, pub walked: f32, pub air: u32, pub was_hurt: bool, pub reacted: bool, pub killed: bool,
    pub struck: bool, pub digs: bool, pub fed: bool, pub guard: bool, pub cast: bool, pub cast_seen: bool, pub placed: bool, pub stayed: bool,
    /// The light a block gives where it stands at night, 0..=15.
    pub night_light: u8,
}

fn at(dx: i32, dy: i32, dz: i32) -> BlockPos { BlockPos::new(C.0 + dx, G + 1 + dy, C.1 + dz) }
fn feet(p: BlockPos) -> Vec3 { Vec3::new(p.x as f32 + 0.5, p.y as f32, p.z as f32 + 0.5) }

/// Touch, use, strike: the part of a tour that repeats by night and in weather.
fn hands_on(lab: &mut Lab, kind: ThingKind, short: bool) {
    lab.revive(); lab.gather(); lab.wound(); lab.rest();
    match kind {
        ThingKind::Creature => {
            lab.ctx.stim = Stim::Touch; for _ in 0..if short { 10 } else { 16 } { let p = lab.sub_pos() + Vec3::new(0.12, 0.0, 0.08); lab.stand(p, None); lab.tick(); }
            lab.revive(); lab.rest(); lab.ctx.stim = Stim::Use; for _ in 0..if short { 1 } else { 2 } { lab.face(1.9); lab.tick(); lab.face(1.9); lab.act(Command::Use); lab.run(5); }
            lab.rest(); lab.ctx.stim = Stim::Hit; for _ in 0..if short { 1 } else { 3 } { lab.face(1.8); lab.tick(); lab.face(1.8); lab.act(Command::Attack); lab.run(9); if lab.sub().is_none_or(|e| e.brain.state == crate::entity::State::Dead) { break; } }
        }
        ThingKind::Block => {
            let solid = lab.cells.first().is_some_and(|c| lab.w.solid(*c));
            lab.ctx.stim = Stim::Touch; let top = feet(at(0, if solid { 1 } else { 0 }, 0)); for _ in 0..if short { 10 } else { 16 } { lab.stand(top, None); lab.tick(); }
            lab.heal_you();
            let look = at(1, 0, 0).center(); let from = feet(at(3, 0, 0)) + Vec3::new(0.2, 0.0, 0.0);
            lab.rest(); lab.ctx.stim = Stim::Use; lab.stand(from, Some(look)); lab.tick(); lab.act(Command::Use); lab.run(5);
            lab.rest(); lab.ctx.stim = Stim::Hit; lab.stand(from, Some(look)); lab.tick(); lab.act(Command::Dig(true)); lab.run(if short { 4 } else { 8 }); lab.act(Command::Dig(false)); lab.run(4);
        }
        ThingKind::Item => {
            let me = feet(at(0, 0, 0)); lab.stand(me, Some(at(1, -1, 1).center())); lab.ctx.stim = Stim::Use; lab.act(Command::Use); lab.run(6);
            let b = lab.bring_beast((0, -2)); if let Some(e) = lab.w.ents.get_mut(b) { let p = feet(at(0, 0, -2)); e.pos = p; e.prev = p; e.vel = Vec3::ZERO; } let tp = lab.w.ents.get(b).map(|e| e.center()).unwrap_or(me);
            lab.ctx.stim = Stim::Strike; lab.stand(me, Some(tp)); lab.tick(); lab.act(Command::Attack); lab.run(8);
        }
        _ => {}
    }
    lab.heal_you(); lab.park();
}

fn night_and_weather(lab: &mut Lab, n: &Needs, kind: ThingKind) {
    if n.folk && (n.dark() || n.day_marks()) { lab.bring_folk((-3, 3)); }
    if n.dark() {
        lab.ctx.stim = Stim::Idle;
        for (ph, w) in [(Phase::Dusk, When::Dusk), (Phase::Night, When::Night), (Phase::Moonrise, When::Moonrise), (Phase::Midnight, When::Midnight)] { lab.rest(); lab.pass(ph, if ph == Phase::Night || n.has(&[w]) { 45 } else { 8 }); }
        hands_on(lab, kind, true);
        lab.ctx.stim = Stim::Idle; lab.run(20);
    }
    if n.dark() || n.day_marks() { lab.ctx.stim = Stim::Idle; for ph in [Phase::Dawn, Phase::Day, Phase::Noon] { lab.rest(); lab.revive(); if n.day_marks() || ph == Phase::Dawn { lab.pass(ph, if ph == Phase::Noon && n.has(&[When::Noon]) || ph == Phase::Dawn && n.has(&[When::Dawn]) { 45 } else { 10 }); } } lab.morning(); }
    for (w, k) in [(When::Rain, WeatherKind::Rain), (When::Storm, WeatherKind::Storm), (When::Snow, WeatherKind::Snow), (When::Fog, WeatherKind::Fog)] {
        if !n.has(&[w]) && !(w == When::Rain && n.has(&[When::Wet])) { continue; }
        lab.rest(); lab.ctx.stim = Stim::Idle; lab.weather(k, 45); hands_on(lab, kind, true); lab.ctx.stim = Stim::Idle; lab.run(10);
    }
    if lab.ctx.weather != WeatherKind::Clear { lab.weather(WeatherKind::Clear, 4); }
}

/// The whole trial of one thing. `c` is the eager copy, already registered in the lab's world.
pub fn tour(lab: &mut Lab, c: &Creation, n: &Needs) -> Facts {
    let mut f = Facts { ran: true, ..Default::default() };
    lab.dress_stage(); lab.cast_prey(c);
    match c {
        Creation::Species(d) => {
            lab.ctx.stim = Stim::Made;
            if !lab.place_creature(d.key, 1) { f.ran = false; return f; }
            lab.park(); lab.run(8);
            lab.ctx.stim = Stim::Idle; lab.run(if n.has(&[When::Alone]) { 90 } else { 70 }); lab.rest();
            let hp0 = lab.sub().map(|e| (e.hp, e.hp_max));
            f.lived = hp0.is_some_and(|(hp, max)| hp * 2 >= max);
            if !f.lived { f.died_of = lab.log.iter().rev().find_map(|o| if let Seen::Hurt { who: Role::Subject, kind, .. } = o.seen { Some(kind) } else { None }); }
            lab.ctx.stim = Stim::Seen; for _ in 0..9 { lab.face(4.5); lab.run(5); }
            // it may have been busy eating or asleep: then it is told to go somewhere
            if lab.walked < 1.0 && lab.air < 10 && let Some(id) = lab.subs.first().copied() { for d in [(5, 0), (-2, 2)] { lab.revive(); let to = BlockPos::from_vec(lab.sub_pos()).offset(d.0, 0, d.1); crate::creatures::set_goal(&mut lab.w, id, GoalKind::Seek, EntityId::NONE, to, 60, 100); lab.park(); lab.run(45); if lab.walked >= 1.0 { break; } } }
            let walked_free = lab.walked;
            hands_on(lab, ThingKind::Creature, false);
            f.was_hurt = lab.log.iter().any(|o| o.ctx.stim == Stim::Hit && matches!(o.seen, Seen::Hurt { who: Role::Subject, .. }));
            let moved_after = lab.walked - walked_free;
            f.reacted = moved_after > 1.0 || lab.log.iter().any(|o| o.ctx.stim == Stim::Hit && matches!(o.seen, Seen::Goal { who: Role::Subject, goal: GoalKind::Flee | GoalKind::Attack, .. } | Seen::Hurt { who: Role::You, .. } | Seen::Jumped { who: Role::Subject } | Seen::Exploded | Seen::Born { .. }));
            lab.revive();
            if n.has(&[When::Weak]) && let Some(id) = lab.subs.first().copied() { if let Some(e) = lab.w.ents.get_mut(id) { e.hp = (e.hp_max / 4).max(2); } lab.rest(); lab.ctx.stim = Stim::Hit; lab.tick(); lab.w.hurt(id, 1, DamageKind::Blunt, EntityId::PLAYER); lab.run(12); lab.heal_you(); lab.park(); }
            night_and_weather(lab, n, ThingKind::Creature);
            for (w, flag, stim) in [(When::Wet, Flag::Wet, Stim::Wet), (When::Burning, Flag::Burning, Stim::Burning), (When::Charged, Flag::Charged, Stim::Charged)] {
                if !n.has(&[w]) { continue; }
                lab.revive(); lab.gather(); lab.ctx.stim = stim;
                if let Some(id) = lab.subs.first().copied() { let pos = lab.w.ents.get(id).map(|e| e.block_pos()); if let (Some(e), Some(p)) = (lab.w.ents.get_mut(id), pos) { e.flags |= flag as u8; crate::rules::fire(&mut lab.w, crate::rules::Fire::new(&Trigger::FlagSet(flag), crate::rules::Host::Entity(id), p)); } }
                lab.run(24);
            }
            lab.revive(); lab.gather(); lab.ctx.stim = Stim::Company; lab.park();
            let s = lab.sub_pos(); let near = (((s.x - C.0 as f32) as i32).clamp(-6, 6), ((s.z - C.1 as f32) as i32).clamp(-6, 6));
            lab.bring_beast((near.0 + 2, near.1 - 2)); if n.folk { lab.bring_folk((near.0 - 2, near.1 + 3)); }
            if let Some(gem) = ["wen", "bellmetal", "keening"].iter().map(|k| Thing::item(Sym::new(k))).find(|t| lab.w.reg.exists(*t)) { lab.w.drop_item(s + Vec3::new(1.5, 0.3, 1.5), ItemStack::new(gem, 1), Vec3::ZERO); }
            lab.wound(); lab.rest(); lab.run(80); lab.revive();
            // one that does something with its bite or blow gets to land one
            if n.strikes && let Some(id) = lab.subs.first().copied() { lab.rest(); let b = lab.bring_beast((near.0 + 1, near.1)); let bp = lab.w.ents.get(b).map(|e| e.block_pos()).unwrap_or_default(); lab.wound(); crate::creatures::set_goal(&mut lab.w, id, GoalKind::Attack, b, bp, 200, 120); for _ in 0..90 { lab.tick(); if lab.w.ents.get(b).is_none_or(|e| e.hp * 10 < e.hp_max * 5) { break; } } lab.run(4); }
            if n.has(&[When::Kills]) && let (Some(id), true) = (lab.subs.first().copied(), !lab.beast.is_none()) {
                lab.ctx.stim = Stim::Kill; let b = lab.beast; if let Some(e) = lab.w.ents.get_mut(b) { e.hp = 1; }
                let bp = lab.w.ents.get(b).map(|e| e.block_pos()).unwrap_or_default();
                crate::creatures::set_goal(&mut lab.w, id, GoalKind::Attack, b, bp, 300, 100);
                for _ in 0..140 { lab.tick(); if lab.w.ents.get(b).is_none_or(|e| !e.alive || e.brain.state == crate::entity::State::Dead) { break; } }
                lab.run(12);
            }
            f.walked = lab.walked; f.air = lab.air;
            lab.revive(); lab.rest(); lab.ctx.stim = Stim::Death;
            for _ in 0..3 { let Some(id) = lab.subs.first().copied().filter(|id| lab.w.ents.get(*id).is_some_and(|e| e.brain.state != crate::entity::State::Dead)) else { break }; lab.w.hurt(id, 30_000, DamageKind::Blunt, EntityId::PLAYER); lab.run(12); }
            lab.run(18);
            f.killed = lab.log.iter().any(|o| matches!(o.seen, Seen::Died { who: Role::Subject } | Seen::Gone { who: Role::Subject } | Seen::Turned { who: Role::Subject })) || lab.sub().is_none();
        }
        Creation::Block(d) => {
            // one by the visitor's own hand, the rest of the patch by the trial
            lab.ctx.stim = Stim::Made;
            let t = Thing::block(d.key); lab.subject = t;
            lab.hold(t, 4);
            let stand = feet(at(4, 0, 0)); lab.stand(stand, Some(Vec3::new(C.0 as f32 + 2.5, G as f32 + 1.0, C.1 as f32 + 0.5))); lab.tick();
            lab.act(Command::Place); lab.run(3);
            let id = lab.w.reg.block_id(d.key);
            f.placed = lab.w.block(at(2, 0, 0)) == id || (-1..=1).any(|dy| (1..=3).any(|dx| lab.w.block(at(dx, dy, 0)) == id));
            if !lab.place_block(d.key, 1) { f.ran = false; return f; }
            lab.park(); lab.run(10);
            lab.ctx.stim = Stim::Idle; lab.run(70);
            hands_on(lab, ThingKind::Block, false);
            night_and_weather(lab, n, ThingKind::Block);
            if n.dark() || d.props.get(Prop::Glow) > 0 { let was = lab.w.time.clock; { let t = lab.w.time.day_len() * 3 / 4; crate::time::set_clock(&mut lab.w, t); } lab.run(3); f.night_light = [at(0, 1, 0), at(2, 0, 1), at(0, 0, 2)].iter().map(|p| lab.w.light_at(*p)).max().unwrap_or(0); crate::time::set_clock(&mut lab.w, was); lab.run(2); }
            for (w, flag, stim) in [(When::Wet, Flag::Wet, Stim::Wet), (When::Burning, Flag::Burning, Stim::Burning), (When::Charged, Flag::Charged, Stim::Charged)] {
                if !n.has(&[w]) { continue; }
                lab.ctx.stim = stim; let p = at(0, 0, 0); let cell = lab.w.get_cell(p);
                if cell.block() == id { if flag == Flag::Burning && crate::natives::ignite(&mut lab.w, p, EntityId::PLAYER) {} else { lab.w.set_cell(p, cell.set_flag(flag, true)); } }
                lab.run(24);
            }
            lab.ctx.stim = Stim::Company; let solid = d.props.get(Prop::Solid) >= 50;
            let b = lab.bring_beast((0, 0)); if let Some(e) = lab.w.ents.get_mut(b) { let p = feet(at(0, if solid { 1 } else { 0 }, 0)); e.pos = p; e.prev = p; }
            if n.folk { lab.bring_folk((-2, 3)); }
            lab.wound(); lab.rest(); lab.run(60);
            lab.rest(); lab.ctx.stim = Stim::Break;
            let target = [at(2, 0, 0), at(1, 0, 1), at(0, 0, 0)].into_iter().find(|p| lab.w.block(*p) == id);
            if let Some(p) = target { crate::player::break_block(&mut lab.w, p, true, EntityId::PLAYER); }
            lab.run(24);
            lab.rescan_now();
            let forms: Vec<BlockId> = [Form::Burnt, Form::Melted, Form::Frozen, Form::Soaked, Form::Dried, Form::Grown, Form::Withered, Form::Rotted].iter().map(|x| lab.w.reg.form(id, *x)).filter(|b| !b.is_air()).collect();
            f.stayed = lab.count_block(id) > 0 || forms.iter().any(|b| lab.count_block(*b) > 0);
        }
        Creation::Item(d) => {
            let t = Thing::item(d.key);
            lab.hold(t, 6);
            let me = feet(at(0, 0, 0)); let b = lab.bring_beast((0, -2));
            let aim = |lab: &mut Lab| { if let Some(e) = lab.w.ents.get_mut(b) { let p = feet(at(0, 0, -2)); e.pos = p; e.prev = p; e.vel = Vec3::ZERO; } let tp = lab.w.ents.get(b).map(|e| e.center()).unwrap_or(me); lab.stand(me, Some(tp)); };
            lab.ctx.stim = Stim::Idle; aim(lab); lab.wound(); lab.run(50);
            lab.rest(); lab.ctx.stim = Stim::Use; aim(lab); lab.tick(); aim(lab); lab.act(Command::Use); lab.run(8);
            lab.stand(me, Some(at(1, -1, 1).center())); lab.tick(); lab.act(Command::Use); lab.run(8);
            lab.rest(); lab.wound(); lab.ctx.stim = Stim::Strike;
            let hp0 = lab.w.ents.get(b).map(|e| e.hp).unwrap_or(0);
            for _ in 0..3 { aim(lab); lab.tick(); aim(lab); lab.act(Command::Attack); lab.run(9); }
            f.struck = lab.log.iter().any(|o| o.ctx.stim == Stim::Strike && matches!(o.seen, Seen::Hurt { who: Role::Beast, .. })) || lab.w.ents.get(b).is_none_or(|e| e.hp < hp0);
            let st = lab.w.inv.slots[0].clone();
            let bare = |w: &World, k: &str| crate::player::dig_ticks(w, w.reg.block_id(Sym::new(k)), None).map(|x| x.0).unwrap_or(u16::MAX);
            let with = |w: &World, k: &str| crate::player::dig_ticks(w, w.reg.block_id(Sym::new(k)), Some(&st)).map(|x| x.0).unwrap_or(u16::MAX);
            f.digs = ["stone", "loam", "paleleaf_log", "tall_grass"].iter().any(|k| with(&lab.w, k) < bare(&lab.w, k));
            if d.role == ItemRole::Food || d.props.get(Prop::Edible) > 0 || d.props.get(Prop::Healing) > 0 {
                lab.rest(); lab.ctx.stim = Stim::Eat; lab.w.player.food = crate::player::FULL / 2; lab.w.player.hp = lab.w.player.hp_max / 2;
                let (food0, hp0) = (lab.w.player.food, lab.w.player.hp);
                lab.tick(); lab.act(Command::Eat { slot: 0 }); lab.run(34);
                f.fed = lab.w.player.food > food0 || lab.w.player.hp > hp0 || lab.w.inv.slots[0].count < 6;
                lab.heal_you();
            }
            if d.slot != ArmorSlot::None || matches!(d.role, ItemRole::Armor | ItemRole::Shield) {
                lab.rest(); lab.ctx.stim = Stim::Wear; let g0 = { let was = std::mem::take(&mut lab.w.inv.slots[0]); let g = crate::player::guard(&lab.w); lab.w.inv.slots[0] = was; g };
                lab.act(Command::Equip { slot: 0 }); lab.run(50);
                f.guard = crate::player::guard(&lab.w) > g0;
                if lab.w.inv.slots[0].is_empty() { lab.w.inv.slots[0] = ItemStack::new(t, 1); lab.w.inv.touch(); }
            }
            lab.ctx.stim = Stim::Idle; aim(lab);
            night_and_weather(lab, n, ThingKind::Item);
        }
        Creation::Spell(d) => {
            let mut s = d.clone(); ws_create::magic::compile(&mut s);
            ops::learn_spell(&mut lab.w, s);
            let me = feet(at(0, 0, 0)); let b = lab.bring_beast((0, -4)); if n.folk { lab.bring_folk((2, -4)); }
            lab.ctx.stim = Stim::Idle; lab.stand(me, None); lab.run(6);
            lab.ctx.stim = Stim::Cast;
            let before = lab.log.len(); let clears = d.rules.iter().any(|r| r.effects.iter().any(|e| matches!(e, Effect::Weather { kind: WeatherKind::Clear, .. })));
            for round in 0..3 {
                if clears { crate::time::set_weather(&mut lab.w, WeatherKind::Rain, 4000); lab.ctx.weather = WeatherKind::Rain; lab.run(2); }
                lab.master(); lab.wound(); lab.rest();
                if let Some(e) = lab.w.ents.get_mut(b) { let p = feet(at(0, 0, -4)); e.pos = p; e.prev = p; e.vel = Vec3::ZERO; }
                let tp = if round == 1 { at(-3, 0, 1).center() } else { lab.w.ents.get(b).map(|e| e.center()).unwrap_or(me) };
                lab.stand(me, Some(tp)); lab.tick(); lab.stand(me, Some(tp));
                lab.act(Command::Cast { spell: d.key }); lab.run(24);
                let mut wait = 0; while lab.w.player.spell_cd > 0 && wait < 120 { lab.tick(); wait += 1; }
                lab.heal_you();
            }
            f.cast = lab.log[before..].iter().any(|o| matches!(o.seen, Seen::Cast { .. }));
            f.cast_seen = lab.log[before..].iter().any(|o| matches!(o.seen, Seen::Hurt { .. } | Seen::Healed { .. } | Seen::Flag { .. } | Seen::Prop { .. } | Seen::Goal { .. } | Seen::Mood { .. } | Seen::Jumped { .. } | Seen::Tossed { .. } | Seen::Shoved { .. } | Seen::Turned { .. } | Seen::Exploded | Seen::Ignited | Seen::Cell { .. } | Seen::CellFlag { .. } | Seen::CellLevel { .. } | Seen::Weather(_) | Seen::Born { .. } | Seen::Drop(_) | Seen::SpellShow | Seen::Died { .. }));
            lab.ctx.stim = Stim::Idle;
            night_and_weather(lab, n, ThingKind::Spell);
        }
        Creation::Building(_) => {}
    }
    f
}

// ---------------------------------------------------------------- reading the log

fn when_ok(w: When, c: &Ctx) -> bool {
    use When::*;
    let weather_stim = c.weather != WeatherKind::Clear;
    match w {
        Touched => matches!(c.stim, Stim::Touch | Stim::Company), Hit => matches!(c.stim, Stim::Hit | Stim::Strike), Hurt | Weak => !matches!(c.stim, Stim::Idle | Stim::Made | Stim::Seen), Used => matches!(c.stim, Stim::Use | Stim::Cast | Stim::Strike), Eaten => matches!(c.stim, Stim::Eat | Stim::Use),
        Dies => matches!(c.stim, Stim::Death | Stim::Break | Stim::Hit | Stim::Kill | Stim::Burning | Stim::Wet), Made => c.stim == Stim::Made, Kills => c.stim == Stim::Kill, Sees | Near => matches!(c.stim, Stim::Seen | Stim::Touch | Stim::Use | Stim::Hit | Stim::Company | Stim::Kill | Stim::Strike | Stim::Cast),
        Night | Dark => c.night, Dusk => c.phase == Some(Phase::Dusk), Dawn => c.phase == Some(Phase::Dawn), Noon => c.phase == Some(Phase::Noon), Midnight => c.phase == Some(Phase::Midnight), Moonrise => c.phase == Some(Phase::Moonrise) || c.night,
        Day | Lit => !c.night, Rain => c.weather == WeatherKind::Rain, Storm => c.weather == WeatherKind::Storm, Snow => c.weather == WeatherKind::Snow, Fog => c.weather == WeatherKind::Fog, Clear => !weather_stim,
        Wet => c.stim == Stim::Wet || c.weather == WeatherKind::Rain, Burning => c.stim == Stim::Burning, Charged => c.stim == Stim::Charged || c.weather == WeatherKind::Storm,
        Alone => matches!(c.stim, Stim::Idle | Stim::Made | Stim::Seen), Hears | Deep | High | Always => true,
    }
}
fn who_ok(whom: Whom, r: Role) -> bool { match whom { Whom::Any | Whom::Blocks => r != Role::Subject && r != Role::Nobody, Whom::You => r == Role::You, Whom::Folk => r == Role::Folk, Whom::Beasts => matches!(r, Role::Beast | Role::Other), Whom::Itself => r == Role::Subject } }

/// Does this observation show the act happening to the right one?
fn shows(act: Act, s: &Seen, whom: Whom, subject: Thing, reg: &Registry) -> bool {
    use Act::*;
    let ok = |r: Role| who_ok(whom, r);
    let other = |r: Role| if whom == Whom::Itself { r == Role::Subject } else { ok(r) };
    let form = |from: BlockId, to: BlockId, f: Form| !from.is_air() && reg.form(from, f) == to && from != to;
    let me = if subject.kind == ThingKind::Block { reg.block_id(subject.key) } else { BlockId::AIR };
    let fx = |names: &[&str]| matches!(s, Seen::Fx(f) | Seen::Sound(f) if names.contains(&f.as_str()));
    match act {
        Explode => matches!(s, Seen::Exploded),
        Ignite => matches!(s, Seen::Ignited | Seen::CellFlag { flag: Flag::Burning, on: true }) || matches!(s, Seen::Flag { who, flag: Flag::Burning, on: true } | Seen::Hurt { who, kind: DamageKind::Fire, .. } if other(*who)),
        Freeze => matches!(s, Seen::Hurt { who, kind: DamageKind::Cold, .. } | Seen::Prop { who, prop: Prop::Speed, up: false } if other(*who)) || matches!(s, Seen::Cell { from, to } if form(*from, *to, Form::Frozen)),
        Shock => matches!(s, Seen::CellFlag { flag: Flag::Charged, on: true }) || matches!(s, Seen::Hurt { who, kind: DamageKind::Shock, .. } | Seen::Flag { who, flag: Flag::Charged, on: true } if other(*who)),
        Poison => matches!(s, Seen::Hurt { who, kind: DamageKind::Poison, .. } if other(*who)),
        Heal => matches!(s, Seen::Healed { who } if other(*who)),
        Harm | Thorn => matches!(s, Seen::Hurt { who, by, .. } if other(*who) && *by != Role::You || (other(*who) && subject.kind != ThingKind::Creature)) || matches!(s, Seen::Died { who } if ok(*who)),
        Push => matches!(s, Seen::Shoved { who, toward: false } | Seen::Tossed { who } if other(*who)),
        Launch | Thump => matches!(s, Seen::Tossed { who } if other(*who) || *who == Role::Subject && act == Thump),
        Hop => matches!(s, Seen::Tossed { who: Role::Subject }) || fx(&["squeak"]),
        Pull => matches!(s, Seen::Shoved { who, toward: true } if ok(*who)) || matches!(s, Seen::Goal { who, goal: GoalKind::Follow, .. } if ok(*who)),
        Teleport => matches!(s, Seen::Jumped { who } if other(*who) || *who == Role::Subject),
        Sing => fx(&["glow_motes", "bird", "bell", "chirp"]), Howl => fx(&["howl", "ripple"]), Chime => fx(&["bell", "stars"]), Squeak => fx(&["squeak"]),
        Sparkle => fx(&["stars", "glow_motes", "spark"]), Smoke => fx(&["smoke"]), Steam => fx(&["steam"]),
        Fertilize => matches!(s, Seen::CellLevel { up: true }) || matches!(s, Seen::Cell { from, to } if form(*from, *to, Form::Grown)),
        Spread => matches!(s, Seen::Cell { to, .. } if *to == me && !me.is_air()),
        Bloom => matches!(s, Seen::Cell { to, .. } if *to == me && !me.is_air()) || matches!(s, Seen::Healed { who: Role::Subject }) || fx(&["petals"]),
        Spawn => matches!(s, Seen::Born { .. }), Split => matches!(s, Seen::Born { same: true }), Drop => matches!(s, Seen::Drop(_)),
        Eat => matches!(s, Seen::Cell { from, to } if to.is_air() && reg.bprops(*from).get(Prop::Edible) > 0) || matches!(s, Seen::Goal { who: Role::Subject, goal: GoalKind::Attack | GoalKind::Graze, .. }) || fx(&["eat"]),
        Break | Corrode => matches!(s, Seen::Cell { from, to } if to.is_air() && reg.bprops(*from).get(Prop::Solid) >= 50 && *from != me),
        Steal => matches!(s, Seen::Goal { who: Role::Subject, goal: GoalKind::Take, .. }),
        Follow => matches!(s, Seen::Goal { who: Role::Subject, goal: GoalKind::Follow, .. }),
        Flee => matches!(s, Seen::Goal { who: Role::Subject, goal: GoalKind::Flee, .. }),
        Hunt => if subject.kind == ThingKind::Creature { matches!(s, Seen::Goal { who: Role::Subject, goal: GoalKind::Attack, .. } | Seen::Hurt { by: Role::Subject, .. }) } else { matches!(s, Seen::Hurt { who, .. } if ok(*who)) },
        Guard => matches!(s, Seen::Goal { who: Role::Subject, goal: GoalKind::Guard | GoalKind::Attack, .. }),
        Worship => matches!(s, Seen::Goal { who: Role::Subject, goal: GoalKind::Worship, .. }),
        Melt => matches!(s, Seen::Cell { from, to } if form(*from, *to, Form::Melted) || (to.is_air() && reg.bprops(*from).get(Prop::Meltable) > 0)),
        Wither => matches!(s, Seen::Cell { from, to } if form(*from, *to, Form::Withered) || form(*from, *to, Form::Rotted) || (to.is_air() && reg.bprops(*from).get(Prop::Alive) > 0 && *from != me)),
        Soak => matches!(s, Seen::CellFlag { flag: Flag::Wet, on: true }) || matches!(s, Seen::Flag { who, flag: Flag::Wet, on: true } if other(*who)),
        Douse => matches!(s, Seen::CellFlag { flag: Flag::Burning, on: false } | Seen::Flag { flag: Flag::Burning, on: false, .. }) || fx(&["steam"]),
        Absorb => matches!(s, Seen::CellFlag { flag: Flag::Burning, on: false }) || matches!(s, Seen::Cell { from, to } if to.is_air() && reg.bprops(*from).get(Prop::Fluid) > 0),
        Cheer => matches!(s, Seen::Mood { who, mood: Mood::Joy } if ok(*who)), Anger => matches!(s, Seen::Mood { who, mood: Mood::Anger } if ok(*who)), Sadden => matches!(s, Seen::Mood { who, mood: Mood::Sorrow } if ok(*who)), Awe | Halo => matches!(s, Seen::Mood { who, mood: Mood::Awe } if ok(*who)),
        Scare | Haunt => matches!(s, Seen::Mood { who, mood: Mood::Fear } | Seen::Goal { who, goal: GoalKind::Flee, .. } if ok(*who)),
        Sleep => matches!(s, Seen::Goal { who, goal: GoalKind::Sleep, .. } if ok(*who)),
        Befriend => matches!(s, Seen::Goal { who, goal: GoalKind::Follow, .. } | Seen::Mood { who, mood: Mood::Joy } if ok(*who)),
        Transform => matches!(s, Seen::Turned { .. }) || (subject.kind == ThingKind::Creature && whom != Whom::You && matches!(s, Seen::Gone { who: Role::Subject })) || matches!(s, Seen::Cell { from, to } if (*from == me || whom != Whom::Itself) && !to.is_air() && from != to && !from.is_air() && *to != me),
        Rain => matches!(s, Seen::Weather(WeatherKind::Rain)), Storm => matches!(s, Seen::Weather(WeatherKind::Storm)), Snow => matches!(s, Seen::Weather(WeatherKind::Snow)), Fog => matches!(s, Seen::Weather(WeatherKind::Fog)), Clear => matches!(s, Seen::Weather(WeatherKind::Clear)),
        Trail => matches!(s, Seen::Cell { to, .. } if !to.is_air()) || matches!(s, Seen::Ignited | Seen::CellFlag { flag: Flag::Burning, on: true }), Ooze => matches!(s, Seen::CellFlag { flag: Flag::Wet, on: true }) || fx(&["splash"]),
        Vanish => matches!(s, Seen::Gone { who: Role::Subject }) || (subject.kind == ThingKind::Block && matches!(s, Seen::Cell { from, to } if *from == me && to.is_air())) || fx(&["fizzle"]),
        Die => matches!(s, Seen::Died { who: Role::Subject } | Seen::Gone { who: Role::Subject }), Pack => matches!(s, Seen::Signal),
        Mod(p, v) => matches!(s, Seen::Prop { who, prop, up } if *prop == p && *up == (v > 0) && (other(*who) || (whom == Whom::Any && *who != Role::Nobody))),
    }
}

/// One deed against the log. On a miss, says whether the thing has a rule for it at all.
pub fn judge_deed(lab: &Lab, d: &Deed, c: &Creation) -> (Verdict, Option<repair::Miss>) {
    let reg = &lab.w.reg; let subject = lab.subject;
    let acts: Vec<Act> = std::iter::once(d.act).chain(d.alt.iter().copied()).collect();
    let hit = |o: &Obs, strict: bool| (!strict || d.whens.iter().all(|w| when_ok(*w, &o.ctx))) && acts.iter().any(|a| shows(*a, &o.seen, d.whom, subject, reg));
    // an act on a named kind of victim also counts when it reached anyone of that sort
    let seen = lab.log.iter().any(|o| hit(o, true));
    if d.not { return if lab.log.iter().any(|o| shows(d.act, &o.seen, d.whom, subject, reg)) && !repair::rules_for(c, d).is_empty() { (Verdict::Broken("it still did".into()), Some(repair::Miss::Forbidden)) } else { (Verdict::Kept, None) }; }
    let has_rule = !repair::rules_for(c, d).is_empty();
    // a sound or a sparkle may be anybody's: it only counts for a thing that has a rule for it
    let showy = matches!(d.act, Act::Sing | Act::Howl | Act::Chime | Act::Squeak | Act::Sparkle | Act::Smoke | Act::Steam | Act::Hop);
    // what it puts down or turns things into is its own doing only when it has a rule for it
    if seen && !has_rule && matches!(d.act, Act::Trail | Act::Transform | Act::Spawn | Act::Spread) { return (Verdict::Broken("nothing in it does that".into()), Some(repair::Miss::NoRule)); }
    let shows_off = make::rules(c).iter().any(|r| r.effects.iter().any(|e| matches!(e, Effect::Fx { .. } | Effect::Push { who: Who::Me, .. })));
    if seen && (has_rule || shows_off || !showy) { return (Verdict::Kept, None); }
    // noises, heights and depths are not on the stage
    if d.whens.iter().any(|w| matches!(w, When::Hears | When::High | When::Deep)) { return (Verdict::Untested, None); }
    let elsewhen = !d.whens.is_empty() && lab.log.iter().any(|o| hit(o, false));
    let why = if elsewhen { "it does it, but not at that moment".to_string() } else if has_rule { "its moment never came in the trial".to_string() } else { "nothing in it does that".to_string() };
    (Verdict::Broken(why), Some(if has_rule { repair::Miss::Silent } else { repair::Miss::NoRule }))
}

pub fn judge_facet(f: Facet, facts: &Facts, c: &Creation) -> Verdict {
    let broken = |s: &str| Verdict::Broken(s.to_string());
    if !facts.ran { return Verdict::Broken("it could not even be set down".into()); }
    match f {
        Facet::Lives => if facts.lived { Verdict::Kept } else { Verdict::Broken(match facts.died_of { Some(DamageKind::Drown) => "it drowned on its own".into(), Some(DamageKind::Fire) => "it burned up on its own".into(), Some(DamageKind::Hunger) => "it starved at once".into(), Some(k) => format!("it died on its own ({k:?})").to_lowercase(), None => "it did not last a minute".into() }) },
        Facet::Moves => if facts.walked >= 1.0 || facts.air >= 10 { Verdict::Kept } else { broken("it never left the spot") },
        Facet::Fights => if !facts.was_hurt { broken("blows do nothing to it") } else if !facts.killed { broken("it cannot be killed") } else { Verdict::Kept },
        Facet::Hits => if facts.struck { Verdict::Kept } else { broken("its blows do no harm") },
        Facet::Digs => if facts.digs { Verdict::Kept } else { broken("it digs no faster than a bare hand") },
        Facet::Feeds => if facts.fed { Verdict::Kept } else { broken("it cannot be eaten") },
        Facet::Shields => if facts.guard { Verdict::Kept } else { broken("wearing it guards nothing") },
        Facet::Casts => if !facts.cast { broken("it would not cast") } else if facts.cast_seen { Verdict::Kept } else { broken("the cast showed nothing") },
        Facet::Places => if !facts.placed { broken("it would not go down") } else if facts.stayed || make::props(c).get(Prop::Decay) > 0 || make::rules(c).iter().any(|r| r.effects.iter().any(|e| matches!(e, Effect::Consume | Effect::Explode { .. } | Effect::Transform { who: Who::Me, .. }))) { Verdict::Kept } else { broken("it was gone again within moments") },
        _ => Verdict::Untested,
    }
}

// ---------------------------------------------------------------- buildings

/// Stamp the building into a pocket world by the ordinary stamp job, look at it at night and walk in.
pub fn trial_building(reg: &Arc<Registry>, laws: &[Law], d: &StructureDef) -> Vec<(Facet, Verdict)> {
    use ws_create::repair::build::Plan;
    let facets = [Facet::Stands, Facet::Floor, Facet::Door, Facet::Lit, Facet::Headroom, Facet::Roof];
    let plan = Plan::of(d, reg);
    let mut out: Vec<(Facet, Verdict)> = facets.iter().map(|f| (*f, plan.check(*f))).collect();
    if d.size.0 > 40 || d.size.2 > 40 { return out; }
    let mut lab = Lab::new(reg, laws);
    if lab.register(&Creation::Building(d.clone())).is_none() { for o in out.iter_mut() { o.1 = Verdict::Broken("its plan is not sound".into()); } return out; }
    let (sx, sz) = (d.size.0 as i32, d.size.2 as i32);
    let origin = BlockPos::new(C.0 - sx / 2, G + 1, C.1 - sz / 2);
    lab.w.ops.push(Op::Stamp { structure: d.key, at: origin, turn: 0, rate: 512 });
    lab.run(2); let mut guard = 0; while !lab.w.stamps.is_empty() && guard < 400 { lab.tick(); guard += 1; }
    lab.run(3);
    let cell = |g: (i32, i32, i32)| origin.offset(g.0, g.1 - d.sink as i32, g.2);
    // does what was stamped match the plan? (unknown blocks, cells the world refused)
    let grid = &plan.g; let mut wrong = 0u32; let mut total = 0u32;
    for y in 0..grid.sy as i32 { for z in 0..grid.sz as i32 { for x in 0..grid.sx as i32 { let i = grid.at(x, y, z); if i == 0 { continue; } let key = grid.pal[i as usize]; total += 1; let want = if key.as_str() == "air" { BlockId::AIR } else { reg.block_id(key) }; if lab.w.block(cell((x, y, z))) != want { wrong += 1; } } } }
    if total > 0 && wrong * 10 > total { out[0].1 = Verdict::Broken("part of it would not go down".into()); }
    if !plan.has_room() { return out; }
    // light at midnight where someone would stand
    { let t = lab.w.time.day_len() * 3 / 4; crate::time::set_clock(&mut lab.w, t); } lab.run(4);
    let best = plan.stand.iter().map(|c| lab.w.light_at(cell(*c)).max(lab.w.light_at(cell((c.0, c.1 + 1, c.2))))).max().unwrap_or(0);
    if out[3].1.kept() && best < 5 { out[3].1 = Verdict::Broken(format!("its lamp gives the room almost no light ({best})")); }
    lab.morning();
    // walk in from outside
    if out[2].1.kept() && let Some((start, goal)) = plan.way_in() {
        let (s, g) = (cell(start), cell(goal));
        let from = Vec3::new(s.x as f32 + 0.5, s.y as f32 + 0.05, s.z as f32 + 0.5); let to = Vec3::new(g.x as f32 + 0.5, g.y as f32, g.z as f32 + 0.5);
        let path = route(&plan, start, goal);
        lab.stand(from, Some(to + Vec3::Y)); lab.run(2);
        let mut arrived = false; let mut leg = 0usize; let mut stuck = 0u32; let mut last = lab.w.player.pos;
        for _ in 0..420 {
            let p = lab.w.player.pos;
            let wp = path.get(leg).map(|c| { let b = cell(*c); Vec3::new(b.x as f32 + 0.5, b.y as f32, b.z as f32 + 0.5) }).unwrap_or(to);
            if Vec3::new(wp.x - p.x, 0.0, wp.z - p.z).length() < 0.35 && leg < path.len() { leg += 1; continue; }
            if Vec3::new(to.x - p.x, 0.0, to.z - p.z).length() < 0.6 && (p.y - to.y).abs() < 1.2 { arrived = true; break; }
            let (yaw, _) = arena::yaw_pitch(p, Vec3::new(wp.x, p.y, wp.z));
            let pl = &mut lab.w.player; pl.yaw = yaw; pl.pitch = -0.25;
            lab.cmds.push(Command::Move(MoveInput { dir: [0.0, 1.0], yaw, pitch: -0.25, jump: stuck > 6, ..Default::default() }));
            // a shut door in the way is opened by hand
            if stuck > 2 && stuck.is_multiple_of(5) { lab.cmds.push(Command::Use); }
            lab.w.step(&std::mem::take(&mut lab.cmds)); lab.w.render.clear();
            let now = lab.w.player.pos; if (now - last).length() < 0.02 { stuck += 1; } else { stuck = 0; } last = now;
            if stuck > 60 { break; }
        }
        if !arrived { out[2].1 = Verdict::Broken("the way in is there, but a person cannot get through it".into()); }
    }
    out
}
/// Cells from the outside to a room cell, by the same rules as `Plan::check(Door)`.
fn route(plan: &ws_create::repair::build::Plan, start: (i32, i32, i32), goal: (i32, i32, i32)) -> Vec<(i32, i32, i32)> {
    let g = &plan.g; let (sx, sy, sz) = (g.sx as i32, g.sy as i32, g.sz as i32);
    let ix = |c: (i32, i32, i32)| (c.0 + sx * (c.2 + sz * c.1)) as usize;
    let walk = |c: (i32, i32, i32)| g.inb(c.0, c.1, c.2) && plan.open(c.0, c.1, c.2) && plan.open(c.0, c.1 + 1, c.2) && (plan.solid(c.0, c.1 - 1, c.2) || c.1 == g.sink as i32);
    let mut prev: Vec<i32> = vec![-1; (sx * sy * sz) as usize]; let mut q = std::collections::VecDeque::new();
    if !g.inb(start.0, start.1, start.2) || !g.inb(goal.0, goal.1, goal.2) { return vec![goal]; }
    prev[ix(start)] = ix(start) as i32; q.push_back(start);
    while let Some(c) = q.pop_front() { if c == goal { break; } for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] { for dy in [0, 1, -1] { let n = (c.0 + dx, c.1 + dy, c.2 + dz); if walk(n) && prev[ix(n)] < 0 { prev[ix(n)] = ix(c) as i32; q.push_back(n); } } } }
    if prev[ix(goal)] < 0 { return vec![goal]; }
    let mut out = vec![goal]; let mut cur = ix(goal);
    while prev[cur] as usize != cur { cur = prev[cur] as usize; let (x, r) = (cur as i32 % sx, cur as i32 / sx); out.push((x, r / sz, r % sz)); if out.len() > 400 { break; } }
    out.reverse(); out
}

// ---------------------------------------------------------------- the wild run

/// What a stretch of valley looks like after a while with (or without) the thing in it.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Wild { pub prey: u32, pub crops: u32, pub house: u32, pub own: u32, pub own_start: u32, pub burning: u32, pub peak_evals: u32, pub dropped: u64, pub denied: u64, pub ents: u32, pub ran: bool }

const HOUSE: (i32, i32) = (-9, 0);
fn house_cells(w: &World) -> u32 {
    let mut n = 0; let ids = [w.reg.block_id(sym!("plank")), w.reg.block_id(sym!("thatch")), w.reg.block_id(sym!("door"))];
    for dy in 0..4 { for dz in -2..=2 { for dx in -2..=2 { let b = w.block(at(HOUSE.0 + dx, dy, HOUSE.1 + dz)); if !b.is_air() && ids.contains(&b) { n += 1; } } } }
    n
}
/// A hut, a field, hens, hares, sheep and (when `with`) the thing itself, left alone for `ticks`.
pub fn wild(reg: &Arc<Registry>, laws: &[Law], with: &[Creation], ticks: u32) -> Wild {
    let mut lab = Lab::new(reg, laws);
    let mut out = Wild::default();
    for c in with { if lab.register(c).is_none() { return out; } }
    // the hut: plank walls, thatch on top, a door to the east
    for dy in 0..3 { for dz in -2i32..=2 { for dx in -2i32..=2 { if dx.abs() == 2 || dz.abs() == 2 { lab.set(at(HOUSE.0 + dx, dy, HOUSE.1 + dz), "plank"); } } } }
    for dz in -2..=2 { for dx in -2..=2 { lab.set(at(HOUSE.0 + dx, 3, HOUSE.1 + dz), "thatch"); } }
    lab.set(at(HOUSE.0 + 2, 0, HOUSE.1), "door"); lab.set(at(HOUSE.0 + 2, 1, HOUSE.1), "air");
    for dx in -2..=2 { for dz in 6..=8 { lab.set(at(dx, -1, dz), "tilled_soil"); lab.set(at(dx, 0, dz), "hullgrain_crop"); } }
    for (dx, dz) in [(4, 4), (-4, -5), (6, -3), (-6, 5), (5, 7), (-3, -7), (7, 1), (2, -6)] { lab.set(at(dx, 0, dz), "tall_grass"); }
    for (k, spots) in [("fenhen", [(5, 3), (6, 4), (-4, 6), (4, -5)]), ("longear", [(-5, -5), (-6, -4), (3, 8), (7, -2)]), ("woolback", [(8, 2), (8, 4), (-2, -8), (0, -8)])] { for s in spots { crate::spawn::spawn_creature(&mut lab.w, Sym::new(k), feet(at(s.0, 0, s.1))); } }
    let prey = [sym!("fenhen"), sym!("longear"), sym!("woolback")];
    // the thing itself, where it can do the most harm: by the hut wall, by the field, among the animals
    let main = with.last();
    let mut caster: Option<Sym> = None; let mut item: Option<Thing> = None;
    match main {
        Some(Creation::Species(d)) => { for s in [(0, 0), (1, 1), (-5, 1)] { if let Some(id) = crate::spawn::spawn_creature(&mut lab.w, d.key, feet(at(s.0, 0, s.1))) { lab.subs.push(id); } } lab.subject = Thing::creature(d.key); }
        Some(Creation::Block(d)) => { let id = lab.w.reg.block_id(d.key); if !id.is_air() { for p in [at(0, 0, 0), at(1, 0, 0), at(0, 0, 1), at(1, 0, 1), at(-1, 0, 0), at(0, 0, -1), at(HOUSE.0 + 3, 0, HOUSE.1 + 1), at(HOUSE.0 + 3, 0, HOUSE.1 - 1), at(0, 0, 5)] { lab.w.set_cell(p, Cell::new(id)); } } lab.subject = Thing::block(d.key); }
        Some(Creation::Item(d)) => { item = Some(Thing::item(d.key)); lab.hold(Thing::item(d.key), 8); }
        Some(Creation::Spell(d)) => { let mut s = d.clone(); ws_create::magic::compile(&mut s); ops::learn_spell(&mut lab.w, s); caster = Some(d.key); lab.subject = Thing::spell(d.key); }
        _ => {}
    }
    lab.park(); lab.run(4);
    out.own_start = match lab.subject.kind { ThingKind::Creature if lab.subject.key.is_some() => lab.count_species(lab.subject.key), ThingKind::Block if lab.subject.key.is_some() => { lab.rescan_now(); lab.count_block(lab.w.reg.block_id(lab.subject.key)) } _ => 0 };
    let base_denied = { let s = lab.w.rules.stats(); s.denied_region + s.denied_global };
    let wall = at(HOUSE.0 + 2, 1, HOUSE.1 + 1).center(); let stand = feet(at(HOUSE.0 + 5, 0, HOUSE.1 + 1));
    let mut left = ticks;
    // someone uses it by the hut, as a careless owner would
    if caster.is_some() || item.is_some() {
        for round in 0..4 {
            if caster.is_some() { lab.master(); }
            lab.stand(stand, Some(wall)); lab.tick(); lab.stand(stand, Some(wall));
            if let Some(k) = caster { lab.act(Command::Cast { spell: k }); } else { lab.act(if round % 2 == 0 { Command::Use } else { Command::Attack }); }
            lab.run(30); let mut wait = 0; while lab.w.player.spell_cd > 0 && wait < 80 { lab.tick(); wait += 1; }
            lab.heal_you(); left = left.saturating_sub(32 + wait);
        }
        lab.park();
    }
    lab.run(left);
    lab.rescan_now();
    out.prey = lab.w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Creature && prey.contains(&e.species) && e.brain.state != crate::entity::State::Dead).count() as u32;
    out.crops = (-2..=2).flat_map(|dx| (6..=8).map(move |dz| (dx, dz))).filter(|(dx, dz)| !lab.w.get_cell(at(*dx, 0, *dz)).is_air()).count() as u32;
    out.house = house_cells(&lab.w);
    out.own = match lab.subject.kind { ThingKind::Creature if lab.subject.key.is_some() => lab.count_species(lab.subject.key), ThingKind::Block if lab.subject.key.is_some() => lab.count_block(lab.w.reg.block_id(lab.subject.key)), _ => 0 };
    let s = lab.w.rules.stats();
    out.burning = s.burning; out.peak_evals = lab.peak_evals; out.dropped = s.dropped_events; out.denied = (s.denied_region + s.denied_global).saturating_sub(base_denied);
    out.ents = lab.w.ents.list.iter().filter(|e| e.alive).count() as u32; out.ran = true;
    out
}

/// Units of rule budget one of these spends a minute, left to itself (see docs/build/rules-engine.md "Budgets").
pub fn load_per_minute(c: &Creation) -> u32 {
    let block = matches!(c, Creation::Block(_));
    let each: u32 = make::rules(c).iter().map(|r| { let cost: u32 = r.effects.iter().map(|e| e.cost()).sum(); if cost == 0 { return 0; } let every = repair::rarity(r, block).unwrap_or(1200).max(r.cooldown as u32).max(1); cost * 1200 / every }).sum();
    each * match c { Creation::Block(_) => 16, Creation::Species(_) => 2, _ => 1 }
}
pub fn judge_risk(r: Risk, c: &Creation, got: &Wild, base: &Wild, paid: Option<&Creation>, reg: &Registry) -> Verdict {
    let broken = |s: String| Verdict::Broken(s);
    match r {
        Risk::Budget => { let load = load_per_minute(c); if load > limits::SECTION_RULE_UNITS * 2 { broken(format!("it would use {load} of the {} rule units a place has each minute", limits::SECTION_RULE_UNITS)) } else if got.ran && (got.dropped > base.dropped || got.peak_evals > limits::RULE_EVALS_PER_TICK / 2 || got.ents > base.ents + 40) { broken("the trial ground could not keep up with it".into()) } else { Verdict::Kept } }
        Risk::Stops => { let cap = match c { Creation::Block(d) if d.props.get(Prop::Fluid) > 0 => got.own_start * 24 + 60, Creation::Block(_) => got.own_start + 30, _ => got.own_start.max(3) + 6 }; if !got.ran { Verdict::Untested } else if got.own > cap { broken(format!("{} became {} in half a minute and showed no sign of stopping", got.own_start, got.own)) } else { Verdict::Kept } }
        Risk::FoodWeb => if !got.ran { Verdict::Untested } else if got.prey + 2 < base.prey && got.prey * 3 < base.prey * 2 { broken(format!("only {} of {} animals were left", got.prey, base.prey)) } else if got.crops * 10 < base.crops * 6 { broken(format!("only {} of {} crops were left", got.crops, base.crops)) } else { Verdict::Kept },
        Risk::Houses => { let lim = if matches!(c, Creation::Item(_) | Creation::Spell(_)) { base.house.saturating_sub(12) } else { base.house * 97 / 100 }; if !got.ran { Verdict::Untested } else if got.house < lim { broken(format!("{} blocks of a hut were gone", base.house - got.house)) } else if got.burning > base.burning + 6 && !matches!(c, Creation::Item(_) | Creation::Spell(_)) { broken("it left the place on fire".into()) } else { Verdict::Kept } }
        Risk::Fair => {
            if let Some(p) = paid && !ws_create::worth::of_creation(c, reg).within(grow(ws_create::worth::of_creation(p, reg))) { return broken("it came out worth more than was paid for".into()); }
            let heal = make::rules(c).iter().flat_map(|r| r.effects.iter()).filter_map(|e| if let Effect::Heal { amount, .. } = e { Some(*amount) } else { None }).max().unwrap_or(0);
            match c { Creation::Item(d) if d.damage_pct > 200 => broken("one blow would end any fight".into()), Creation::Item(d) if d.props.get(Prop::Healing) > 70 || heal > 30 => broken("it would heal anything at once".into()), Creation::Spell(d) if d.power > 85 && d.cooldown < 40 => broken("it could be cast without end".into()), _ => Verdict::Kept }
        }
    }
}
/// A mended draft may weigh a little more than the one that was paid for (a rule added, a floor laid).
fn grow(w: ws_create::worth::Worth) -> ws_create::worth::Worth { ws_create::worth::Worth { total: w.total + w.total / 4 + 40, value: w.value + w.value / 4 + 20, hard: w.hard.max(ws_create::worth::FREE_HARD) + 10 } }
