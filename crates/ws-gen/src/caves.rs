//! Caves, pass 2. Five kinds, all redrawn per column from their own origins, never read from a neighbour:
//!   tunnels    worms that wander up to 110 blocks from a start in their home column
//!   caverns    wide rooms on a 96 block grid; about a third hold an aquifer pool with wen ore under it
//!   grottoes   lumen grottoes on a 352 block grid, y 20..70: glowing ceilings, glowcaps, a pool
//!   hollows    keening hollows on an 800 block grid, y 4..20: crystal halls with quicksilt
//! Water columns and the authored valley keep a roof of rock (`cap`), so no sea, lake or village drains into a cave.
use crate::{noise::{hash2, noise2, seed32}, ColumnBuf, Generator, Landmark};
use ws_types::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Kind { Plain, Flooded, Grotto, Hollow }
/// One room: centre, half sizes and what it holds.
#[derive(Clone, Copy, Debug)] pub struct Cavern { pub x: i32, pub y: i32, pub z: i32, pub rx: i32, pub ry: i32, pub rz: i32, pub kind: Kind, pub seed: u32 }

/// Largest half width of any room.
const ROOM_MAX: i32 = 26;
/// (grid size, chance %, salt) per family: ordinary caverns, grottoes, hollows.
const GRIDS: [(i32, u32, u32); 3] = [(96, 65, 0xCA01), (352, 85, 0xCA02), (800, 80, 0xCA03)];

fn room(g: &Generator, family: usize, gx: i32, gz: i32) -> Option<Cavern> {
    let (size, chance, salt) = GRIDS[family];
    let h = hash2(seed32(g.settings.seed, salt), gx, gz);
    if h % 100 >= chance { return None; }
    let (a, b, c) = (hash2(h, 1, gx), hash2(h, 2, gz), hash2(h, 3, gx ^ gz));
    let (x, z) = (gx.wrapping_mul(size) + (a % size as u32) as i32, gz.wrapping_mul(size) + (b % size as u32) as i32);
    let dy = g.settings.sea_level as i32 - DEFAULT_SEA_LEVEL;
    let r = |v: u32, lo: i32, hi: i32| lo + (v % (hi - lo + 1) as u32) as i32;
    Some(match family {
        0 => { let ry = r(c >> 4, 5, 10); Cavern { x, z, y: (r(c >> 8, 18, 66) + dy).max(ry + 6), rx: r(a >> 12, 9, 20), ry, rz: r(b >> 12, 9, 20), kind: if c % 100 < 35 { Kind::Flooded } else { Kind::Plain }, seed: c } }
        1 => { let ry = r(c >> 4, 6, 9); Cavern { x, z, y: (r(c >> 8, 28, 60) + dy).max(ry + 6), rx: r(a >> 12, 13, 20), ry, rz: r(b >> 12, 13, 20), kind: Kind::Grotto, seed: c } }
        _ => { let ry = r(c >> 4, 5, 7); Cavern { x, z, y: r(c >> 8, 6, 12) + ry, rx: r(a >> 12, 16, 24), ry, rz: r(b >> 12, 16, 24), kind: Kind::Hollow, seed: c } }
    })
}
/// Calls `f` for every room whose centre lies in the box (inclusive).
fn rooms_in(g: &Generator, families: std::ops::Range<usize>, x0: i32, z0: i32, x1: i32, z1: i32, f: &mut dyn FnMut(Cavern)) {
    for fam in families {
        let size = GRIDS[fam].0;
        for gz in z0.div_euclid(size)..=z1.div_euclid(size) { for gx in x0.div_euclid(size)..=x1.div_euclid(size) {
            if let Some(c) = room(g, fam, gx, gz) && c.x >= x0 && c.x <= x1 && c.z >= z0 && c.z <= z1 { f(c); }
        } }
    }
}

/// The cave biome a point lies in, if any: `lumen_grotto` or `keening_hollows`. Ore rules with those biomes use it.
pub fn cave_biome(g: &Generator, x: i32, y: i32, z: i32) -> Option<Sym> {
    let mut out = None;
    rooms_in(g, 1..3, x - ROOM_MAX, z - ROOM_MAX, x + ROOM_MAX, z + ROOM_MAX, &mut |c| {
        let (dx, dy, dz) = ((x - c.x) as f32 / (c.rx + 4) as f32, (y - c.y) as f32 / (c.ry + 5) as f32, (z - c.z) as f32 / (c.rz + 4) as f32);
        if dx * dx + dy * dy + dz * dz < 1.0 { out = Some(if c.kind == Kind::Grotto { sym!("lumen_grotto") } else { sym!("keening_hollows") }); }
    });
    out
}
/// Grottoes and hollows near (x, z), as landmarks at their floor.
pub fn landmarks(g: &Generator, x: i32, z: i32, r: i32, out: &mut Vec<Landmark>) {
    rooms_in(g, 1..3, x - r, z - r, x + r, z + r, &mut |c| {
        let (key, name) = if c.kind == Kind::Grotto { (sym!("lumen_grotto"), "Lumen grotto") } else { (sym!("keening_hollow"), "Keening hollow") };
        out.push(Landmark { key, name: name.into(), at: BlockPos::new(c.x, c.y - c.ry * 6 / 10, c.z), r: c.rx.max(c.rz) as u16 });
    });
}

