//! OWNER: rule engine agent. Native behaviour of properties that is not fire, fluid or growth: heat, cold,
//! porous, corrosion, loose and floating blocks, charge and conduction, explosions.
//! Natives read the effective properties of a block where it stands (`Engine::props`), so a law that changes
//! a property, everywhere or only in one place, changes the physics there.
use crate::rules::{engine::*, eval::{fuel_steps, ignited, is_wet, stores_level}, index::*, with};
use crate::world::World;
use ws_types::{glam::Vec3, limits as l, rng::mix, *};

/// Called by the lead: tick phase "falling" and other per-tick natives, after fluids and fire.
pub fn step(w: &mut World) { crate::rules::falling_bodies(w); with(w, |e, w| e.step_natives(w)) }
/// Called by the lead (Op::Ignite, strikers): set a cell burning if it can burn. True when it caught.
pub fn ignite(w: &mut World, at: BlockPos, by: EntityId) -> bool { with(w, |e, w| e.ignite(w, at, by)) }
/// Called by the lead (Op::Explode): budgeted explosion.
pub fn explode(w: &mut World, at: BlockPos, r: u8, power: u8, by: EntityId) { with(w, |e, _| e.explode_at(at, r, power, by)) }

/// Loose blocks that may be in flight as bodies at once; the rest move cell by cell.
pub const FALL_BODIES: u32 = 96;

