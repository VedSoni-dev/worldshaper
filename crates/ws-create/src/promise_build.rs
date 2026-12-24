//! What a building must keep (stands, floor, door, light, headroom, roof): the plan read off its voxels, and the
//! fixes (carve a door, lay a floor, close the roof, hang a lamp). Pure geometry on a `StructureDef`; the Proving
//! Ground then stamps it into a pocket world and walks in through the door.
use crate::{lexicon::PartKind, promise::{Facet, Verdict}};
use ws_types::*;

/// The voxels of a structure, palette indices (0 = leave the world alone).
#[derive(Clone)]
pub struct Grid { pub sx: usize, pub sy: usize, pub sz: usize, pub v: Vec<u8>, pub pal: Vec<Sym>, pub sink: usize }
/// How each palette slot behaves for someone walking through.
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Kind { Empty, Solid, Door, Thin, Glow, Fluid }

impl Grid {
    pub fn of(d: &StructureDef) -> Grid {
        let (sx, sy, sz) = (d.size.0 as usize, d.size.1 as usize, d.size.2 as usize);
        let mut v = vec![0u8; sx * sy * sz];
        for (y, lay) in d.layers.iter().enumerate().take(sy) { for (z, row) in lay.iter().enumerate().take(sz) { for (x, b) in row.bytes().enumerate().take(sx) { if let Some(i) = validate::palette_index(b) { v[x + sx * (z + sz * y)] = i as u8; } } } }
        Grid { sx, sy, sz, v, pal: if d.palette.is_empty() { vec![Sym::NONE] } else { d.palette.clone() }, sink: (d.sink as usize).min(sy) }
    }
    pub fn write(&self, d: &mut StructureDef) {
        let ch = |i: u8| match i { 0 => '.', 1..=26 => (b'a' + i - 1) as char, 27..=52 => (b'A' + i - 27) as char, _ => (b'0' + (i - 53).min(9)) as char };
        d.size = (self.sx as u8, self.sy as u8, self.sz as u8); d.sink = self.sink as u8; d.palette = self.pal.clone();
        d.layers = (0..self.sy).map(|y| (0..self.sz).map(|z| (0..self.sx).map(|x| ch(self.v[x + self.sx * (z + self.sz * y)])).collect()).collect()).collect();
    }
    #[inline] pub fn inb(&self, x: i32, y: i32, z: i32) -> bool { x >= 0 && y >= 0 && z >= 0 && (x as usize) < self.sx && (y as usize) < self.sy && (z as usize) < self.sz }
    #[inline] pub fn at(&self, x: i32, y: i32, z: i32) -> u8 { if self.inb(x, y, z) { self.v[x as usize + self.sx * (z as usize + self.sz * y as usize)] } else { 0 } }
    pub fn set(&mut self, x: i32, y: i32, z: i32, i: u8) { if self.inb(x, y, z) { self.v[x as usize + self.sx * (z as usize + self.sz * y as usize)] = i; } }
    /// Palette slot of a block, added when new. None when the palette is full or the block is unknown.
    pub fn slot(&mut self, key: Sym, reg: &Registry) -> Option<u8> {
        if let Some(i) = self.pal.iter().position(|k| *k == key) && i > 0 { return Some(i as u8); }
        if key.as_str() != "air" && !reg.block_ix.contains_key(&key) { return None; }
        if self.pal.len() >= 60 { return None; }
        self.pal.push(key); Some((self.pal.len() - 1) as u8)
    }
    /// A layer of nothing on top (roofs that need one more course).
    pub fn grow_up(&mut self) -> bool { if self.sy >= 48 { return false; } self.v.extend(std::iter::repeat_n(0, self.sx * self.sz)); self.sy += 1; true }
    /// A layer underneath that goes into the ground (floors).
    pub fn grow_down(&mut self) -> bool { if self.sy >= 48 { return false; } let mut v = vec![0u8; self.sx * self.sz]; v.append(&mut self.v); self.v = v; self.sy += 1; self.sink += 1; true }
    pub fn kinds(&self, reg: &Registry) -> Vec<Kind> {
        self.pal.iter().enumerate().map(|(i, k)| {
            if i == 0 || k.as_str() == "air" { return Kind::Empty; }
            let Some(b) = reg.block_by_key(*k) else { return Kind::Empty };
            if b.role == BlockRole::Door || b.shape == Shape::Door { return Kind::Door; }
            if b.props.get(Prop::Fluid) > 0 && b.props.get(Prop::Solid) < 50 { return Kind::Fluid; }
            let thin = matches!(b.shape, Shape::Torch | Shape::Cross | Shape::Crop | Shape::Tuft | Shape::Ladder | Shape::Carpet | Shape::Hanging) || b.props.get(Prop::Solid) < 50;
            if thin { if b.props.get(Prop::Glow) >= 30 { Kind::Glow } else { Kind::Thin } } else if b.props.get(Prop::Glow) >= 30 { Kind::Glow } else { Kind::Solid }
        }).collect()
    }
}