/// The pool of a room: nothing else may open a cell inside it or right beside it, so no liquid ever stands against air.
#[derive(Clone, Copy)] struct Pool { x: i32, z: i32, ax: f32, az: f32, top: i32, seed: u32 }
struct Ctx<'a> { buf: &'a mut ColumnBuf, cap: [i16; 1024], water: BlockId, reg: &'a Registry, pools: ArrayVec<Pool, 24>, ox: i32, oz: i32 }
impl Ctx<'_> {
    /// Remove one block if the rules allow. Returns true when the cell is now open (or already was).
    #[inline] fn open(&mut self, lx: usize, y: i32, lz: usize, with: Cell, owner: u32) -> bool {
        let i = lx | lz << 5;
        if y < 5 || y > self.cap[i] as i32 { return false; }
        let ci = i | (y as usize) << 10;
        let c = self.buf.cells[ci];
        if c.is_air() { return true; }
        if c.block() == self.water { return false; }
        if with.is_air() || owner != 0 {
            let (x, z) = (self.ox + lx as i32, self.oz + lz as i32);
            for p in &self.pools {
                if p.seed == owner || y > p.top + 1 { continue; }
                let (dx, dz) = ((x - p.x) as f32 * p.ax, (z - p.z) as f32 * p.az);
                if dx * dx + dz * dz < 1.0 { return false; }
            }
        }
        self.buf.cells[ci] = with;
        // Opening the surface: whatever grew on it goes too.
        if y == self.buf.ground[i] as i32 && y + 1 < WORLD_HEIGHT {
            let up = self.buf.cells[ci + 1024];
            if !up.is_air() { let p = self.reg.bprops(up.block()); if p.get(Prop::Solid) == 0 && p.get(Prop::Fluid) == 0 { self.buf.cells[ci + 1024] = Cell::AIR; } }
        }
        true
    }
}

/// Pass 2: remove stone. Stays inside `buf` and is a pure function of world position.
pub fn carve(g: &Generator, buf: &mut ColumnBuf) {
    let (ox, oz) = buf.origin();
    let sea = g.sea_y();
    // Highest y that may be opened at each position.
    let mut cap = [0i16; 1024];
    for i in 0..1024 {
        let (gy, wy) = (buf.ground[i] as i32, buf.water[i] as i32);
        let (x, z) = (ox + (i & 31) as i32, oz + (i >> 5) as i32);
        cap[i] = (if wy > gy { gy - 6 } else if g.valley.as_ref().is_some_and(|v| v.covers(x, z)) { gy - 12 } else if gy <= sea + 3 { gy - 5 } else { gy }) as i16;
    }
    // Dry land beside water inside the column keeps its roof too.
    for i in 0..1024 {
        if buf.water[i] as i32 > buf.ground[i] as i32 {
            let (lx, lz) = ((i & 31) as i32, (i >> 5) as i32);
            for dz in -2..=2 { for dx in -2..=2 { let (nx, nz) = (lx + dx, lz + dz); if (nx | nz) as u32 >= 32 { continue; } let n = nx as usize | (nz as usize) << 5; cap[n] = cap[n].min(buf.ground[n] - 5); } }
        }
    }
    let ids = g.ids;
    let id = |k: &str| g.reg.block_id(Sym::new(k));
    let mut cx = Ctx { buf, cap, water: ids.water, reg: &g.reg, pools: ArrayVec::new(), ox, oz };

    // Rooms first, so tunnels cut through their walls and not through their pools.
    let deco = Deco { lumen: id("lumen"), glowcap: id("glowcap"), moss: id("moss"), mushroom: id("mushroom"), wen: id("wen_ore"), keening: id("keening_shard"), quicksilt: id("quicksilt"), harrow: id("harrow_ore"), glass: id("glasstone"), stone: ids.stone, deep: ids.deepstone, water: ids.water };
    let mut rooms = ArrayVec::<Cavern, 24>::new();
    rooms_in(g, 0..3, ox - ROOM_MAX - 8, oz - ROOM_MAX - 8, ox + 31 + ROOM_MAX + 8, oz + 31 + ROOM_MAX + 8, &mut |c| { let _ = rooms.try_push(c); });
    // Pools reach across column borders, so every room near enough to matter is listed, drawn here or not.
    for c in &rooms { if let Some(top) = pool_top(c) { let _ = cx.pools.try_push(Pool { x: c.x, z: c.z, ax: 1.0 / (c.rx as f32 * 1.2 + 3.0), az: 1.0 / (c.rz as f32 * 1.2 + 3.0), top, seed: c.seed }); } }
    for c in &rooms { cavern(&mut cx, c, &deco, ox, oz); }

    // Tunnels: every column within reach contributes its worms.
    let salt = g.salt("tunnels");
    let dy = g.settings.sea_level as i32 - DEFAULT_SEA_LEVEL;
    let pos = cx.buf.pos;
    for cz in -4..=4 { for cxn in -4..=4 {
        let (hx, hz) = (pos.x + cxn, pos.z + cz);
        let mut r = Rng::from_seed(rng::hash_pos(salt, hx, 0, hz));
        let n = match r.below(100) { 0..=24 => 0, 25..=59 => 1, 60..=84 => 2, _ => 3 };
        for _ in 0..n {
            let start = [(hx * 32 + r.below(32) as i32) as f32, (10 + r.below(38) + r.below(38) + r.below(34)) as f32 + dy as f32, (hz * 32 + r.below(32) as i32) as f32];
            let len = 50 + r.below(61) as i32;
            let radius = 1.9 + r.f32() * 2.1;
            let shaft = r.below(10) == 0;
            let seed = r.next_u64();
            worm(&mut cx, seed, start, len, radius, shaft, 0, ox, oz);
        }
    } }
}

