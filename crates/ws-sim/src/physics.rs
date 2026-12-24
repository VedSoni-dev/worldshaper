//! Collision, raycasts and what a body touches. Shared by the player, creatures and dropped items.
//! Shapes collide and are aimed at as they are drawn (ws-voxel `mesh_shapes.rs`): slabs, stairs, fences,
//! panes, doors, carpets, posts, lumps collide; ladders, crops, torches and plants are only aimed at.
use crate::world::World;
use glam::Vec3;
use ws_types::*;

pub const EPS: f32 = 0.001;
/// Base gravity in m/s^2. Tuned so a 8.4 m/s jump clears 1.25 m with a quick fall (crisp, not floaty).
pub const GRAVITY: f32 = 28.0;
pub const TERMINAL: f32 = 54.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Body {
    /// Feet centre.
    pub pos: Vec3, pub vel: Vec3, pub half_w: f32, pub height: f32,
    pub on_ground: bool, pub in_fluid: bool, pub hit_wall: bool, pub hit_ceiling: bool,
    /// 0..=1 of the body height under fluid.
    pub fluid_depth: f32,
    /// Overlaps a climbable cell; value = its Climbable.
    pub climbing: u8,
    /// Block under the feet (AIR in the air).
    pub ground: BlockId,
    /// Downward speed in m/s at the moment of landing this move, else 0.
    pub fall: f32,
    /// Height stepped up this move (for camera smoothing).
    pub stepped: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit { pub pos: BlockPos, pub face: Face, pub t: f32 }

/// What the cells overlapping a body do to it. Values are the strongest effective props found.
#[derive(Clone, Copy, Debug, Default)]
pub struct Contact { pub slow_pct: u8, pub sticky: u8, pub heat: u8, pub cold: u8, pub sharp: u8, pub toxic: u8, pub corrosive: u8, pub charged: u8, pub healing: u8, pub burning: bool, pub wet: bool, pub fluid: BlockId, pub first: BlockPos, pub any: bool }

/// Gravity after the world option and the Gravity dial.
#[inline] pub fn gravity(w: &World) -> f32 { GRAVITY * w.settings.gravity_pct as f32 / 100.0 * w.dial(Dial::Gravity) as f32 / 100.0 }

// ------------------------------------------------------------------ shapes

/// Per block id, rebuilt with the registry: bit 0 collides (Solid >= 50), bit 1 not a plain cube, bit 2 fluid,
/// bit 3 an opaque full cube (fences and panes join it, torches and ladders hang on it).
pub const L_SOLID: u8 = 1; pub const L_SHAPED: u8 = 2; pub const L_FLUID: u8 = 4; pub const L_WALL: u8 = 8;
pub fn shape_lut(reg: &Registry) -> Vec<u8> {
    reg.blocks.iter().enumerate().map(|(i, d)| {
        if i == 0 { return 0; }
        let p = reg.bprops(BlockId(i as u16));
        let cube = matches!(d.shape, Shape::Cube | Shape::Liquid);
        let fluid = p.has(Prop::Fluid) || d.shape == Shape::Liquid;
        let solid = p.get(Prop::Solid) >= 50 && !fluid;
        let bit = |on: bool, b: u8| if on { b } else { 0 };
        bit(solid, L_SOLID) | bit(!cube, L_SHAPED) | bit(fluid, L_FLUID) | bit(solid && cube && p.get(Prop::Opaque) >= 90, L_WALL)
    }).collect()
}
#[inline] fn lut(w: &World, b: BlockId) -> u8 { w.ids.shape.get(b.0 as usize).copied().unwrap_or(0) }

/// A box in sixteenths of the cell, as the mesher draws it. `hi[1]` may reach 24 (fences stop a jump).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bx { pub lo: [i8; 3], pub hi: [i8; 3] }
pub type Boxes = ArrayVec<Bx, 6>;
#[inline] const fn bx(lo: [i8; 3], hi: [i8; 3]) -> Bx { Bx { lo, hi } }
/// Turn a box given for facing +X to side `f` (0 +X, 1 -X, 2 +Z, 3 -Z), like the mesher's `rbx`.
fn rbx(f: u8, lo: [i8; 3], hi: [i8; 3]) -> Bx {
    let r = |p: [i8; 3]| match f & 3 { 0 => p, 1 => [16 - p[0], p[1], 16 - p[2]], 2 => [16 - p[2], p[1], p[0]], _ => [p[2], p[1], 16 - p[0]] };
    let (a, b) = (r(lo), r(hi));
    Bx { lo: [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])], hi: [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])] }
}
const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// The boxes of a shaped cell. `collide` = what a body bumps into (fences are 1.5 m tall, plants are nothing);
/// otherwise what the crosshair can pick (everything drawn, inside the cell).
pub fn shape_boxes(w: &World, p: BlockPos, c: Cell, collide: bool, out: &mut Boxes) {
    out.clear();
    let b = c.block(); let l = lut(w, b);
    if b.is_air() || (collide && l & L_SOLID == 0) { return; }
    let d = w.reg.block(b); let lv = c.level(); let f = lv & 3;
    let wall = |i: usize| lut(w, w.block(p.offset(SIDES[i].0, 0, SIDES[i].1))) & L_WALL != 0;
    let joins = |i: usize| { let n = w.block(p.offset(SIDES[i].0, 0, SIDES[i].1)); let ln = lut(w, n); ln & L_WALL != 0 || (!n.is_air() && w.reg.block(n).shape == d.shape) || (d.shape == Shape::Pane && ln & L_SOLID != 0 && ln & L_SHAPED == 0) };
    match d.shape {
        Shape::Cube => out.push(bx([0, 0, 0], [16, 16, 16])),
        Shape::Liquid => {}
        Shape::Slab => out.push(if lv & 1 != 0 { bx([0, 8, 0], [16, 16, 16]) } else { bx([0, 0, 0], [16, 8, 16]) }),
        Shape::Stairs => {
            if lv & 4 != 0 { out.push(bx([0, 8, 0], [16, 16, 16])); out.push(rbx(f, [8, 0, 0], [16, 8, 16])); }
            else { out.push(bx([0, 0, 0], [16, 8, 16])); out.push(rbx(f, [8, 8, 0], [16, 16, 16])); }
        }
        Shape::Post => out.push(bx([5, 0, 5], [11, 16, 11])),
        Shape::Fence => {
            let top = if collide { 24 } else { 16 };
            out.push(bx([6, 0, 6], [10, top, 10]));
            for i in 0..4 { if joins(i) { out.push(rbx(i as u8, [10, 0, 7], [16, top, 9])); } }
        }
        Shape::Pane => {
            let c = [joins(0), joins(1), joins(2), joins(3)]; let none = !c.contains(&true);
            if none || c[0] || c[1] { out.push(bx([if none || c[1] { 0 } else { 7 }, 0, 7], [if none || c[0] { 16 } else { 9 }, 16, 9])); }
            if none || c[2] || c[3] { out.push(bx([7, 0, if none || c[3] { 0 } else { 7 }], [9, 16, if none || c[2] { 16 } else { 9 }])); }
        }
        Shape::Carpet => out.push(bx([0, 0, 0], [16, 1, 16])),
        Shape::Door => out.push(if lv & 4 != 0 { rbx(f, [0, 0, 13], [16, 16, 16]) } else { rbx(f, [13, 0, 0], [16, 16, 16]) }),
        Shape::Lump => { if collide { out.push(bx([1, 0, 1], [15, 10, 15])); } else { out.push(bx([1, 0, 1], [15, 12, 15])); } }
        Shape::Crystal => out.push(bx([2, 0, 2], [14, 12, 14])),
        Shape::Mushroom => out.push(bx([3, 0, 3], [13, 11, 13])),
        // never in the way, but there to be aimed at
        Shape::Ladder => { if !collide { let i = if wall(f as usize) { f } else { (0..4).find(|&i| wall(i)).unwrap_or(f as usize) as u8 }; out.push(rbx(i, [13, 0, 0], [16, 16, 16])); } }
        Shape::Torch => { if !collide {
            let below = lut(w, w.block(p.down())) & L_WALL != 0;
            match (0..4).find(|&i| wall(i)) { Some(i) if !below => out.push(rbx(i as u8, [8, 3, 5], [16, 16, 11])), _ => out.push(bx([5, 0, 5], [11, 14, 11])) }
        } }
        Shape::Crop => { if !collide { out.push(bx([0, 0, 0], [16, 4 + lv as i8 * 12 / 15, 16])); } }
        Shape::Cross => { if !collide { out.push(bx([2, 0, 2], [14, 14, 14])); } }
        Shape::Tuft => { if !collide { out.push(bx([1, 0, 1], [15, 7, 15])); } }
        Shape::Hanging => { if !collide { out.push(bx([2, 5, 2], [14, 16, 14])); } }
    }
}

