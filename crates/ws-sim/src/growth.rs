//! OWNER: rule engine agent. Growth, spread, decay, withering, saplings and the catch-up of sections that
//! were away. All of it runs on random ticks (16 cells per ticking section per tick), so every rate in the
//! game is tuned through properties and the growth and decay dials, never through another ticker.
use crate::rules::{engine::*, eval::is_wet, index::*, with};
use crate::world::World;
use ws_types::{limits as l, rng::mix, *};

/// Called by the lead: tick phase "growth" (after falling).
pub fn step(w: &mut World) { with(w, |e, w| e.step_growth(w)) }

impl Engine {
    /// Fertile of the richest cell under or beside `pos` (things grow better on or next to it).
    fn fertile<W: Sim>(&self, ix: &RuleIndex, w: &W, pos: BlockPos) -> u64 {
        [Face::NegY, Face::PosX, Face::NegX, Face::PosZ, Face::NegZ].iter().map(|f| { let q = pos.step(*f); self.props(ix, w, q, w.cell(q).block()).get(Prop::Fertile) }).max().unwrap_or(0) as u64
    }
    /// Roll `h` against a chance in 1/10000 that fertile ground multiplies by (1 + v/50). Reads the ground only when it could matter.
    fn fertile_roll<W: Sim>(&self, ix: &RuleIndex, w: &W, pos: BlockPos, chance: u64, h: u64) -> bool {
        let r = h % 10_000;
        r < chance * 3 && r < chance * (50 + self.fertile(ix, w, pos)) / 50
    }
    pub(crate) fn grow<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, pos: BlockPos, c: Cell, p: &Props, h: u64) {
        if !self.env.plants_grow || c.has(Flag::Charged) || ix.oriented(c.block()) { return; }
        let chance = p.get(Prop::Growth) as u64 * self.env.growth.min(400) as u64;
        if !self.fertile_roll(ix, w, pos, chance, h) { return; }
        if c.level() >= 15 { if self.matured.len() < 256 { self.matured.push(pos); } } else { self.edit(w, pos, EditOp::Level(1), Subject::None); }
    }
    pub(crate) fn spread<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, pos: BlockPos, c: Cell, p: &Props, h: u64) {
        let b = c.block();
        if !self.env.plants_grow || (b.0 >= FIRST_RUNTIME_BLOCK && !self.env.creations_spread) { return; }
        let chance = p.get(Prop::Spread) as u64 * self.env.growth.min(400) as u64;
        if !self.fertile_roll(ix, w, pos, chance, h) { return; }
        // one of the four sides, a step down, level or a step up
        let k = (h >> 16) % 12;
        let q = pos.step(Face::SIDES[(k % 4) as usize]).offset(0, (k / 4) as i32 - 1, 0);
        if !q.in_height() || !w.loaded(q) { return; }
        let t = w.cell(q);
        let ok = if p.get(Prop::Solid) >= 50 {
            // creeps over fertile ground that is not alive and has light above
            let tp = self.props(ix, w, q, t.block());
            !t.is_air() && t.block() != b && tp.get(Prop::Fertile) >= 20 && !tp.has(Prop::Alive) && tp.get(Prop::Hard) < 100 && self.props(ix, w, q.up(), w.cell(q.up()).block()).get(Prop::Opaque) < 50
        } else {
            // takes an open cell that rests on fertile solid ground
            let under = w.cell(q.down());
            let up = self.props(ix, w, q.down(), under.block());
            t.is_air() && !under.is_air() && up.get(Prop::Solid) >= 50 && up.get(Prop::Fertile) >= 20
        };
        if !ok { return; }
        let crowd = self.crowding(w, b, q) as u64;
        if crowd == 0 || (h >> 32) & 0xFFFF >= crowd { return; } // full section or census cap: fails before charging
        if self.edits_full() || !self.charge_native(q, 2) { return; }
        if self.edit(w, q, EditOp::Block(b), Subject::None) { self.stats.spreads += 1; self.copies += 1; }
    }
    pub(crate) fn decay<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, pos: BlockPos, c: Cell, p: &Props, h: u64) {
        // v/10 percent per visit
        if h % 10_000 >= p.get(Prop::Decay) as u64 * 10 * self.env.decay.min(400) as u64 / 100 { return; }
        let rotted = ix.reg.form(c.block(), Form::Rotted);
        if rotted != c.block() { self.edit(w, pos, EditOp::Block(rotted), Subject::None); }
    }
    fn lit_enough<W: Sim>(w: &W, pos: BlockPos, p: &Props) -> bool {
        let at = if p.get(Prop::Solid) >= 50 && p.get(Prop::Opaque) >= 50 { pos.up() } else { pos };
        let raw = w.light_raw(at);
        (raw >> 4).max(raw & 15) as u32 * 100 >= 15 * p.get(Prop::Sunfed) as u32
    }
    /// Wet within 4 cells sideways and one up or down.
    fn watered<W: Sim>(&mut self, ix: &RuleIndex, w: &W, pos: BlockPos) -> bool {
        if self.stats.probes >= PROBES_PER_TICK { return true; }
        self.stats.probes += 243;
        let (mut last, mut last_wet) = (0, false);
        for dy in [0, -1, 1] { for dz in -4..=4 { for dx in -4..=4 {
            let q = pos.offset(dx, dy, dz);
            let n = w.cell(q);
            if n.is_air() { continue; }
            if n.0 != last || !self.scopes.is_empty() { last = n.0; last_wet = is_wet(n, &self.props(ix, w, q, n.block())); }
            if last_wet { return true; }
        } } }
        false
    }
    pub(crate) fn wither<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, pos: BlockPos, c: Cell, p: &Props, h: u64) {
        let withered = ix.reg.form(c.block(), Form::Withered);
        if withered == c.block() { return; }
        let dark = p.has(Prop::Sunfed) && h & 1 == 0 && !Self::lit_enough(w, pos, p);
        let rain = matches!(self.env.weather, WeatherKind::Rain | WeatherKind::Storm) && w.light_raw(pos.up()) >> 4 == 15;
        let dry = !dark && p.has(Prop::Thirsty) && (h >> 8) % 100 < p.get(Prop::Thirsty) as u64 && !is_wet(c, p) && !rain && !self.watered(ix, w, pos);
        if dark || dry { self.edit(w, pos, EditOp::Block(withered), Subject::None); }
    }

    /// A cell reached level 15: it becomes its grown form, or a tree when it is a sapling.
    fn mature<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, pos: BlockPos) {
        let c = w.cell(pos);
        let b = c.block();
        if b.is_air() || c.level() != 15 || c.has(Flag::Burning) || !self.props(ix, w, pos, b).has(Prop::Growth) { return; }
        if let Some(tree) = ix.sapling_tree(b) { self.grow_tree(ix, w, pos, tree); return; }
        let grown = ix.reg.form(b, Form::Grown);
        if grown != b { self.write(w, pos, Cell::new(grown)); }
    }
    fn grow_tree<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, pos: BlockPos, tree: u16) {
        let Some(def) = ix.reg.trees.get(tree as usize) else { return };
        let (trunk, sapling) = (ix.reg.block_id(def.trunk), w.cell(pos).block());
        let mut shape = std::mem::take(&mut self.shape); shape.clear();
        w.tree(tree, pos, &mut shape);
        // gives way to wood: air, soft plants, its own sapling, leaves; leaves only take air
        let gives = |c: Cell| c.is_air() || c.block() == sapling || { let p = ix.bprops(c.block()); !p.has(Prop::Fluid) && (p.get(Prop::Solid) < 50 || p.get(Prop::Hard) <= 5) };
        // it needs the three cells above it and enough of the edit budget to appear in one tick
        let room = !shape.is_empty() && self.stats.edits as usize + shape.len() < l::EDITS_PER_TICK
            && (1..=3).all(|dy| { let p = pos.offset(0, dy, 0); p.in_height() && w.loaded(p) && gives(w.cell(p)) });
        if room {
            for &(p, b) in &shape {
                if b.is_air() || !p.in_height() || !w.loaded(p) { continue; }
                let cur = w.cell(p);
                if cur.is_air() || (b == trunk && gives(cur)) { self.write(w, p, Cell::new(b)); }
            }
            self.note(w, pos, EventKind::BlockChanged { from: ix.reg.block(sapling).key, to: def.trunk });
        }
        shape.clear(); self.shape = shape;
    }
    /// A section that was away for `ticks` gets the growth it missed in closed form: expected visits per cell
    /// times the chance, rounded by one seeded roll. Growth, decay and sunlight only; no rules, no spread.
    fn catch_up<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, s: SectionPos, ticks: u64) {
        let Some(sec) = self.sec(s) else { return };
        if sec.mask & BIT_NATIVE == 0 && self.scopes.is_empty() { return; }
        let mut buf = std::mem::take(&mut self.buf);
        if buf.len() != SECTION_VOLUME { buf.resize(SECTION_VOLUME, Cell::AIR); }
        if w.section_unpack(s, &mut buf) {
            // visits per cell x 10000
            let visits = ticks.min(24_000) * l::RANDOM_TICKS_PER_SECTION as u64 * 10_000 / SECTION_VOLUME as u64;
            let origin = s.origin();
            for (i, &c) in buf.iter().enumerate() {
                if c.is_air() || c.has(Flag::Burning) { continue; }
                let (x, y, z) = local_from_index(i);
                let pos = origin.offset(x as i32, y as i32, z as i32);
                if (if self.scopes.is_empty() { ix.mask_block(c.block()) } else { self.mask(ix, w, pos, c.block()) }) & BIT_NATIVE == 0 { continue; }
                if self.edits_full() { break; }
                let p = *self.props(ix, w, pos, c.block());
                let h = roll(self.env.seed, self.env.now, cell_key(pos), 0xCA7C);
                let b = c.block();
                if p.has(Prop::Decay) && mix(h ^ 1) % 100_000_000 < visits * p.get(Prop::Decay) as u64 * 10 * self.env.decay.min(400) as u64 / 100 {
                    let rotted = ix.reg.form(b, Form::Rotted);
                    if rotted != b { self.write(w, pos, Cell::new(rotted)); continue; }
                }
                if p.has(Prop::Sunfed) && mix(h ^ 2) % 20_000 < visits && !Self::lit_enough(w, pos, &p) {
                    let withered = ix.reg.form(b, Form::Withered);
                    if withered != b { self.write(w, pos, Cell::new(withered)); continue; }
                }
                if p.has(Prop::Growth) && !p.has(Prop::Fluid) && self.env.plants_grow && c.level() < 15 {
                    let gain = visits * p.get(Prop::Growth) as u64 * self.env.growth.min(400) as u64; // levels x 10^8
                    let levels = gain / 100_000_000 + (mix(h ^ 3) % 100_000_000 < gain % 100_000_000) as u64;
                    if levels > 0 { self.write(w, pos, c.set_level((c.level() as u64 + levels).min(15) as u8)); }
                }
            }
        }
        self.buf = buf;
    }
    /// Tick phase "growth": cells that matured this tick, then one section's catch-up.
    pub fn step_growth<W: Sim>(&mut self, w: &mut W) {
        let ix = self.ix.clone();
        self.sync(w);
        if !self.matured.is_empty() {
            let mut m = std::mem::take(&mut self.matured);
            m.sort_unstable(); m.dedup();
            for &p in &m { if self.edits_full() { break; } self.mature(&ix, w, p); }
            m.clear();
            if self.matured.is_empty() { self.matured = m; }
        }
        // one section a tick, and only inside the ring where blocks tick: at the rim the light still depends on who loaded first
        let near = self.catch_q.iter().position(|(s, _)| self.ticks_in(s.column()));
        if let Some((s, ticks)) = near.and_then(|i| self.catch_q.remove(i)) { self.catch_up(&ix, w, s, ticks); }
        self.sync(w);
    }
}