fn unit_vec(r: &mut Rng) -> [f32; 3] {
    loop {
        let v = [r.f32() * 2.0 - 1.0, r.f32() * 2.0 - 1.0, r.f32() * 2.0 - 1.0];
        let l2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
        if l2 > 0.05 && l2 <= 1.0 { let l = l2.sqrt(); return [v[0] / l, v[1] / l, v[2] / l]; }
    }
}

#[allow(clippy::too_many_arguments)]
fn worm(cx: &mut Ctx, seed: u64, start: [f32; 3], len: i32, radius: f32, shaft: bool, depth: u8, ox: i32, oz: i32) {
    let mut r = Rng::from_seed(seed);
    let mut p = start;
    let mut d = unit_vec(&mut r);
    let flat = if shaft { 1.0 } else { 0.3 };
    d[1] *= flat;
    let (mx, mz) = (ox as f32 + 16.0, oz as f32 + 16.0);
    for s in 0..len {
        // Out of reach of this column for good: the rest of the worm cannot matter here.
        let left = (len - s) as f32 + radius + 24.0;
        if (p[0] - mx).abs() > left || (p[2] - mz).abs() > left { return; }
        let j = unit_vec(&mut r);
        d = [d[0] + j[0] * 0.22, (d[1] + j[1] * 0.14) * if shaft { 1.0 } else { 0.94 }, d[2] + j[2] * 0.22];
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(0.01);
        d = [d[0] / l, d[1] / l, d[2] / l];
        if p[1] < 9.0 { d[1] = d[1].abs(); }
        p = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
        let t = s as f32 / len as f32;
        let rad = radius * (0.7 + 0.6 * (1.0 - (2.0 * t - 1.0).abs()));
        if depth == 0 && s == len / 2 && r.below(2) == 0 { let sub = r.next_u64(); worm(cx, sub, p, len / 2, radius * 0.8, false, 1, ox, oz); }
        // Carve a slightly flattened ball.
        let ri = rad.ceil() as i32;
        let (bx, by, bz) = (p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32);
        if bx + ri < ox || bx - ri >= ox + 32 || bz + ri < oz || bz - ri >= oz + 32 { continue; }
        let r2 = rad * rad;
        for z in (bz - ri).max(oz)..=(bz + ri).min(oz + 31) { for x in (bx - ri).max(ox)..=(bx + ri).min(ox + 31) {
            let (fx, fz) = (x as f32 + 0.5 - p[0], z as f32 + 0.5 - p[2]);
            let h2 = fx * fx + fz * fz;
            if h2 > r2 { continue; }
            for y in by - ri..=by + ri {
                let fy = (y as f32 + 0.5 - p[1]) * 1.2;
                if h2 + fy * fy <= r2 { cx.open((x - ox) as usize, y, (z - oz) as usize, Cell::AIR, 0); }
            }
        } }
    }
}

