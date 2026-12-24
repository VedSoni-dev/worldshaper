//! Collision, raycasts and what a body touches. Shared by the player, creatures and dropped items.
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

/// Top of the collision box of a cell (0 = passable).
#[inline] fn box_top(w: &World, c: Cell) -> f32 {
    if c.is_air() { return 0.0; }
    let b = c.block();
    if w.reg.bprops(b).get(Prop::Solid) < 50 { return 0.0; }
    let d = w.reg.block(b);
    match d.shape { Shape::Slab => if c.level() & 1 == 1 { 1.0 } else { 0.5 }, Shape::Carpet => 0.0, Shape::Door if c.level() & 4 != 0 => 0.0, _ => 1.0 }
}

/// True when the box overlaps no solid cell.
pub fn box_free(w: &World, pos: Vec3, half_w: f32, height: f32) -> bool { !overlaps(w, pos, half_w, height) }

fn overlaps(w: &World, pos: Vec3, half_w: f32, height: f32) -> bool {
    let (x0, x1) = ((pos.x - half_w + EPS).floor() as i32, (pos.x + half_w - EPS).floor() as i32);
    let (y0, y1) = ((pos.y + EPS).floor() as i32, (pos.y + height - EPS).floor() as i32);
    let (z0, z1) = ((pos.z - half_w + EPS).floor() as i32, (pos.z + half_w - EPS).floor() as i32);
    for y in y0..=y1 { for z in z0..=z1 { for x in x0..=x1 {
        let top = box_top(w, w.get_cell(BlockPos::new(x, y, z)));
        if top > 0.0 && pos.y + EPS < y as f32 + top { return true; }
    } } }
    false
}

/// Highest box top among the solid cells the box overlaps, for landing on slabs.
fn floor_under(w: &World, pos: Vec3, half_w: f32) -> Option<f32> {
    let (x0, x1) = ((pos.x - half_w + EPS).floor() as i32, (pos.x + half_w - EPS).floor() as i32);
    let (z0, z1) = ((pos.z - half_w + EPS).floor() as i32, (pos.z + half_w - EPS).floor() as i32);
    let y = (pos.y + EPS).floor() as i32; let mut best: Option<f32> = None;
    for z in z0..=z1 { for x in x0..=x1 {
        let top = box_top(w, w.get_cell(BlockPos::new(x, y, z)));
        if top > 0.0 && pos.y + EPS < y as f32 + top { let t = y as f32 + top; if best.is_none_or(|b| t > b) { best = Some(t); } }
    } }
    best
}

fn stairs_ahead(w: &World, pos: Vec3, half_w: f32) -> bool {
    let (x0, x1) = ((pos.x - half_w + EPS).floor() as i32, (pos.x + half_w - EPS).floor() as i32);
    let (z0, z1) = ((pos.z - half_w + EPS).floor() as i32, (pos.z + half_w - EPS).floor() as i32);
    let y = (pos.y + EPS).floor() as i32;
    for z in z0..=z1 { for x in x0..=x1 { let c = w.get_cell(BlockPos::new(x, y, z)); if !c.is_air() && w.reg.block(c.block()).shape == Shape::Stairs { return true; } } }
    false
}