impl Engine {
    /// Random tick of one cell: every native that works on random ticks, in a fixed order. Edits are deferred.
    pub(crate) fn native_tick<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, pos: BlockPos, c: Cell) {
        if c.has(Flag::Burning) { return; } // the fire step owns burning cells
        let p = *self.props(ix, w, pos, c.block());
        let h = roll(self.env.seed, self.env.now, cell_key(pos), 0x9A71);
        use Prop::*;
        if p.has(Growth) && !p.has(Fluid) { self.grow(ix, w, pos, c, &p, mix(h ^ 1)); }
        if p.has(Spread) { self.spread(ix, w, pos, c, &p, mix(h ^ 2)); }
        if p.has(Porous) { self.soak(ix, w, pos, c, &p, mix(h ^ 3)); }
        if p.has(Heat) { self.heat(ix, w, pos, p.get(Heat), mix(h ^ 4)); }
        if p.has(Cold) { self.cold(ix, w, pos, p.get(Cold)); }
        if p.has(Corrosive) { self.corrode(ix, w, pos, c, p.get(Corrosive), mix(h ^ 5)); }
        if p.has(Decay) { self.decay(ix, w, pos, c, &p, mix(h ^ 6)); }
        if p.has(Sunfed) || p.has(Thirsty) { self.wither(ix, w, pos, c, &p, mix(h ^ 7)); }
        if c.has(Flag::Wet) && !p.has(Wet) && mix(h ^ 8) & 3 == 0 && !self.wet_beside(ix, w, pos) { self.edit(w, pos, EditOp::Flag(Flag::Wet, false), Subject::None); }
    }
    /// Random tick of an entity: hot, cold and wet bodies act on the cells around their feet.
    pub(crate) fn native_entity_tick<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, e: &EntRef) {
        let h = roll(self.env.seed, self.env.now, e.id.0 as u64, 0x9A72);
        if e.props.has(Prop::Heat) || e.flags & Flag::Burning as u8 != 0 { self.heat(ix, w, e.cell(), e.props.get(Prop::Heat).max(if e.flags & Flag::Burning as u8 != 0 { 60 } else { 0 }), h); }
        if e.props.has(Prop::Cold) { self.cold(ix, w, e.cell(), e.props.get(Prop::Cold)); }
        // a burning body burns out by itself: Fuel decides for how long (about 3 s with none, 48 s at 100)
        if e.flags & Flag::Burning as u8 != 0 && mix(h ^ 9).is_multiple_of(fuel_steps(&e.props) as u64) && w.set_ent_flag(e.id, Flag::Burning, false) {
            self.push(Ev::on(Trig::FlagCleared(Flag::Burning), Subject::Ent(e.id), e.cell()));
        }
        if e.props.has(Prop::Wet) || e.flags & Flag::Wet as u8 != 0 {
            for f in Face::ALL { let q = e.cell().step(f); if w.cell(q).has(Flag::Burning) { self.edit(w, q, EditOp::Flag(Flag::Burning, false), Subject::Ent(e.id)); } }
        }
    }
    fn wet_beside<W: Sim>(&self, ix: &RuleIndex, w: &W, pos: BlockPos) -> bool {
        Face::ALL.iter().any(|f| { let q = pos.step(*f); let n = w.cell(q); !n.is_air() && is_wet(n, &self.props(ix, w, q, n.block())) })
    }
    pub(crate) fn can_light(&self, at: BlockPos) -> bool {
        self.burning < FIRE_ACTIVE_CAP && self.burning_in.get(&RegionId::of(at)).copied().unwrap_or(0) < FIRE_REGION_CAP
    }
    /// Heat v at `pos`: lights one neighbour, melts what melts, dries what is wet.
    fn heat<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, pos: BlockPos, v: u8, h: u64) {
        let lit = Face::ALL[(h % 6) as usize];
        for f in Face::ALL {
            let q = pos.step(f);
            let n = w.cell(q);
            if n.is_air() { continue; }
            let (nb, np) = (n.block(), self.props(ix, w, q, n.block()));
            if np.has(Prop::Meltable) && np.get(Prop::Meltable) as u32 + v as u32 >= 100 && ix.reg.form(nb, Form::Melted) != nb {
                self.edit(w, q, EditOp::Block(ix.reg.form(nb, Form::Melted)), Subject::None);
                continue;
            }
            if n.has(Flag::Wet) { self.edit(w, q, EditOp::Flag(Flag::Wet, false), Subject::None); }
            let dried = ix.reg.form(nb, Form::Dried);
            if dried != nb && is_wet(n, &np) && (h >> 20) & 1 == 0 { self.edit(w, q, EditOp::Block(dried), Subject::None); continue; }
            if f == lit && self.env.fire_spreads && ignited(self, ix, w, q, n).is_some() {
                let chance = v as u64 * np.get(Prop::Flammable) as u64; // percent x 100
                if (h >> 8) % 10_000 < chance && self.can_light(q) && !self.edits_full() && self.charge_native(q, 2) && self.edit(w, q, EditOp::Flag(Flag::Burning, true), Subject::None) {
                    self.stats.ignitions += 1;
                    self.note(w, q, EventKind::Ignited { block: ix.reg.block(nb).key });
                }
            }
        }
    }
    /// Cold v at `pos`: puts out neighbours and freezes what freezes.
    fn cold<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, pos: BlockPos, v: u8) {
        for f in Face::ALL {
            let q = pos.step(f);
            let n = w.cell(q);
            if n.is_air() { continue; }
            if n.has(Flag::Burning) { self.edit(w, q, EditOp::Flag(Flag::Burning, false), Subject::None); continue; }
            let (nb, np) = (n.block(), self.props(ix, w, q, n.block()));
            // only still fluid freezes, or thin sheets of flow would turn into full blocks
            if np.has(Prop::Freezable) && np.get(Prop::Freezable) as u32 + v as u32 >= 100 && ix.reg.form(nb, Form::Frozen) != nb && (!np.has(Prop::Fluid) || n.level() == 0) {
                self.edit(w, q, EditOp::Block(ix.reg.form(nb, Form::Frozen)), Subject::None);
            }
        }
    }
    fn soak<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, pos: BlockPos, c: Cell, p: &Props, h: u64) {
        if is_wet(c, p) || h % 100 >= p.get(Prop::Porous) as u64 || !self.wet_beside(ix, w, pos) { return; }
        let soaked = ix.reg.form(c.block(), Form::Soaked);
        if p.get(Prop::Porous) >= 50 && soaked != c.block() { self.edit(w, pos, EditOp::Block(soaked), Subject::None); }
        else { self.edit(w, pos, EditOp::Flag(Flag::Wet, true), Subject::None); }
    }
    fn corrode<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, pos: BlockPos, c: Cell, v: u8, h: u64) {
        let q = pos.step(Face::ALL[(h % 6) as usize]);
        let n = w.cell(q);
        if n.is_air() || n.block() == c.block() { return; }
        let np = self.props(ix, w, q, n.block());
        if np.get(Prop::Hard) >= v || np.has(Prop::Fluid) || np.has(Prop::Corrosive) || self.edits_full() || !self.charge_native(q, 2) { return; }
        if self.edit(w, q, EditOp::Block(BlockId::AIR), Subject::Cell(pos)) && self.fizzles < 8 { self.fizzles += 1; w.fx(q, sym!("fizzle"), Sym::NONE); }
    }

    // ------------------------------------------------------------ ignition and explosions
    /// Light a cell by hand or by op. Not budgeted: someone meant it.
    pub fn ignite<W: Sim>(&mut self, w: &mut W, at: BlockPos, by: EntityId) -> bool {
        let ix = self.ix.clone();
        self.see_scopes(w);
        let c = w.cell(at);
        let Some(lit) = ignited(self, &ix, w, at, c) else { return false };
        if !self.write(w, at, lit) { return false; }
        self.stats.ignitions += 1;
        w.emit(at, by, EventKind::Ignited { block: ix.reg.block(c.block()).key });
        true
    }
    /// Queue a budgeted explosion; it goes off in the next natives phase.
    pub fn explode_at(&mut self, at: BlockPos, r: u8, power: u8, by: EntityId) {
        self.boom(Boom { pos: at, r: r.clamp(1, l::EFFECT_RADIUS), power: power.min(100), depth: 0, by, paid: false, tries: 0 });
    }
    fn step_booms<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W) {
        if self.booms.is_empty() { return; }
        let booms = std::mem::take(&mut self.booms);
        let mut later: ArrayVec<Boom, 256> = ArrayVec::new();
        for mut b in booms {
            if self.edits_full() { later.push(b); continue; }
            if !b.paid && !self.charge_boom(b.r) {
                b.tries += 1;
                if b.tries < 60 { later.push(b); } else { let c = w.cell(b.pos); if self.props(ix, w, b.pos, c.block()).has(Prop::Explosive) { self.write(w, b.pos, Cell::AIR); } } // a dud
                continue;
            }
            self.explode_now(ix, w, b);
        }
        self.boom_waiting = !later.is_empty();
        for b in later { self.boom(b); }
    }
    fn explode_now<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, b: Boom) {
        let c0 = w.cell(b.pos);
        if !c0.is_air() && self.props(ix, w, b.pos, c0.block()).has(Prop::Explosive) { self.write(w, b.pos, Cell::AIR); }
        let r = b.r as i32;
        let (rf, power) = (r as f32, b.power as f32);
        let h = roll(self.env.seed, self.env.now, cell_key(b.pos), 0xB003);
        for dy in -r..=r { for dz in -r..=r { for dx in -r..=r {
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 > r * r || d2 == 0 { continue; }
            let p = b.pos.offset(dx, dy, dz);
            if !p.in_height() { continue; }
            let c = w.cell(p);
            if c.is_air() { continue; }
            let pr = self.props(ix, w, p, c.block());
            if pr.has(Prop::Fluid) || pr.get(Prop::Hard) >= 100 { continue; }
            let s = power * (rf - (d2 as f32).sqrt()) / rf;
            if pr.has(Prop::Explosive) {
                // caught in the blast: goes off next tick, until the chain is four deep
                if b.depth < l::CHAIN_DEPTH { let v = pr.get(Prop::Explosive); self.boom(Boom { pos: p, r: (v / 12).clamp(1, 8), power: v, depth: b.depth + 1, by: b.by, paid: false, tries: 0 }); }
                else if !self.edits_full() { self.write(w, p, Cell::AIR); }
                continue;
            }
            if (pr.get(Prop::Hard) as f32 + pr.get(Prop::Armor) as f32 * 0.5) < s && !self.edits_full() {
                if mix(h ^ cell_key(p)) & 3 == 0 { w.drop_loot(p, c.block()); }
                if ix.mask_block(c.block()) & (1 << 3) != 0 { self.push(Ev::cell(Trig::Broken, p).by(if b.by.is_none() { Subject::Cell(b.pos) } else { Subject::Ent(b.by) }).slot(c.block().0 as u32)); }
                self.write(w, p, Cell::AIR);
            }
        } } }
        let mut ids = std::mem::take(&mut self.ids); ids.clear();
        let center = b.pos.center();
        w.near(center, rf + 1.0, 64, &mut ids);
        for id in &ids {
            let Some(x) = w.ent(*id) else { continue };
            let to = x.pos + Vec3::new(0.0, 0.5, 0.0) - center;
            let d = to.length();
            if d >= rf { continue; }
            let k = (rf - d) / rf;
            let dmg = (power * 0.25 * k) as u16;
            if dmg > 0 { w.hurt(*id, dmg, DamageKind::Blunt, b.by); }
            w.push(*id, (if d > 0.01 { to / d } else { Vec3::Y } + Vec3::new(0.0, 0.3, 0.0)) * power * k);
        }
        ids.clear(); self.ids = ids;
        self.stats.explosions += 1;
        w.emit(b.pos, b.by, EventKind::Exploded { r: b.r });
        w.fx(b.pos, sym!("crumble"), sym!("explode"));
    }

    // ------------------------------------------------------------ loose blocks
    fn step_falling<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W) {
        let now = self.env.now;
        let due = self.fall.take(now);
        let mut i = 0;
        while i < due.len() {
            if self.stats.falling as usize >= FALL_CELLS_PER_TICK || self.edits_full() { break; }
            let p = due[i]; i += 1;
            let fell = self.fall.pop(p);
            self.stats.falling += 1;
            self.fall_cell(ix, w, p, fell);
        }
        self.fall.done(now, due, i);
    }
    /// Air, or something soft enough to be crushed by what falls into it.
    pub(crate) fn open<W: Sim>(&self, ix: &RuleIndex, w: &W, p: BlockPos) -> bool {
        if !p.in_height() || !w.loaded(p) { return false; }
        let c = w.cell(p);
        c.is_air() || { let pr = self.props(ix, w, p, c.block()); pr.get(Prop::Solid) < 50 && !pr.has(Prop::Fluid) && pr.get(Prop::Hard) <= 10 }
    }
    fn fluid_at<W: Sim>(&self, ix: &RuleIndex, w: &W, q: BlockPos) -> bool { let x = w.cell(q); !x.is_air() && self.props(ix, w, q, x.block()).has(Prop::Fluid) }
    fn fall_cell<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, p: BlockPos, fell: u8) {
        let c = w.cell(p);
        if c.is_air() { return; }
        let pr = *self.props(ix, w, p, c.block());
        let loose = pr.get(Prop::Loose);
        if loose == 0 { return; }
        let now = self.env.now;
        for f in Face::ALL { let q = p.step(f); let n = w.cell(q); if !n.is_air() && self.props(ix, w, q, n.block()).has(Prop::Sticky) { return; } }
        let up = pr.get(Prop::Levity) > 50;
        // floats: rises through fluid instead of resting under it
        if pr.get(Prop::Buoyant) >= 50 && !up {
            if self.fluid_at(ix, w, p.up()) && w.loaded(p.up()) { let a = w.cell(p.up()); self.write(w, p.up(), c); self.write(w, p, a); self.fall.push(now, 4, p.up(), 0, WATER_ACTIVE_CAP); return; }
            if self.fluid_at(ix, w, p.down()) { return; }
        }
        let q = if up { p.up() } else { p.down() };
        if self.open(ix, w, q) {
            // it starts to fall: as a body the player can watch where that is possible, else cell by cell
            if fell == 0 && self.bodies(w) < FALL_BODIES && w.fall_entity(p, c, up) { self.bodies.1 += 1; return; }
            self.write(w, q, c); self.write(w, p, Cell::AIR);
            self.fall.push(now, 2, q, fell.saturating_add(1).min(200), WATER_ACTIVE_CAP);
            return;
        }
        if self.fluid_at(ix, w, q) && q.in_height() && w.loaded(q) && !up {
            // sinks: trades places with the fluid, one cell every four ticks
            let t = w.cell(q);
            self.write(w, q, c); self.write(w, p, t);
            self.fall.push(now, 4, q, 1, WATER_ACTIVE_CAP);
            return;
        }
        if fell > 0 {
            match self.landed(ix, w, p, c, fell) {
                Landing::Gone => return,
                Landing::BrokeThrough => { self.fall.push(now, 2, p, fell, WATER_ACTIVE_CAP); return; }
                Landing::Rests => {}
            }
        }
        // slides off a pillar: the side and the cell under it are open
        if loose >= 70 && !up {
            let h = roll(self.env.seed, now, cell_key(p), 0x511D);
            for k in 0..4 {
                let s = p.step(Face::SIDES[(k + (h % 4) as usize) % 4]);
                if self.open(ix, w, s) && self.open(ix, w, s.down()) && w.cell(s).is_air() {
                    self.write(w, s, c); self.write(w, p, Cell::AIR);
                    self.fall.push(now, 2, s, fell, WATER_ACTIVE_CAP);
                    return;
                }
            }
        }
    }
    /// Loose blocks in flight as bodies, counted once per tick.
    fn bodies<W: Sim>(&mut self, w: &W) -> u32 {
        if self.bodies.0 != self.env.now { self.bodies = (self.env.now, w.falling_bodies()); }
        self.bodies.1
    }
    /// A block that fell `fell` cells has come to rest in `p`: it hurts what it lands on (Mass / 5), shatters
    /// if it is brittle enough, and breaks brittle ground under it.
    pub fn landed<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, p: BlockPos, c: Cell, fell: u8) -> Landing {
        let pr = *self.props(ix, w, p, c.block());
        let under = if pr.get(Prop::Levity) > 50 { p.up() } else { p.down() };
        let t = w.cell(under);
        if t.is_air() { return Landing::Rests; }
        let impulse = (pr.get(Prop::Mass) as u32 * fell as u32 / 4).min(100);
        let dmg = (pr.get(Prop::Mass) / 5) as u16;
        if dmg > 0 {
            let mut ids = std::mem::take(&mut self.ids); ids.clear();
            w.near(p.center(), 0.9, 8, &mut ids);
            for id in &ids { w.hurt(*id, dmg, DamageKind::Blunt, EntityId::NONE); }
            ids.clear(); self.ids = ids;
        }
        if fell >= 2 && self.fizzles < 8 { self.fizzles += 1; w.fx(p, sym!("dust"), Sym::NONE); }
        let tp = *self.props(ix, w, under, t.block());
        if tp.has(Prop::Brittle) && impulse + tp.get(Prop::Brittle) as u32 > 100 && tp.get(Prop::Hard) < 100 { self.shatter(w, under, t, &tp); return Landing::BrokeThrough; }
        if pr.has(Prop::Brittle) && impulse + pr.get(Prop::Brittle) as u32 > 100 { self.shatter(w, p, c, &pr); return Landing::Gone; }
        Landing::Rests
    }
    /// A brittle block breaks without drops; an explosive one goes off.
    fn shatter<W: Sim>(&mut self, w: &mut W, p: BlockPos, c: Cell, pr: &Props) {
        self.write(w, p, Cell::AIR);
        if self.ix.mask_block(c.block()) & (1 << 3) != 0 { self.push(Ev::cell(Trig::Broken, p).slot(c.block().0 as u32)); }
        if pr.has(Prop::Explosive) { let v = pr.get(Prop::Explosive); self.boom(Boom { pos: p, r: (v / 12).clamp(1, 8), power: v, depth: 0, by: EntityId::NONE, paid: false, tries: 0 }); }
    }

    // ------------------------------------------------------------ charge
    fn charge_level<W: Sim>(&self, ix: &RuleIndex, w: &W, p: BlockPos, c: Cell) -> u8 { if stores_level(self, ix, w, p, c) { c.level() } else { 0 } }
    fn charged<W: Sim>(&self, ix: &RuleIndex, w: &W, q: BlockPos, n: Cell, range: u8) -> Cell {
        let c = n.set_flag(Flag::Charged, true);
        if stores_level(self, ix, w, q, n) { c.set_level(range.min(self.props(ix, w, q, n.block()).get(Prop::Conductive) / 5).min(15)) } else { c }
    }
    /// An uncharged conductor beside `p`?
    fn can_feed<W: Sim>(&self, ix: &RuleIndex, w: &W, p: BlockPos) -> bool {
        Face::ALL.iter().any(|f| { let q = p.step(*f); let n = w.cell(q); !n.is_air() && !n.has(Flag::Charged) && self.props(ix, w, q, n.block()).has(Prop::Conductive) })
    }
    fn step_charge<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W) {
        let now = self.env.now;
        // a charge hops to conductive neighbours, one cell per tick, losing one step of range each hop
        let due = self.hop.take(now);
        for &p in &due {
            self.hop.pop(p);
            let c = w.cell(p);
            if !c.has(Flag::Charged) { continue; }
            let range = self.charge_level(ix, w, p, c);
            if range <= 1 { continue; } // the last cell in reach is charged but passes nothing on
            for f in Face::ALL {
                let q = p.step(f);
                let n = w.cell(q);
                if n.is_air() || n.has(Flag::Charged) || !self.props(ix, w, q, n.block()).has(Prop::Conductive) || self.edits_full() { continue; }
                let nc = self.charged(ix, w, q, n, range - 1);
                self.write(w, q, nc);
            }
        }
        self.hop.done(now, due, usize::MAX);
        // a charge lasts while a source or a stronger charged neighbour feeds it
        let due = self.chk.take(now);
        for &p in &due {
            self.chk.pop(p);
            let c = w.cell(p);
            if !c.has(Flag::Charged) { continue; }
            let mine = self.charge_level(ix, w, p, c);
            let fed = self.props(ix, w, p, c.block()).has(Prop::Charged) || Face::ALL.iter().any(|f| {
                let q = p.step(*f);
                let n = w.cell(q);
                !n.is_air() && (self.props(ix, w, q, n.block()).has(Prop::Charged) || (n.has(Flag::Charged) && self.charge_level(ix, w, q, n) > mine))
            });
            if fed {
                self.chk.push(now, CHARGE_CHECK, p, 0, WATER_ACTIVE_CAP);
                // a live cell also charges conductors that were put beside it later (a wire joined to a live wire)
                if mine > 1 && self.can_feed(ix, w, p) { self.hop.push(now, 1, p, 0, WATER_ACTIVE_CAP); }
            } else {
                let off = self.apply_op(ix, w, p, c, EditOp::Flag(Flag::Charged, false));
                self.write(w, p, off);
            }
        }
        self.chk.done(now, due, usize::MAX);
        // blocks with the Charged property feed their conductive neighbours every 10 ticks
        let due = self.src.take(now);
        for &p in &due {
            self.src.pop(p);
            let c = w.cell(p);
            if c.is_air() || !self.props(ix, w, p, c.block()).has(Prop::Charged) { continue; }
            for f in Face::ALL {
                let q = p.step(f);
                let n = w.cell(q);
                if n.is_air() || n.has(Flag::Charged) || self.props(ix, w, q, n.block()).get(Prop::Conductive) < 5 || self.edits_full() { continue; }
                let nc = self.charged(ix, w, q, n, 15);
                self.write(w, q, nc);
            }
            self.src.push(now, 10, p, 0, WATER_ACTIVE_CAP);
        }
        self.src.done(now, due, usize::MAX);
    }

    /// Tick phase "falling": loose blocks, charge, explosions.
    pub fn step_natives<W: Sim>(&mut self, w: &mut W) {
        let ix = self.ix.clone();
        self.sync(w);
        self.step_falling(&ix, w);
        self.step_charge(&ix, w);
        self.sync(w);
        self.step_booms(&ix, w);
        self.sync(w);
    }
}

/// What became of a block that landed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Landing { Rests, /** it shattered */ Gone, /** the ground under it broke: it falls on */ BrokeThrough }