/// y of the top liquid cell of a room's pool. Pools stand in the deepest part of the bowl.
fn pool_top(c: &Cavern) -> Option<i32> { match c.kind { Kind::Flooded => Some(c.y - (c.ry as f32 * 0.18) as i32), Kind::Plain => None, _ => Some(c.y - (c.ry as f32 * 0.5) as i32) } }

struct Deco { lumen: BlockId, glowcap: BlockId, moss: BlockId, mushroom: BlockId, wen: BlockId, keening: BlockId, quicksilt: BlockId, harrow: BlockId, glass: BlockId, stone: BlockId, deep: BlockId, water: BlockId }

fn cavern(cx: &mut Ctx, c: &Cavern, d: &Deco, ox: i32, oz: i32) {
    let (x0, x1, z0, z1) = ((c.x - c.rx - 3).max(ox), (c.x + c.rx + 3).min(ox + 31), (c.z - c.rz - 3).max(oz), (c.z + c.rz + 3).min(oz + 31));
    // Pools stand in the deepest part of the bowl.
    let pool = pool_top(c).unwrap_or(i32::MIN);
    let liquid = Cell::new(if c.kind == Kind::Hollow { if d.quicksilt.is_air() { d.water } else { d.quicksilt } } else { d.water });
    for z in z0..=z1 { for x in x0..=x1 {
        let (dx, dz) = ((x - c.x) as f32 / c.rx as f32, (z - c.z) as f32 / c.rz as f32);
        let edge = noise2(c.seed, x as f64 / 9.0, z as f64 / 9.0) * 0.28;
        let q = 1.0 - (dx * dx + dz * dz) * (1.0 + edge);
        if q <= 0.02 { continue; }
        let half = c.ry as f32 * q.sqrt();
        let roof = c.y + (half * (0.95 + 0.45 * noise2(c.seed ^ 0x5F, x as f64 / 6.0, z as f64 / 6.0))) as i32;
        let floor = c.y - (half * 0.6 * (1.0 + 0.3 * noise2(c.seed ^ 0xA7, x as f64 / 7.0, z as f64 / 7.0))) as i32;
        if roof < floor { continue; }
        let (lx, lz) = ((x - ox) as usize, (z - oz) as usize);
        let h = hash2(c.seed, x, z);
        let roll = h % 100;
        // A stalagmite keeps its foot.
        let spike = if c.kind == Kind::Plain && roll < 3 { 1 + (h >> 8) as i32 % 3 } else { 0 };
        let mut opened = false;
        for y in floor + spike..=roof { opened |= cx.open(lx, y, lz, if y <= pool { liquid } else { Cell::AIR }, c.seed); }
        if !opened || spike > 0 { continue; }
        let i = lx | lz << 5;
        let (below, at, above) = (i | ((floor - 1).max(0) as usize) << 10, i | (floor as usize) << 10, i | ((roof + 1).min(WORLD_HEIGHT - 1) as usize) << 10);
        let rock = |b: BlockId| b == d.stone || b == d.deep;
        let wet = floor <= pool;
        let ground = rock(cx.buf.cells[below].block());
        let ceiling = roof < cx.cap[i] as i32 && rock(cx.buf.cells[above].block());
        let put = |cells: &mut Vec<Cell>, ix: usize, b: BlockId| if !b.is_air() { cells[ix] = Cell::new(b); };
        let cells = &mut cx.buf.cells;
        match c.kind {
            Kind::Plain => if ground && cells[at].is_air() { match roll { 3..=4 => put(cells, at, d.mushroom), 5..=8 => put(cells, at, d.moss), _ => {} } }
            Kind::Flooded => {
                if wet { if ground && roll < 7 { put(cells, below, d.wen); } }
                else if ground && cells[at].is_air() { match roll { 0..=5 => put(cells, at, d.moss), 6..=7 => put(cells, at, d.mushroom), _ => {} } }
            }
            Kind::Grotto => {
                if ceiling && roll < 9 { put(cells, above, d.lumen); }
                if wet { if ground && roll >= 90 { put(cells, below, d.wen); } }
                else if ground && cells[at].is_air() { match roll { 20..=27 => put(cells, at, d.glowcap), 28..=37 => put(cells, at, d.moss), 38..=40 => put(cells, at, d.mushroom), _ => {} } }
            }
            Kind::Hollow => {
                if ceiling { match roll { 0..=2 => put(cells, above, d.keening), 3..=5 => put(cells, above, d.glass), _ => {} } }
                if ground && !wet { match roll { 50..=53 => put(cells, below, d.harrow), 54..=56 if cells[at].is_air() => put(cells, at, d.keening), 57..=58 => put(cells, below, d.glass), _ => {} } }
            }
        }
    } }
}