/// Move a body by `vel * TICK_DT` against solid cells. `step_up` is the ledge height it may walk up without
/// jumping while on the ground (0 = none); stairs always allow one block.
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
            if overlaps(w, p, b.half_w, b.height) {
                if step.y < 0.0 {
                    p.y = floor_under(w, p, b.half_w).unwrap_or((p.y + EPS).floor() + 1.0);
                    if overlaps(w, p, b.half_w, b.height) { p.y = b.pos.y; }
                    if b.vel.y < 0.0 { b.fall = b.fall.max(-b.vel.y); }
                    grounded = true;
                } else {
                    p.y = ((p.y + b.height).floor() - b.height - EPS).max(b.pos.y);
                    if overlaps(w, p, b.half_w, b.height) { p.y = b.pos.y; }
                    b.hit_ceiling = true;
                }
                b.vel.y = 0.0;
            }
            b.pos = p;
        }
        for axis in 0..2 {
            let d = if axis == 0 { step.x } else { step.z };
            if d == 0.0 { continue; }
            let mut p = b.pos; if axis == 0 { p.x += d } else { p.z += d }
            if overlaps(w, p, b.half_w, b.height) {
                // try to walk up the ledge
                let allow = if (was_ground || grounded) && stairs_ahead(w, p, b.half_w) { step_up.max(1.05) } else if was_ground || grounded { step_up } else { 0.0 };
                let mut done = false;
                if allow > 0.0 {
                    let mut up = p; up.y += allow;
                    if !overlaps(w, Vec3::new(b.pos.x, up.y, b.pos.z), b.half_w, b.height) && !overlaps(w, up, b.half_w, b.height) {
                        // settle down onto the ledge
                        let mut lo = up; lo.y -= allow;
                        let top = { let mut t = up; let mut y = up.y; while y > lo.y { let nt = Vec3::new(up.x, (y - 0.125).max(lo.y), up.z); if overlaps(w, nt, b.half_w, b.height) { break; } t = nt; y -= 0.125; } t };
                        let mut fin = top; if let Some(f) = floor_under(w, Vec3::new(top.x, top.y - 0.126, top.z), b.half_w) && f <= top.y + EPS && f > b.pos.y { fin.y = f; }
                        if !overlaps(w, fin, b.half_w, b.height) && fin.y > b.pos.y + EPS { b.stepped += fin.y - b.pos.y; b.pos = fin; grounded = true; done = true; }
                    }
                }
                if !done {
                    if axis == 0 { p.x = if d > 0.0 { (p.x + b.half_w).floor() - b.half_w - EPS } else { (p.x - b.half_w).floor() + 1.0 + b.half_w + EPS }; if overlaps(w, p, b.half_w, b.height) { p.x = b.pos.x; } b.vel.x = 0.0; }
                    else { p.z = if d > 0.0 { (p.z + b.half_w).floor() - b.half_w - EPS } else { (p.z - b.half_w).floor() + 1.0 + b.half_w + EPS }; if overlaps(w, p, b.half_w, b.height) { p.z = b.pos.z; } b.vel.z = 0.0; }
                    b.hit_wall = true; b.pos = p;
                }
            } else { b.pos = p; }
        }
    }
    // ground probe (also true when standing still)
    let probe = Vec3::new(b.pos.x, b.pos.y - 0.02, b.pos.z);
    b.on_ground = (grounded || b.vel.y <= 0.0) && overlaps(w, probe, b.half_w, b.height.min(0.5));
    let under = BlockPos::from_vec(Vec3::new(b.pos.x, b.pos.y - 0.05, b.pos.z));
    b.ground = if b.on_ground { let c = w.get_cell(under); if c.is_air() { ground_any(w, b) } else { c.block() } } else { BlockId::AIR };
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

fn ground_any(w: &World, b: &Body) -> BlockId {
    let y = (b.pos.y - 0.05).floor() as i32;
    for (dx, dz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let c = w.get_cell(BlockPos::new((b.pos.x + dx * (b.half_w - EPS)).floor() as i32, y, (b.pos.z + dz * (b.half_w - EPS)).floor() as i32));
        if !c.is_air() && w.reg.bprops(c.block()).get(Prop::Solid) >= 50 { return c.block(); }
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

/// First non-air cell along a ray (voxel DDA). Fluids are passed through unless `stop_fluid`.
pub fn raycast(w: &World, from: Vec3, dir: Vec3, max: f32, stop_fluid: bool) -> Option<Hit> {
    let d = dir.normalize_or_zero(); if d == Vec3::ZERO { return None; }
    let mut p = BlockPos::from_vec(from);
    let step = [if d.x > 0.0 { 1 } else { -1 }, if d.y > 0.0 { 1 } else { -1 }, if d.z > 0.0 { 1 } else { -1 }];
    let inv = [if d.x != 0.0 { 1.0 / d.x.abs() } else { f32::INFINITY }, if d.y != 0.0 { 1.0 / d.y.abs() } else { f32::INFINITY }, if d.z != 0.0 { 1.0 / d.z.abs() } else { f32::INFINITY }];
    let frac = |v: f32, s: i32| if s > 0 { 1.0 - (v - v.floor()) } else { v - v.floor() };
    let mut t_max = [frac(from.x, step[0]) * inv[0], frac(from.y, step[1]) * inv[1], frac(from.z, step[2]) * inv[2]];
    let mut t = 0.0f32; let mut face = Face::PosY;
    for _ in 0..(max as i32 * 3 + 6) {
        let c = w.get_cell(p);
        // the cell the ray starts in (the eye) is never a target
        if !c.is_air() && t > 0.0 && (stop_fluid || !w.reg.bprops(c.block()).has(Prop::Fluid)) { return Some(Hit { pos: p, face, t }); }
        let a = if t_max[0] <= t_max[1] && t_max[0] <= t_max[2] { 0 } else if t_max[1] <= t_max[2] { 1 } else { 2 };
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
