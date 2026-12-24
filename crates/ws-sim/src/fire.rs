//! OWNER: rule engine agent. Fire spread and burn-out.
//! A burning cell is visited every 10..30 ticks. Each visit it may be put out, tries to light its
//! neighbours (their Flammable percent, never while wet, budgeted per section and globally) and burns one
//! step of fuel. The fuel always runs out, so every fire ends.
use crate::rules::{engine::*, eval::{fuel_steps, ignited, is_wet}, index::*, with};
use crate::world::World;
use ws_types::{rng::mix, *};

/// Called by the lead: tick phase "fire".
pub fn step(w: &mut World) { with(w, |e, w| e.step_fire(w)) }

impl Engine {
    pub fn step_fire<W: Sim>(&mut self, w: &mut W) {
        let ix = self.ix.clone();
        self.sync(w);
        let now = self.env.now;
        let due = self.fire.take(now);
        let (mut i, mut lit) = (0, 0);
        while i < due.len() {
            if self.stats.fire as usize >= FIRE_CELLS_PER_TICK || self.edits_full() { break; }
            let p = due[i]; i += 1;
            self.fire.pop(p);
            self.stats.fire += 1;
            self.burn(&ix, w, p, &mut lit);
        }
        self.fire.done(now, due, i);
        self.sync(w);
    }
    fn burn<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, p: BlockPos, lit: &mut u32) {
        let c = w.cell(p);
        if !c.has(Flag::Burning) { return; }
        let pr = *self.props(ix, w, p, c.block());
        let now = self.env.now;
        let h = roll(self.env.seed, now, cell_key(p), 0xF1AE);
        let mut near = [(p, Cell::AIR); 6];
        let mut out = is_wet(c, &pr);
        for (k, f) in Face::ALL.iter().enumerate() {
            let q = p.step(*f);
            let n = w.cell(q);
            near[k] = (q, n);
            if !n.is_air() { let np = self.props(ix, w, q, n.block()); out |= is_wet(n, &np) || np.get(Prop::Cold) >= 30; }
        }
        // rain puts out what the sky can see
        if !out && matches!(self.env.weather, WeatherKind::Rain | WeatherKind::Storm) && w.light_raw(p.up()) >> 4 == 15 && h & 3 == 0 { out = true; }
        if out {
            let off = self.apply_op(ix, w, p, c, EditOp::Flag(Flag::Burning, false));
            self.write(w, p, off);
            if self.fizzles < 8 { self.fizzles += 1; w.fx(p, sym!("steam"), Sym::NONE); }
            return;
        }
        for (k, &(q, n)) in near.iter().enumerate() {
            if n.is_air() { continue; }
            let np = *self.props(ix, w, q, n.block());
            let r = mix(h ^ (k as u64 + 1));
            match ignited(self, ix, w, q, n) {
                Some(burning) if self.env.fire_spreads => {
                    if r % 100 >= np.get(Prop::Flammable) as u64 || self.burning + *lit >= FIRE_ACTIVE_CAP || !self.can_light(q) || self.edits_full() || !self.charge_native(q, 2) { continue; }
                    if self.write(w, q, burning) { self.stats.ignitions += 1; *lit += 1; }
                }
                _ => {
                    // flames act as strong heat on what cannot burn: thaw and dry
                    let melted = ix.reg.form(n.block(), Form::Melted);
                    if np.get(Prop::Meltable) >= 30 && melted != n.block() && r & 3 == 0 && !self.edits_full() { self.write(w, q, Cell::new(melted)); }
                    else if n.has(Flag::Wet) && !np.has(Prop::Wet) && r & 1 == 0 && !self.edits_full() { self.write(w, q, n.set_flag(Flag::Wet, false)); }
                }
            }
        }
        // a block whose level is its facing cannot count fuel down: it burns out by chance, as long on average
        let spent = if ix.oriented(c.block()) { mix(h ^ 0xE9D).is_multiple_of(fuel_steps(&pr) as u64) } else { c.level() <= 1 };
        if spent {
            let burnt = ix.reg.form(c.block(), Form::Burnt);
            let after = if burnt == c.block() { self.apply_op(ix, w, p, c, EditOp::Flag(Flag::Burning, false)) } else { Cell::new(burnt) };
            self.write(w, p, after);
            self.note(w, p, EventKind::BlockChanged { from: ix.reg.block(c.block()).key, to: ix.reg.block(burnt).key });
        } else {
            if !ix.oriented(c.block()) { self.write(w, p, c.set_level(c.level() - 1)); }
            let d = self.fire_delay(p);
            self.fire.push(now, d, p, 0, usize::MAX);
        }
    }
}