/// Calls `f(lo, hi)` in world metres for every collision box that the body box at `pos` overlaps.
/// Returns true when there was at least one.
fn each_hit(w: &World, pos: Vec3, half_w: f32, height: f32, mut f: impl FnMut(Vec3, Vec3)) -> bool {
    let (ax, bx_) = (pos.x - half_w + EPS, pos.x + half_w - EPS);
    let (ay, by) = (pos.y + EPS, pos.y + height - EPS);
    let (az, bz) = (pos.z - half_w + EPS, pos.z + half_w - EPS);
    let (x0, x1, z0, z1) = (ax.floor() as i32, bx_.floor() as i32, az.floor() as i32, bz.floor() as i32);
    // one row lower: a fence below reaches half a metre into this row
    let (y0, y1) = (ay.floor() as i32, by.floor() as i32);
    let mut any = false; let mut boxes = Boxes::new();
    for y in y0 - 1..=y1 { for z in z0..=z1 { for x in x0..=x1 {
        let p = BlockPos::new(x, y, z);
        let c = w.get_cell(p); if c.is_air() { continue; }
        let l = lut(w, c.block());
        if l & L_SOLID == 0 { continue; }
        if l & L_SHAPED == 0 {
            if y >= y0 { any = true; f(Vec3::new(x as f32, y as f32, z as f32), Vec3::new(x as f32 + 1.0, y as f32 + 1.0, z as f32 + 1.0)); }
            continue;
        }
        shape_boxes(w, p, c, true, &mut boxes);
        for b in &boxes {
            let lo = Vec3::new(x as f32 + b.lo[0] as f32 / 16.0, y as f32 + b.lo[1] as f32 / 16.0, z as f32 + b.lo[2] as f32 / 16.0);
            let hi = Vec3::new(x as f32 + b.hi[0] as f32 / 16.0, y as f32 + b.hi[1] as f32 / 16.0, z as f32 + b.hi[2] as f32 / 16.0);
            if bx_ > lo.x && ax < hi.x && by > lo.y && ay < hi.y && bz > lo.z && az < hi.z { any = true; f(lo, hi); }
        }
    } } }
    any
}
#[inline] fn overlaps(w: &World, pos: Vec3, half_w: f32, height: f32) -> bool { each_hit(w, pos, half_w, height, |_, _| {}) }