/// The plan of a building: which cells are rooms, where their floor is, what is missing.
pub struct Plan { pub g: Grid, pub k: Vec<Kind>, /** thin lamps do not stop a walker */ lamp_thin: Vec<bool>, /** a fence bars the way but makes no room */ fence: Vec<bool>, /** passable cells walled on at least three sides */ pub walled: Vec<(i32, i32, i32)>, /** walled cells someone can stand in */ pub stand: Vec<(i32, i32, i32)> }
impl Plan {
    pub fn of(d: &StructureDef, reg: &Registry) -> Plan { Plan::read(Grid::of(d), reg) }
    fn read(g: Grid, reg: &Registry) -> Plan {
        let k = g.kinds(reg);
        let lamp_thin: Vec<bool> = g.pal.iter().map(|key| reg.block_by_key(*key).is_some_and(|b| matches!(b.shape, Shape::Torch | Shape::Hanging) || b.props.get(Prop::Solid) < 50)).collect();
        let fence: Vec<bool> = g.pal.iter().map(|key| reg.block_by_key(*key).is_some_and(|b| b.shape == Shape::Fence)).collect();
        let mut p = Plan { g, k, lamp_thin, fence, walled: vec![], stand: vec![] };
        p.scan(); p
    }
    fn kind(&self, x: i32, y: i32, z: i32) -> Kind { self.k.get(self.g.at(x, y, z) as usize).copied().unwrap_or(Kind::Empty) }
    /// Blocks a body.
    pub fn solid(&self, x: i32, y: i32, z: i32) -> bool { match self.kind(x, y, z) { Kind::Solid => true, Kind::Glow => !self.lamp_thin.get(self.g.at(x, y, z) as usize).copied().unwrap_or(false), _ => false } }
    pub fn open(&self, x: i32, y: i32, z: i32) -> bool { !self.solid(x, y, z) && self.kind(x, y, z) != Kind::Fluid }
    /// Something to stand on under this cell: a block of the building, or the ground it sits on.
    fn footing(&self, x: i32, y: i32, z: i32) -> bool { self.solid(x, y - 1, z) || y == self.g.sink as i32 }
    fn ray(&self, x: i32, y: i32, z: i32, dx: i32, dz: i32) -> bool { let (mut cx, mut cz) = (x + dx, z + dz); while self.g.inb(cx, y, cz) { if (self.solid(cx, y, cz) && !self.fence.get(self.g.at(cx, y, cz) as usize).copied().unwrap_or(false)) || self.kind(cx, y, cz) == Kind::Door { return true; } cx += dx; cz += dz; } false }
    fn scan(&mut self) {
        self.walled.clear(); self.stand.clear();
        let g = &self.g;
        for y in g.sink as i32..g.sy as i32 { for z in 0..g.sz as i32 { for x in 0..g.sx as i32 {
            if !self.open(x, y, z) || self.kind(x, y, z) == Kind::Door { continue; }
            let walls = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter(|d| self.ray(x, y, z, d.0, d.1)).count();
            if walls < 3 { continue; }
            self.walled.push((x, y, z));
            if self.footing(x, y, z) { self.stand.push((x, y, z)); }
        } } }
        // a single boxed-in cell is a nook, not a room: keep rooms of four standing cells or more on one level
        let mut keep: Vec<(i32, i32, i32)> = Vec::new();
        let mut levels: Vec<i32> = self.stand.iter().map(|c| c.1).collect(); levels.sort_unstable(); levels.dedup();
        for y in levels { let n = self.stand.iter().filter(|c| c.1 == y).count(); if n >= 4 { keep.extend(self.stand.iter().filter(|c| c.1 == y)); } }
        // the ledge along the top of a wall, under the slope of a roof, is nobody's room
        let floor = keep.iter().map(|c| c.1).min().unwrap_or(0);
        let low: Vec<(i32, i32, i32)> = keep.iter().copied().filter(|c| c.1 == floor || self.open(c.0, c.1 + 1, c.2)).collect();
        self.stand = low;
        let stand = &self.stand;
        self.walled.retain(|c| stand.iter().any(|s| s.0 == c.0 && s.2 == c.2 && c.1 >= s.1 && c.1 <= s.1 + 3));
    }
    /// Meant to be entered: there is a room in it.
    pub fn has_room(&self) -> bool { self.stand.len() >= 4 }
    fn covered(&self, x: i32, y: i32, z: i32) -> bool { (y + 1..self.g.sy as i32).any(|yy| self.solid(x, yy, z) || matches!(self.kind(x, yy, z), Kind::Glow)) }
    fn solids(&self) -> usize { let g = &self.g; (0..g.sy as i32).flat_map(|y| (0..g.sz as i32).flat_map(move |z| (0..g.sx as i32).map(move |x| (x, y, z)))).filter(|c| self.solid(c.0, c.1, c.2)).count() }
    /// Cells a walker can reach from outside the footprint, going on foot (a step up or down at a time, doors open).
    fn reach(&self) -> Vec<bool> {
        let g = &self.g; let (sx, sy, sz) = (g.sx as i32, g.sy as i32, g.sz as i32);
        let ix = |x: i32, y: i32, z: i32| (x + sx * (z + sz * y)) as usize;
        let mut seen = vec![false; g.v.len()]; let mut q: std::collections::VecDeque<(i32, i32, i32)> = Default::default();
        let walk = |x: i32, y: i32, z: i32| self.open(x, y, z) && self.open(x, y + 1, z) && (self.footing(x, y, z) || self.kind(x, y - 1, z) == Kind::Thin && y - 1 == g.sink as i32);
        let s = g.sink as i32;
        // from the ground around it: every border cell at ground level, and one above for raised floors
        for y in [s, s + 1] { if y >= sy { continue; } for z in 0..sz { for x in 0..sx { if (x == 0 || z == 0 || x == sx - 1 || z == sz - 1) && walk(x, y, z) && !seen[ix(x, y, z)] && (y == s || self.solid(x, y - 1, z)) { seen[ix(x, y, z)] = true; q.push_back((x, y, z)); } } } }
        while let Some((x, y, z)) = q.pop_front() {
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] { for dy in [0, 1, -1] {
                let (nx, ny, nz) = (x + dx, y + dy, z + dz);
                if !g.inb(nx, ny, nz) || seen[ix(nx, ny, nz)] || !walk(nx, ny, nz) { continue; }
                if dy == 1 && !self.open(x, y + 2, z) { continue; }
                seen[ix(nx, ny, nz)] = true; q.push_back((nx, ny, nz));
            } }
        }
        seen
    }

    pub fn check(&self, f: Facet) -> Verdict {
        let broken = |s: &str| Verdict::Broken(s.to_string());
        let g = &self.g;
        match f {
            Facet::Stands => {
                let total = self.solids(); if total == 0 { return broken("there is nothing solid in it"); }
                // everything solid must hang together with something that rests on or in the ground
                let (sx, sy, sz) = (g.sx as i32, g.sy as i32, g.sz as i32); let ix = |x: i32, y: i32, z: i32| (x + sx * (z + sz * y)) as usize;
                let mut seen = vec![false; g.v.len()]; let mut q = Vec::new();
                for y in 0..=(g.sink as i32).min(sy - 1) { for z in 0..sz { for x in 0..sx { if self.solid(x, y, z) { seen[ix(x, y, z)] = true; q.push((x, y, z)); } } } }
                if q.is_empty() { return broken("it floats above the ground"); }
                let mut n = q.len();
                while let Some((x, y, z)) = q.pop() { for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1), (1, 1, 0), (-1, 1, 0), (0, 1, 1), (0, 1, -1), (1, 0, 1), (-1, 0, 1), (1, 0, -1), (-1, 0, -1)] { let c = (x + dx, y + dy, z + dz); if g.inb(c.0, c.1, c.2) && !seen[ix(c.0, c.1, c.2)] && (self.solid(c.0, c.1, c.2) || self.kind(c.0, c.1, c.2) == Kind::Door) { seen[ix(c.0, c.1, c.2)] = true; if self.solid(c.0, c.1, c.2) { n += 1; } q.push(c); } } }
                if n * 100 >= total * 88 { Verdict::Kept } else { broken("part of it hangs in the air") }
            }
            _ if !self.has_room() => Verdict::Untested,
            Facet::Floor => { let inside: Vec<_> = self.stand.iter().filter(|c| self.covered(c.0, c.1, c.2)).collect(); let of = if inside.len() >= 4 { inside } else { self.stand.iter().collect() }; let n = of.iter().filter(|c| self.solid(c.0, c.1 - 1, c.2)).count(); if n * 10 >= of.len() * 8 { Verdict::Kept } else { broken("the room has bare earth for a floor") } }
            // a yard inside the walls may be open to the sky as long as there are rooms beside it
            Facet::Roof => { let n = self.stand.iter().filter(|c| self.covered(c.0, c.1, c.2)).count(); if n * 10 >= self.stand.len() * 9 || (self.stand.len() >= 60 && n >= 16) { Verdict::Kept } else { broken("rain comes straight in") } }
            // low eaves are fine where there is a middle to stand up in
            Facet::Headroom => { let n = self.stand.iter().filter(|c| self.open(c.0, c.1 + 1, c.2)).count(); if n * 10 >= self.stand.len() * 8 || (n >= 3 && n * 10 >= self.stand.len() * 3) { Verdict::Kept } else { broken("you would have to crawl") } }
            Facet::Lit => { let lit = self.walled.iter().any(|c| { (-2..=2).any(|dx| (-1..=2).any(|dy| (-2..=2).any(|dz| self.kind(c.0 + dx, c.1 + dy, c.2 + dz) == Kind::Glow))) }); if lit { Verdict::Kept } else { broken("it is pitch dark inside at night") } }
            Facet::Door => { let seen = self.reach(); let (sx, sz) = (g.sx as i32, g.sz as i32); if self.stand.iter().any(|c| seen[(c.0 + sx * (c.2 + sz * c.1)) as usize]) { Verdict::Kept } else { broken("there is no way in") } }
            _ => Verdict::Untested,
        }
    }
    /// Where a walker gets in and where they end up: (outside cell, a room cell reached), in grid coordinates.
    pub fn way_in(&self) -> Option<((i32, i32, i32), (i32, i32, i32))> {
        let seen = self.reach(); let g = &self.g; let (sx, sz) = (g.sx as i32, g.sz as i32);
        let (cx, cz) = (sx / 2, sz / 2);
        let inside = self.stand.iter().copied().filter(|c| seen[(c.0 + sx * (c.2 + sz * c.1)) as usize]).min_by_key(|c| ((c.0 - cx).abs() + (c.2 - cz).abs(), c.1, c.0, c.2))?;
        // the border cell nearest to it that the walk can start from
        let s = g.sink as i32;
        let start = (0..sz).flat_map(|z| (0..sx).map(move |x| (x, z))).filter(|(x, z)| *x == 0 || *z == 0 || *x == sx - 1 || *z == sz - 1).flat_map(|(x, z)| [(x, s, z), (x, s + 1, z)]).filter(|c| g.inb(c.0, c.1, c.2) && seen[(c.0 + sx * (c.2 + sz * c.1)) as usize] && !self.stand.contains(c))
            .min_by_key(|c| ((c.0 - inside.0).abs() + (c.2 - inside.2).abs(), c.1, c.0, c.2))?;
        Some((start, inside))
    }
}

