//! OWNER: rule engine agent. Fluid flow.
//! The level nibble is the depth below a full cell, as the mesher draws it (docs/build/meshing.md):
//! 0 is a source, 1..=15 is flow that needs feeding. A cell falls first, and spreads sideways only when it
//! rests on something, `15 / reach` deeper per step, for `reach` = 1 + Fluid/14 cells (at most 8).
//! Flow that loses its feed drains away step by step; two sources beside a resting cell make a third.
//! Only cells that changed, or whose neighbour changed, are visited (performance.md section 10).
use crate::rules::{engine::*, index::*, with};
use crate::world::World;
use ws_types::{limits as l, *};

/// Called by the lead: tick phase "water".
pub fn step(w: &mut World) { with(w, |e, w| e.step_fluids(w)) }

impl Engine {
    pub fn step_fluids<W: Sim>(&mut self, w: &mut W) {
        let ix = self.ix.clone();
        self.sync(w);
        if !self.env.water_flows { return; }
        let now = self.env.now;
        // under load the cadence doubles until the backlog is worked off
        if self.water.len() > 16_384 { self.water_slow = true; } else if self.water.len() < 4096 { self.water_slow = false; }
        let due = self.water.take(now);
        let mut i = 0;
        while i < due.len() {
            if self.stats.water as usize >= l::WATER_CELLS_PER_TICK || self.edits_full() { break; }
            let p = due[i]; i += 1;
            self.water.pop(p);
            self.stats.water += 1;
            self.flow(&ix, w, p);
        }
        self.stats.water_backlog = (due.len() - i) as u32;
        self.water.done(now, due, i);
        self.sync(w);
        self.stats.water_active = self.water.len() as u32;
    }
    /// Air, or something soft enough to be washed away.
    fn washable(ix: &RuleIndex, c: Cell) -> bool {
        c.is_air() || { let p = ix.bprops(c.block()); p.get(Prop::Solid) < 50 && !p.has(Prop::Fluid) && p.get(Prop::Hard) <= 10 && !c.has(Flag::Burning) }
    }
    fn wash<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, q: BlockPos, old: Cell, new: Cell) {
        if !old.is_air() {
            w.drop_loot(q, old.block());
            if ix.mask_block(old.block()) & (1 << 3) != 0 { self.push(Ev::cell(Trig::Broken, q).slot(old.block().0 as u32)); }
        }
        self.write(w, q, new);
    }
    fn flow<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, p: BlockPos) {
        let c = w.cell(p);
        if c.is_air() { return; }
        let b = c.block();
        let fluid = ix.bprops(b).get(Prop::Fluid) as u32;
        if fluid == 0 { return; }
        let reach = ((1 + fluid / 14).min(8) * self.env.reach.clamp(25, 400) / 100).clamp(1, 8);
        // water (reach 7 or 8) deepens 2 or 1 per cell, emberflow (reach 2) 7: the flow ends after `reach` cells
        let step = (15 / reach) as u8;
        let deepest = step * reach as u8;
        let same = |x: Cell| x.block() == b;
        let below = p.down();
        let below_ok = below.y >= 0 && w.loaded(below);
        let bc = w.cell(below);
        // rests = cannot fall any further
        let can_fall = below_ok && (Self::washable(ix, bc) || (same(bc) && bc.level() != 0));
        let mut depth = c.level();
        if depth != 0 {
            let mut best = if same(w.cell(p.up())) { 1 } else { u8::MAX };
            let mut sources = 0;
            for f in Face::SIDES {
                let q = p.step(f);
                let n = w.cell(q);
                if !same(n) { continue; }
                if n.level() == 0 { sources += 1; best = best.min(step); continue; }
                // a neighbour feeds sideways only when it rests itself
                let nb = w.cell(q.down());
                if !(Self::washable(ix, nb) || (same(nb) && nb.level() != 0)) { best = best.min(n.level().saturating_add(step)); }
            }
            let want = if sources >= 2 && !can_fall { 0 } else { best };
            if want > deepest { self.write(w, p, Cell::AIR); return; }
            if want != depth { self.write(w, p, c.set_level(want)); depth = want; }
        }
        if below_ok {
            if Self::washable(ix, bc) { self.wash(ix, w, below, bc, Cell::with(b, 1, 0)); }
            else if same(bc) && bc.level() > 1 { self.write(w, below, bc.set_level(1)); }
        }
        if can_fall { return; }
        let side = depth + step;
        if side > deepest { return; }
        for f in Face::SIDES {
            let q = p.step(f);
            if !w.loaded(q) { continue; }
            let n = w.cell(q);
            if Self::washable(ix, n) { self.wash(ix, w, q, n, Cell::with(b, side, 0)); }
            else if same(n) && n.level() > side { self.write(w, q, n.set_level(side)); }
        }
    }
}
