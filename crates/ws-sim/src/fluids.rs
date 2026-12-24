//! OWNER: rule engine agent. Fluid flow.
//! The level nibble is the depth below a full cell, as the mesher draws it (docs/build/meshing.md):
//! 0 is a source, 1..=15 is flow that needs feeding. A cell falls first, and spreads sideways only when it
//! rests on something, `15 / reach` deeper per step, for `reach` = 1 + Fluid/14 cells (at most 8).
//! Before it spreads it looks for the nearest drop within four cells and goes only that way, so water
//! runs along a dug channel, down a slope and over an edge instead of sheeting out in every direction.
//! Flow that loses its feed drains away step by step; two sources beside a resting cell make a third,
//! which is what lets a pool close over a hole and keeps rivers and seas whole.
//! Only cells that changed, or whose neighbour changed, are visited (performance.md section 10).
use crate::rules::{engine::*, index::*, with};
use crate::world::World;
use ws_types::{limits as l, *};

/// Called by the lead: tick phase "water".
pub fn step(w: &mut World) { with(w, |e, w| e.step_fluids(w)) }

/// How far a fluid looks for a drop before it spreads.
const SEEK: i32 = 4;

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
    fn washable<W: Sim>(&self, ix: &RuleIndex, w: &W, at: BlockPos, c: Cell) -> bool {
        c.is_air() || { let p = self.props(ix, w, at, c.block()); p.get(Prop::Solid) < 50 && !p.has(Prop::Fluid) && p.get(Prop::Hard) <= 10 && !c.has(Flag::Burning) }
    }
    fn wash<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, q: BlockPos, old: Cell, new: Cell) {
        if !old.is_air() {
            w.drop_loot(q, old.block());
            if ix.mask_block(old.block()) & (1 << 3) != 0 { self.push(Ev::cell(Trig::Broken, q).slot(old.block().0 as u32)); }
        }
        self.write(w, q, new);
    }
    /// Could fluid `b` standing at `q` fall? (the cell under it is open, or is flow of the same fluid)
    fn falls<W: Sim>(&self, ix: &RuleIndex, w: &W, q: BlockPos, b: BlockId) -> bool {
        let under = q.down();
        if under.y < 0 || !w.loaded(under) { return false; }
        let c = w.cell(under);
        self.washable(ix, w, under, c) || (c.block() == b && c.level() != 0)
    }
    /// Bit i set = the nearest drop within `SEEK` cells is reached by first stepping to `Face::SIDES[i]`.
    /// 0 = no drop near: spread every way. A breadth-first walk over at most 81 floor cells.
    fn downhill<W: Sim>(&self, ix: &RuleIndex, w: &W, p: BlockPos, b: BlockId) -> u8 {
        const N: i32 = 2 * SEEK + 1;
        let mut seen = 1u128 << (SEEK + SEEK * N);
        let mut queue = [(0i8, 0i8, 0u8, 0u8); (N * N) as usize];
        let (mut head, mut tail) = (0, 0);
        let passable = |q: BlockPos| { if !w.loaded(q) { return false; } let c = w.cell(q); self.washable(ix, w, q, c) || (c.block() == b && c.level() != 0) };
        for (i, f) in Face::SIDES.iter().enumerate() {
            let d = f.dir();
            if passable(p.offset(d.x, 0, d.z)) { seen |= 1u128 << ((d.x + SEEK) + (d.z + SEEK) * N); queue[tail] = (d.x as i8, d.z as i8, 1 << i, 1); tail += 1; }
        }
        let (mut best, mut dirs) = (u8::MAX, 0);
        while head < tail {
            let (dx, dz, dir, dist) = queue[head]; head += 1;
            if dist > best { break; }
            if self.falls(ix, w, p.offset(dx as i32, 0, dz as i32), b) { best = dist; dirs |= dir; continue; }
            if dist as i32 >= SEEK { continue; }
            for f in Face::SIDES {
                let d = f.dir();
                let (nx, nz) = (dx as i32 + d.x, dz as i32 + d.z);
                if nx.abs() > SEEK || nz.abs() > SEEK { continue; }
                let bit = 1u128 << ((nx + SEEK) + (nz + SEEK) * N);
                if seen & bit != 0 { continue; }
                seen |= bit;
                if passable(p.offset(nx, 0, nz)) { queue[tail] = (nx as i8, nz as i8, dir, dist + 1); tail += 1; }
            }
        }
        dirs
    }
    fn flow<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, p: BlockPos) {
        let c = w.cell(p);
        if c.is_air() { return; }
        let b = c.block();
        let fluid = self.props(ix, w, p, b).get(Prop::Fluid) as u32;
        if fluid == 0 { return; }
        let reach = ((1 + fluid / 14).min(8) * self.env.reach.clamp(25, 400) / 100).clamp(1, 8);
        // water (reach 7 or 8) deepens 2 or 1 per cell, emberflow (reach 2) 7: the flow ends after `reach` cells
        let step = (15 / reach) as u8;
        let deepest = step * reach as u8;
        let same = |x: Cell| x.block() == b;
        // rests = cannot fall any further
        let can_fall = self.falls(ix, w, p, b);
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
                if !self.falls(ix, w, q, b) { best = best.min(n.level().saturating_add(step)); }
            }
            let want = if sources >= 2 && !can_fall { 0 } else { best };
            if want > deepest { self.write(w, p, Cell::AIR); return; }
            if want != depth { self.write(w, p, c.set_level(want)); depth = want; }
        }
        let below = p.down();
        if below.y >= 0 && w.loaded(below) {
            let bc = w.cell(below);
            if self.washable(ix, w, below, bc) { self.wash(ix, w, below, bc, Cell::with(b, 1, 0)); }
            else if same(bc) && bc.level() > 1 { self.write(w, below, bc.set_level(1)); }
        }
        if can_fall { return; }
        let side = depth + step;
        if side > deepest { return; }
        // towards the nearest drop only; with none in sight, or when thousands of cells wait, every way
        let ways = if self.water_slow { 0 } else { self.downhill(ix, w, p, b) };
        for (i, f) in Face::SIDES.iter().enumerate() {
            if ways != 0 && ways & (1 << i) == 0 { continue; }
            let q = p.step(*f);
            if !w.loaded(q) { continue; }
            let n = w.cell(q);
            if self.washable(ix, w, q, n) { self.wash(ix, w, q, n, Cell::with(b, side, 0)); }
            else if same(n) && n.level() > side { self.write(w, q, n.set_level(side)); }
        }
    }
}