fn first(reg: &Registry, keys: &[&str]) -> Option<Sym> { keys.iter().map(|k| Sym::new(k)).find(|k| reg.block_ix.contains_key(k)) }
/// The block most of its walls are made of.
fn wall_block(p: &Plan) -> Option<Sym> {
    let mut n = vec![0u32; p.g.pal.len()];
    for i in &p.g.v { if p.k.get(*i as usize) == Some(&Kind::Solid) { n[*i as usize] += 1; } }
    n.iter().enumerate().max_by_key(|x| (*x.1, std::cmp::Reverse(x.0))).filter(|x| *x.1 > 0).map(|x| p.g.pal[x.0])
}

/// Mend one facet of a building. Returns what was done.
pub fn fix_facet(d: &mut StructureDef, f: Facet, reg: &Registry) -> Option<String> {
    let mut p = Plan::of(d, reg);
    if p.check(f).kept() { return None; }
    let note = match f {
        Facet::Stands => {
            // bring it down until its lowest course meets the ground
            let low = (0..p.g.sy as i32).find(|y| (0..p.g.sz as i32).any(|z| (0..p.g.sx as i32).any(|x| p.solid(x, *y, z))))?;
            if low > p.g.sink as i32 { p.g.sink = low as usize; "it was set down on the ground" } else { return None }
        }
        Facet::Floor => {
            let block = first(reg, &["plank", "stonework", "slab"]).or_else(|| wall_block(&p))?;
            if p.stand.iter().any(|c| c.1 == 0) && !p.g.grow_down() { return None; }
            let p2 = Plan::read(p.g.clone(), reg); let slot = p.g.slot(block, reg)?;
            for c in &p2.stand { if !p2.solid(c.0, c.1 - 1, c.2) { p.g.set(c.0, c.1 - 1, c.2, slot); } }
            "a floor was laid"
        }
        Facet::Headroom => { let air = p.g.slot(Sym::new("air"), reg)?; let stand = p.stand.clone(); for c in stand { if !p.open(c.0, c.1 + 1, c.2) { p.g.set(c.0, c.1 + 1, c.2, air); } } "the ceiling was raised" }
        Facet::Roof => {
            let block = first(reg, &["thatch", "plank", "slab"]).or_else(|| wall_block(&p))?;
            let top = p.stand.iter().map(|c| c.1).max()? + 2;
            // one course above the highest wall around the room, over every open cell of it
            let mut y = top; while (y as usize) < p.g.sy && p.stand.iter().any(|c| [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|dd| p.solid(c.0 + dd.0, y, c.2 + dd.1))) { y += 1; }
            if y as usize >= p.g.sy && !p.g.grow_up() { return None; }
            let slot = p.g.slot(block, reg)?; let stand = p.stand.clone();
            for c in &stand { if !p.covered(c.0, c.1, c.2) { p.g.set(c.0, y, c.2, slot); } }
            "the roof was closed"
        }
        Facet::Lit => {
            let lamp = first(reg, &["torch", "lantern", "lumen"])?; let thin = reg.block_by_key(lamp).is_some_and(|b| matches!(b.shape, Shape::Torch | Shape::Hanging) || b.props.get(Prop::Solid) < 50);
            let slot = p.g.slot(lamp, reg)?;
            // a corner of the room, out of the way of the door
            let way = p.way_in().map(|w| w.1);
            let spot = p.stand.iter().copied().filter(|c| Some(*c) != way && p.g.at(c.0, c.1, c.2) == 0 || p.k.get(p.g.at(c.0, c.1, c.2) as usize) == Some(&Kind::Empty)).max_by_key(|c| ([(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter(|dd| p.solid(c.0 + dd.0, c.1, c.2 + dd.1)).count(), way.map(|w| (w.0 - c.0).abs() + (w.2 - c.2).abs()).unwrap_or(0), c.0, c.2))?;
            if thin { p.g.set(spot.0, spot.1, spot.2, slot); } else if p.open(spot.0, spot.1 + 1, spot.2) && p.open(spot.0, spot.1 + 2, spot.2) { p.g.set(spot.0, spot.1 + 2, spot.2, slot); } else { p.g.set(spot.0, spot.1 + 1, spot.2, slot); }
            "a lamp was hung inside"
        }
        Facet::Door => {
            let door = first(reg, &["door"]); let air = p.g.slot(Sym::new("air"), reg)?;
            let (sx, sz) = (p.g.sx as i32, p.g.sz as i32);
            // the shortest straight cut from a standing cell to the edge of the footprint
            let mut best: Option<(i32, (i32, i32, i32), (i32, i32))> = None;
            for c in &p.stand { for (dx, dz) in [(0, -1), (0, 1), (-1, 0), (1, 0)] { let dist = if dx < 0 { c.0 } else if dx > 0 { sx - 1 - c.0 } else if dz < 0 { c.2 } else { sz - 1 - c.2 }; if best.is_none_or(|b| (dist, c.1) < (b.0, b.1.1)) { best = Some((dist, *c, (dx, dz))); } } }
            let (dist, c, (dx, dz)) = best?;
            let mut hung = false;
            for i in 1..=dist { let (x, z) = (c.0 + dx * i, c.2 + dz * i);
                let was_wall = p.solid(x, c.1, z);
                for y in [c.1, c.1 + 1] { if !p.open(x, y, z) || p.kind(x, y, z) == Kind::Fluid { p.g.set(x, y, z, air); } }
                if was_wall && !hung && let Some(dk) = door && let Some(ds) = p.g.slot(dk, reg) { p.g.set(x, c.1, z, ds); p.g.set(x, c.1 + 1, z, air); hung = true; }
                // a step to stand on where the way out crosses a gap
                if !p.solid(x, c.1 - 1, z) && c.1 > p.g.sink as i32 && let Some(b) = wall_block(&p) && let Some(s) = p.g.slot(b, reg) { p.g.set(x, c.1 - 1, z, s); }
            }
            if hung { "a door was cut into the wall" } else { "a doorway was opened" }
        }
        _ => return None,
    };
    p.g.write(d);
    Some(note.to_string())
}

/// How a named part shows in the plan. None = `promise::building_part` has the answer.
pub fn has_part(d: &StructureDef, part: PartKind, reg: &Registry) -> Option<bool> {
    let p = Plan::of(d, reg);
    match part { PartKind::Roof if p.has_room() => Some(p.check(Facet::Roof).kept()), PartKind::Floor if p.has_room() => Some(p.check(Facet::Floor).kept()), PartKind::Wall => Some(p.solids() > 0), _ => None }
}
fn glassy(b: &BlockDef) -> bool { b.tags.iter().any(|t| t.as_str() == "glass") || b.shape == Shape::Pane || (b.props.get(Prop::Opaque) < 40 && b.props.get(Prop::Solid) >= 50 && b.shape == Shape::Cube) }
impl Plan {
    /// Free corners of the room at floor level, best first: walls on two sides, away from the way in, not already used.
    fn corners(&self) -> Vec<(i32, i32, i32)> {
        let way = self.way_in().map(|w| w.1); let floor = self.stand.iter().map(|c| c.1).min().unwrap_or(0);
        let mut v: Vec<((i32, i32, i32), i32)> = self.stand.iter().copied().filter(|c| c.1 == floor && self.k.get(self.g.at(c.0, c.1, c.2) as usize) == Some(&Kind::Empty) && self.open(c.0, c.1 + 1, c.2) && Some(*c) != way)
            .map(|c| (c, 20 * [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter(|dd| self.solid(c.0 + dd.0, c.1, c.2 + dd.1)).count() as i32 - 30 * [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter(|dd| self.kind(c.0 + dd.0, c.1, c.2 + dd.1) == Kind::Door).count() as i32 + way.map(|w| (w.0 - c.0).abs() + (w.2 - c.2).abs()).unwrap_or(0))).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0))); v.into_iter().map(|x| x.0).collect()
    }
    /// The highest solid cell nearest the middle: where a flag, a bell or a chimney goes.
    fn summit(&self) -> Option<(i32, i32, i32)> {
        let g = &self.g; let (cx, cz) = (g.sx as i32 / 2, g.sz as i32 / 2);
        (0..g.sz as i32).flat_map(|z| (0..g.sx as i32).map(move |x| (x, z))).filter_map(|(x, z)| (0..g.sy as i32).rev().find(|y| self.solid(x, *y, z)).map(|y| (x, y, z))).max_by_key(|c| (c.1, -((c.0 - cx).abs() + (c.2 - cz).abs()), c.0, c.2))
    }
}
impl Grid {
    /// `n` cells of untouched ground on every side.
    pub fn grow_out(&mut self, n: usize) -> bool {
        if self.sx + 2 * n > 40 || self.sz + 2 * n > 40 { return false; }
        let (nx, nz) = (self.sx + 2 * n, self.sz + 2 * n); let mut v = vec![0u8; nx * self.sy * nz];
        for y in 0..self.sy { for z in 0..self.sz { for x in 0..self.sx { v[x + n + nx * (z + n + nz * y)] = self.v[x + self.sx * (z + self.sz * y)]; } } }
        self.sx = nx; self.sz = nz; self.v = v; true
    }
}

/// Add or take away a named part ("with a chimney", "no door", "no windows").
pub fn fix_part(d: &mut StructureDef, part: PartKind, wanted: bool, reg: &Registry) -> Option<String> {
    let mut p = Plan::of(d, reg);
    let done = |p: Plan, d: &mut StructureDef, s: &str| { p.g.write(d); Some(s.to_string()) };
    match (part, wanted) {
        (PartKind::Door, true) => fix_facet(d, Facet::Door, reg),
        (PartKind::Light, true) => { if p.has_room() { return fix_facet(d, Facet::Lit, reg); } let lamp = first(reg, &["lantern", "torch", "lumen"])?; let slot = p.g.slot(lamp, reg)?; let (x, y, z) = p.summit()?; if y + 1 >= p.g.sy as i32 && !p.g.grow_up() { return None; } p.g.set(x, y + 1, z, slot); done(p, d, "a lamp was set on top") }
        (PartKind::Roof, true) => fix_facet(d, Facet::Roof, reg), (PartKind::Floor, true) => fix_facet(d, Facet::Floor, reg),
        (PartKind::Door, false) => { let wall = wall_block(&p)?; let slot = p.g.slot(wall, reg)?; let mut any = false; let k = p.k.clone(); for i in p.g.v.iter_mut() { if k.get(*i as usize) == Some(&Kind::Door) { *i = slot; any = true; } } if !any { return None; } done(p, d, "the door was walled up") }
        // take a part away: its blocks become wall (windows) or nothing
        (_, false) => {
            let gone: Vec<bool> = p.g.pal.iter().map(|k| reg.block_by_key(*k).is_some_and(|b| match part { PartKind::Window => glassy(b), PartKind::Bell => b.role == BlockRole::Bell, PartKind::Bed => b.role == BlockRole::Bed, PartKind::Fence => b.shape == Shape::Fence, PartKind::Hearth => b.station == StationKind::Hearth, PartKind::Crate => b.role == BlockRole::Crate, PartKind::Moat => b.props.get(Prop::Fluid) > 0, PartKind::Garden => b.tags.iter().any(|t| matches!(t.as_str(), "plant" | "flower" | "crop")), PartKind::Light => b.props.get(Prop::Glow) >= 30, _ => false })).collect();
            let to = if part == PartKind::Window { let plain: Vec<u8> = p.g.v.iter().copied().filter(|i| p.k.get(*i as usize) == Some(&Kind::Solid) && !gone[*i as usize]).collect(); let mut n = [0u32; 64]; for i in plain { n[i as usize & 63] += 1; } let best = (0..64).max_by_key(|i| (n[*i], std::cmp::Reverse(*i)))?; if n[best] == 0 { return None; } best as u8 } else { p.g.slot(Sym::new("air"), reg)? };
            let mut any = false; for i in p.g.v.iter_mut() { if gone.get(*i as usize) == Some(&true) { *i = to; any = true; } }
            if !any { return None; }
            // the palette keeps no trace of it
            for (i, g) in gone.iter().enumerate() { if *g && i != to as usize { p.g.pal[i] = p.g.pal[to as usize]; } }
            done(p, d, if part == PartKind::Window { "the windows were walled up" } else { "it was taken out" })
        }
        (PartKind::Window, true) => {
            let glass = first(reg, &["clearpane", "saltglass", "glasstone"])?; let slot = p.g.slot(glass, reg)?; let mut n = 0;
            for c in p.stand.clone() { for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] { let (x, y, z) = (c.0 + dx, c.1 + 1, c.2 + dz); if n < 8 && (c.0 + c.2) % 2 == 0 && p.solid(x, y, z) && p.solid(x, y - 1, z) && p.open(x + dx, y, z + dz) && !p.stand.contains(&(x + dx, y - 1, z + dz)) { p.g.set(x, y, z, slot); n += 1; } } }
            if n == 0 { None } else { done(p, d, "windows were let into the walls") }
        }
        (PartKind::Bed | PartKind::Hearth | PartKind::Crate, true) => { let key = match part { PartKind::Bed => &["bedroll"][..], PartKind::Hearth => &["hearth"], _ => &["crate"] }; let slot = p.g.slot(first(reg, key)?, reg)?; let c = *p.corners().first()?; p.g.set(c.0, c.1, c.2, slot); done(p, d, "it was put in a corner of the room") }
        (PartKind::Bell | PartKind::Flag | PartKind::Chimney | PartKind::Turret, true) => {
            let (x, y, z) = p.summit()?; let need = match part { PartKind::Bell => 1, PartKind::Flag => 5, _ => 3 };
            while (p.g.sy as i32) < y + 1 + need { if !p.g.grow_up() { return None; } }
            match part {
                PartKind::Bell => { let s = p.g.slot(first(reg, &["bell"])?, reg)?; p.g.set(x, y + 1, z, s); }
                PartKind::Flag => { let post = p.g.slot(first(reg, &["paleleaf_log", "pine_log", "plank"])?, reg)?; let cloth = p.g.slot(first(reg, &["wool", "dyed_wool", "thatch"])?, reg)?; for i in 1..=5 { p.g.set(x, y + i, z, post); } let dx = if x + 3 <= p.g.sx as i32 { 1 } else { -1 }; for i in 1..=2 { for j in 4..=5 { p.g.set(x + dx * i, y + j, z, cloth); } } }
                _ => { let s = p.g.slot(first(reg, &["brick", "stonework", "stone"])?, reg)?; for i in 1..=3 { p.g.set(x, y + i, z, s); } }
            }
            done(p, d, "it was set on the highest point")
        }
        (PartKind::Fence | PartKind::Garden | PartKind::Moat, true) => {
            let way = p.way_in().map(|w| w.0); let ring = if part == PartKind::Moat { 3 } else { 2 };
            if !p.g.grow_out(ring) { return None; }
            let (sx, sz, s) = (p.g.sx as i32, p.g.sz as i32, p.g.sink as i32); let r = ring as i32;
            // the way in, carried on to the new edge: left free, or bridged
            let gate = way.map(|w| { let (x, z) = (w.0 + r, w.2 + r); if z <= r { (x, -1) } else if z >= sz - 1 - r { (x, 1) } else if x <= r { (-1, z) } else { (1, z) } });
            let free = |x: i32, z: i32| match (gate, way) { (Some((gx, -1)), Some(_)) => (x - gx).abs() <= 1 && z < sz / 2, (Some((gx, 1)), Some(w)) if w.2 + r >= sz - 1 - r => (x - gx).abs() <= 1 && z > sz / 2, (Some((-1, gz)), _) => (z - gz).abs() <= 1 && x < sx / 2, (Some((1, gz)), _) => (z - gz).abs() <= 1 && x > sx / 2, _ => z < r && (x - sx / 2).abs() <= 1 };
            if part == PartKind::Moat {
                if p.g.sink == 0 && !p.g.grow_down() { return None; }
                let y = p.g.sink as i32 - 1; let water = p.g.slot(first(reg, &["water"])?, reg)?; let plank = p.g.slot(first(reg, &["plank", "stonework"])?, reg)?; let bank = p.g.slot(first(reg, &["stonework", "stone"])?, reg)?;
                for z in 0..sz { for x in 0..sx { let e = x.min(z).min(sx - 1 - x).min(sz - 1 - z); if e >= r { continue; } p.g.set(x, y, z, if e == 0 || e == r - 1 && r > 3 { bank } else if free(x, z) { plank } else { water }); } }
                if y > 0 { for z in 0..sz { for x in 0..sx { let e = x.min(z).min(sx - 1 - x).min(sz - 1 - z); if e > 0 && e < r { p.g.set(x, y - 1, z, bank); } } } }
                return done(p, d, "a moat was dug around it");
            }
            let keys: &[&str] = if part == PartKind::Fence { &["fence"] } else { &["daisy", "poppy", "bluebell"] };
            let slots: Vec<u8> = keys.iter().filter_map(|k| p.g.slot(first(reg, &[k])?, reg)).collect(); if slots.is_empty() { return None; }
            let soil = p.g.slot(first(reg, &["meadow_turf", "loam"])?, reg)?;
            if p.g.sink == 0 && !p.g.grow_down() { return None; } let s = s.max(p.g.sink as i32);
            for z in 0..sz { for x in 0..sx { let e = x.min(z).min(sx - 1 - x).min(sz - 1 - z); let at_ring = if part == PartKind::Fence { e == 0 } else { e == 1 && (x + z) % 2 == 0 }; if !at_ring || free(x, z) { continue; } p.g.set(x, s - 1, z, soil); p.g.set(x, s, z, slots[(x * 7 + z * 3) as usize % slots.len()]); } }
            done(p, d, if part == PartKind::Fence { "a fence was put round it" } else { "flowers were planted round it" })
        }
        _ => None,
    }
}