/// True when the box overlaps nothing solid.
pub fn box_free(w: &World, pos: Vec3, half_w: f32, height: f32) -> bool { !overlaps(w, pos, half_w, height) }

/// Move a body by `vel * TICK_DT` against what is solid. `step_up` is the ledge height it may walk up without
/// jumping while on the ground (0 = none): 0.6 takes slabs, stairs and carpets, 1.05 a full block.
pub fn move_body(w: &World, b: &mut Body, step_up: f32) {
    let delta = b.vel * TICK_DT;
    let was_ground = b.on_ground;
    b.hit_wall = false; b.hit_ceiling = false; b.fall = 0.0; b.stepped = 0.0;
    // buried (a block appeared around the body): rise out if there is room within a block, else walk free
    if overlaps(w, b.pos, b.half_w, b.height) {
        let mut freed = false;
        for i in 1..=12 { let up = Vec3::new(b.pos.x, b.pos.y + i as f32 * 0.1, b.pos.z); if !overlaps(w, up, b.half_w, b.height) { b.pos = up; freed = true; break; } }
        if !freed { b.pos += Vec3::new(delta.x, 0.0, delta.z); b.vel.y = 0.0; b.on_ground = true; b.hit_wall = true; return; }
    }
    let n = ((delta.abs().max_element() / 0.4).ceil() as i32).clamp(1, 16);
    let step = delta / n as f32;
    let mut grounded = false;
    for _ in 0..n {
        // vertical first so that landing and head bumps are exact
        if step.y != 0.0 {
            let mut p = b.pos; p.y += step.y;
            if step.y < 0.0 {
                // the highest top we came down onto
                let mut top = f32::MIN; let feet = b.pos.y;
                if each_hit(w, p, b.half_w, b.height, |_, hi| if hi.y <= feet + 2.0 * EPS && hi.y > top { top = hi.y }) {
                    p.y = if top > f32::MIN { top } else { feet };
                    if overlaps(w, p, b.half_w, b.height) { p.y = feet; }
                    if b.vel.y < 0.0 { b.fall = b.fall.max(-b.vel.y); }
                    grounded = true; b.vel.y = 0.0;
                }
            } else {
                let mut bottom = f32::MAX; let head = b.pos.y + b.height;
                if each_hit(w, p, b.half_w, b.height, |lo, _| if lo.y >= head - 2.0 * EPS && lo.y < bottom { bottom = lo.y }) {
                    p.y = if bottom < f32::MAX { (bottom - b.height - EPS).max(b.pos.y) } else { b.pos.y };
                    if overlaps(w, p, b.half_w, b.height) { p.y = b.pos.y; }
                    b.hit_ceiling = true; b.vel.y = 0.0;
                }
            }
            b.pos = p;
        }
        for axis in [0usize, 2] {
            let d = step[axis];
            if d == 0.0 { continue; }
            let mut p = b.pos; p[axis] += d;
            // where the nearest face in the way is
            let (old_lo, old_hi) = (b.pos[axis] - b.half_w, b.pos[axis] + b.half_w);
            let mut limit = if d > 0.0 { f32::MAX } else { f32::MIN };
            let blocked = each_hit(w, p, b.half_w, b.height, |lo, hi| { if d > 0.0 { if lo[axis] >= old_hi - 2.0 * EPS && lo[axis] < limit { limit = lo[axis]; } } else if hi[axis] <= old_lo + 2.0 * EPS && hi[axis] > limit { limit = hi[axis]; } });
            if !blocked { b.pos = p; continue; }
            // try to walk up the ledge
            let allow = if was_ground || grounded { step_up } else { 0.0 };
            let mut done = false;
            if allow > 0.0 {
                let mut up = p; up.y += allow;
                if !overlaps(w, Vec3::new(b.pos.x, up.y, b.pos.z), b.half_w, b.height) && !overlaps(w, up, b.half_w, b.height) {
                    // settle down onto whatever is there
                    let mut rest = up; let mut y = up.y;
                    while y > p.y { let ny = (y - 0.0625).max(p.y); let nt = Vec3::new(up.x, ny, up.z); if overlaps(w, nt, b.half_w, b.height) { break; } rest = nt; y = ny; }
                    let probe = Vec3::new(rest.x, rest.y - 0.0626, rest.z); let mut top = f32::MIN;
                    each_hit(w, probe, b.half_w, b.height, |_, hi| if hi.y <= rest.y + 2.0 * EPS && hi.y > top { top = hi.y });
                    let mut fin = rest; if top > f32::MIN { fin.y = top; }
                    if !overlaps(w, fin, b.half_w, b.height) && fin.y > b.pos.y + EPS { b.stepped += fin.y - b.pos.y; b.pos = fin; grounded = true; done = true; }
                }
            }
            if !done {
                p[axis] = if d > 0.0 { if limit < f32::MAX { limit - b.half_w - EPS } else { b.pos[axis] } } else if limit > f32::MIN { limit + b.half_w + EPS } else { b.pos[axis] };
                if overlaps(w, p, b.half_w, b.height) { p[axis] = b.pos[axis]; }
                b.vel[axis] = 0.0; b.hit_wall = true; b.pos = p;
            }
        }
    }
    // ground probe (also true when standing still)
    let probe = Vec3::new(b.pos.x, b.pos.y - 0.02, b.pos.z);
    b.on_ground = (grounded || b.vel.y <= 0.0) && overlaps(w, probe, b.half_w, b.height.min(0.5));
    // walking off a low edge (stairs, slabs) keeps the feet down instead of hopping
    if !b.on_ground && was_ground && step_up > 0.0 && b.vel.y <= 0.0 && b.stepped == 0.0 {
        let reach = step_up.min(0.6); let mut top = f32::MIN; let feet = b.pos.y;
        each_hit(w, Vec3::new(b.pos.x, feet - reach, b.pos.z), b.half_w, reach, |_, hi| if hi.y <= feet + EPS && hi.y > top { top = hi.y });
        if top > f32::MIN && !overlaps(w, Vec3::new(b.pos.x, top, b.pos.z), b.half_w, b.height) { b.pos.y = top; b.vel.y = 0.0; b.on_ground = true; }
    }
    b.ground = if b.on_ground { ground_block(w, b) } else { BlockId::AIR };
    // medium
    let feet = w.get_cell(BlockPos::from_vec(Vec3::new(b.pos.x, b.pos.y + 0.1, b.pos.z)));
    let mut depth = 0.0f32; let mut climb = 0u8;
    let (y0, y1) = ((b.pos.y + EPS).floor() as i32, (b.pos.y + b.height - EPS).floor() as i32);
    for y in y0..=y1 {
        let c = w.get_cell(BlockPos::new(b.pos.x.floor() as i32, y, b.pos.z.floor() as i32)); if c.is_air() { continue; }
        let pr = w.reg.bprops(c.block());
        if pr.has(Prop::Fluid) { let top = y as f32 + 1.0; depth += (top.min(b.pos.y + b.height) - (y as f32).max(b.pos.y)).max(0.0); }
        climb = climb.max(pr.get(Prop::Climbable));
    }
    b.fluid_depth = (depth / b.height.max(0.01)).clamp(0.0, 1.0);
    b.in_fluid = b.fluid_depth > 0.0 || (!feet.is_air() && w.reg.bprops(feet.block()).has(Prop::Fluid));
    b.climbing = climb;
}

/// The solid block the feet rest on: the cell under the centre, else under a corner, else a fence post below.
fn ground_block(w: &World, b: &Body) -> BlockId {
    for dy in [0.05f32, 0.55] {
        let y = (b.pos.y - dy).floor() as i32;
        for (dx, dz) in [(0.0f32, 0.0f32), (-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let c = w.get_cell(BlockPos::new((b.pos.x + dx * (b.half_w - EPS)).floor() as i32, y, (b.pos.z + dz * (b.half_w - EPS)).floor() as i32));
            if !c.is_air() && lut(w, c.block()) & L_SOLID != 0 { return c.block(); }
        }
    }
    BlockId::AIR
}

/// Scan the cells a body overlaps (and the one it stands on) for touch effects.
pub fn contact(w: &World, pos: Vec3, half_w: f32, height: f32) -> Contact {
    let mut k = Contact::default();
    let (x0, x1) = ((pos.x - half_w).floor() as i32, (pos.x + half_w).floor() as i32);
    let (y0, y1) = ((pos.y - 0.05).floor() as i32, (pos.y + height).floor() as i32);
    let (z0, z1) = ((pos.z - half_w).floor() as i32, (pos.z + half_w).floor() as i32);
    for y in y0..=y1 { for z in z0..=z1 { for x in x0..=x1 {
        let p = BlockPos::new(x, y, z); let c = w.get_cell(p); if c.is_air() { continue; }
        let pr = w.reg.bprops(c.block());
        if !k.any { k.any = true; k.first = p; }
        let solid = pr.get(Prop::Solid);
        let inside = y as f32 >= pos.y - EPS;
        if inside && solid > 0 && solid < 50 { k.slow_pct = k.slow_pct.max(solid); }
        k.sticky = k.sticky.max(pr.get(Prop::Sticky)); k.heat = k.heat.max(pr.get(Prop::Heat)); k.cold = k.cold.max(pr.get(Prop::Cold));
        if inside { k.sharp = k.sharp.max(pr.get(Prop::Sharp)); }
        k.toxic = k.toxic.max(pr.get(Prop::Toxic)); k.corrosive = k.corrosive.max(pr.get(Prop::Corrosive)); k.charged = k.charged.max(pr.get(Prop::Charged).max(if c.has(Flag::Charged) { 40 } else { 0 }));
        k.healing = k.healing.max(pr.get(Prop::Healing));
        k.burning |= c.has(Flag::Burning);
        if inside && (pr.has(Prop::Wet) || c.has(Flag::Wet)) { k.wet = true; }
        if inside && pr.has(Prop::Fluid) && k.fluid.is_air() { k.fluid = c.block(); }
    } } }
    k
}

/// Where a ray enters a box (slab test). `t` within `t0..=t1`, and the face it comes in through.
fn ray_box(from: Vec3, d: Vec3, lo: Vec3, hi: Vec3, t0: f32, t1: f32) -> Option<(f32, Face)> {
    let (mut a, mut b) = (t0, t1); let mut face = None;
    for i in 0..3 {
        if d[i].abs() < 1e-7 { if from[i] < lo[i] || from[i] > hi[i] { return None; } continue; }
        let (mut ta, mut tb) = ((lo[i] - from[i]) / d[i], (hi[i] - from[i]) / d[i]);
        let neg = d[i] > 0.0;
        if ta > tb { std::mem::swap(&mut ta, &mut tb); }
        if ta > a { a = ta; face = Some(match (i, neg) { (0, true) => Face::NegX, (0, false) => Face::PosX, (1, true) => Face::NegY, (1, false) => Face::PosY, (_, true) => Face::NegZ, (_, false) => Face::PosZ }); }
        b = b.min(tb);
        if a > b { return None; }
    }
    face.map(|f| (a, f))
}

/// First thing along a ray that can be aimed at (voxel DDA, shaped blocks by their drawn boxes).
/// Fluids are passed through unless `stop_fluid`.
pub fn raycast(w: &World, from: Vec3, dir: Vec3, max: f32, stop_fluid: bool) -> Option<Hit> {
    let d = dir.normalize_or_zero(); if d == Vec3::ZERO { return None; }
    let mut p = BlockPos::from_vec(from);
    let step = [if d.x > 0.0 { 1 } else { -1 }, if d.y > 0.0 { 1 } else { -1 }, if d.z > 0.0 { 1 } else { -1 }];
    let inv = [if d.x != 0.0 { 1.0 / d.x.abs() } else { f32::INFINITY }, if d.y != 0.0 { 1.0 / d.y.abs() } else { f32::INFINITY }, if d.z != 0.0 { 1.0 / d.z.abs() } else { f32::INFINITY }];
    let frac = |v: f32, s: i32| if s > 0 { 1.0 - (v - v.floor()) } else { v - v.floor() };
    let mut t_max = [frac(from.x, step[0]) * inv[0], frac(from.y, step[1]) * inv[1], frac(from.z, step[2]) * inv[2]];
    let mut t = 0.0f32; let mut face = Face::PosY; let mut boxes = Boxes::new();
    for _ in 0..(max as i32 * 3 + 6) {
        let c = w.get_cell(p);
        let a = if t_max[0] <= t_max[1] && t_max[0] <= t_max[2] { 0 } else if t_max[1] <= t_max[2] { 1 } else { 2 };
        // the cell the ray starts in (the eye) is never a target
        if !c.is_air() && t > 0.0 {
            let l = lut(w, c.block());
            if l & L_FLUID != 0 { if stop_fluid { return Some(Hit { pos: p, face, t }); } }
            else if l & L_SHAPED == 0 { return Some(Hit { pos: p, face, t }); }
            else {
                shape_boxes(w, p, c, false, &mut boxes);
                let o = p.min(); let mut best: Option<(f32, Face)> = None;
                for b in &boxes {
                    let lo = o + Vec3::new(b.lo[0] as f32, b.lo[1] as f32, b.lo[2] as f32) / 16.0; let hi = o + Vec3::new(b.hi[0] as f32, b.hi[1] as f32, b.hi[2] as f32) / 16.0;
                    // a box that starts on the cell wall is entered through the face the ray came in by
                    let h = ray_box(from, d, lo, hi, t - 2.0 * EPS, t_max[a].min(max) + EPS).or_else(|| { let e = from + d * t; if e.cmpge(lo - EPS).all() && e.cmple(hi + EPS).all() { Some((t, face)) } else { None } });
                    if let Some(h) = h && best.is_none_or(|x| h.0 < x.0) { best = Some(h); }
                }
                if let Some((ht, hf)) = best { return Some(Hit { pos: p, face: hf, t: ht.max(0.0) }); }
            }
        }
        t = t_max[a]; if t > max { return None; }
        t_max[a] += inv[a];
        match a { 0 => { p.x += step[0]; face = if step[0] > 0 { Face::NegX } else { Face::PosX } } 1 => { p.y += step[1]; face = if step[1] > 0 { Face::NegY } else { Face::PosY } } _ => { p.z += step[2]; face = if step[2] > 0 { Face::NegZ } else { Face::PosZ } } }
    }
    None
}

/// Nearest living entity whose box the ray enters within `max` metres.
pub fn ray_entity(w: &World, from: Vec3, dir: Vec3, max: f32, skip: EntityId) -> Option<(EntityId, f32)> {
    let d = dir.normalize_or_zero(); if d == Vec3::ZERO { return None; }
    let mut best: Option<(EntityId, f32)> = None;
    w.ents.for_near(from + d * (max * 0.5), max * 0.5 + 3.0, |_, e| {
        if e.id == skip || !e.is_being() { return; }
        let pad = 0.12; let lo = Vec3::new(e.pos.x - e.half_w - pad, e.pos.y - pad, e.pos.z - e.half_w - pad); let hi = Vec3::new(e.pos.x + e.half_w + pad, e.pos.y + e.height + pad, e.pos.z + e.half_w + pad);
        let (mut t0, mut t1) = (0.0f32, max);
        for a in 0..3 {
            let (o, dd, l, h) = (from[a], d[a], lo[a], hi[a]);
            if dd.abs() < 1e-6 { if o < l || o > h { return; } }
            else { let (mut ta, mut tb) = ((l - o) / dd, (h - o) / dd); if ta > tb { std::mem::swap(&mut ta, &mut tb); } t0 = t0.max(ta); t1 = t1.min(tb); if t0 > t1 { return; } }
        }
        if best.is_none_or(|b| t0 < b.1 || (t0 == b.1 && e.id < b.0)) { best = Some((e.id, t0)); }
    });
    best
}

/// Unit vector for a yaw (0 = -z north, positive turns toward +x east) and pitch (positive up), radians.
#[inline] pub fn look_dir(yaw: f32, pitch: f32) -> Vec3 { let (sy, cy) = yaw.sin_cos(); let (sp, cp) = pitch.sin_cos(); Vec3::new(sy * cp, sp, -cy * cp) }
