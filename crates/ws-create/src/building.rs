//! Buildings from words: a template, a size, materials and features become a stampable structure.
use crate::{color, lexicon::{PartKind, Tpl}};
use ws_types::*;

pub struct Spec { pub tpl: Tpl, pub scale: f32, pub tall: f32, pub wide: f32, pub wall: Option<Sym>, pub roof: Option<Sym>, pub floor: Option<Sym>, pub with: Vec<PartKind>, pub without: Vec<PartKind>, /** What a statue depicts. */ pub figure: BodyPlan, pub seed: u64 }
impl Spec { pub fn new(tpl: Tpl) -> Spec { Spec { tpl, scale: 1.0, tall: 1.0, wide: 1.0, wall: None, roof: None, floor: None, with: vec![], without: vec![], figure: BodyPlan::Person, seed: 1 } } }
/// What was used, for the notes.
pub struct Built { pub def: StructureDef, pub wall: Sym, pub roof: Sym, pub blocks: u32, pub features: Vec<&'static str>, pub missing: Vec<Sym> }

/// Room kept around and under what a template draws, for a porch and for footings: templates draw from (0, 0, 0)
/// and may reach `-EDGE` sideways and `-FOOT` down.
/// Tag of a building with no inside.
pub const OPEN_AIR: &str = "open_air";
const EDGE: i32 = 2; const FOOT: i32 = 3;
struct Canvas { /** what the template draws in */ x: i32, y: i32, z: i32, /** what is stored */ sx: i32, sy: i32, sz: i32, v: Vec<u8>, pal: Vec<Sym> }
impl Canvas {
    fn new(x: i32, y: i32, z: i32) -> Canvas { let (x, y, z) = (x.clamp(1, 48), y.clamp(1, 48), z.clamp(1, 48)); let (sx, sy, sz) = (x + 2 * EDGE, y + FOOT, z + 2 * EDGE); Canvas { x, y, z, sx, sy, sz, v: vec![0; (sx * sy * sz) as usize], pal: vec![Sym::NONE] } }
    fn at(&self, x: i32, y: i32, z: i32) -> Option<usize> { let (x, y, z) = (x + EDGE, y + FOOT, z + EDGE); if x >= 0 && y >= 0 && z >= 0 && x < self.sx && y < self.sy && z < self.sz { Some((x + z * self.sx + y * self.sx * self.sz) as usize) } else { None } }
    fn ix(&mut self, k: Sym) -> u8 { if let Some(i) = self.pal.iter().position(|p| *p == k && k.is_some()) { return i as u8; }
        if self.pal.len() >= 52 { return 1; } self.pal.push(k); (self.pal.len() - 1) as u8 }
    /// Templates stay inside their own box; `put` may also use the margin.
    fn set(&mut self, x: i32, y: i32, z: i32, i: u8) { if x >= 0 && y >= 0 && z >= 0 && x < self.x && y < self.y && z < self.z { self.put(x, y, z, i); } }
    fn put(&mut self, x: i32, y: i32, z: i32, i: u8) { if let Some(k) = self.at(x, y, z) { self.v[k] = i; } }
    fn get(&self, x: i32, y: i32, z: i32) -> u8 { self.at(x, y, z).map_or(0, |k| self.v[k]) }
    fn fill(&mut self, a: (i32, i32, i32), b: (i32, i32, i32), i: u8) { for y in a.1..=b.1 { for z in a.2..=b.2 { for x in a.0..=b.0 { self.set(x, y, z, i); } } } }
    /// Walls of a box, no floor or lid.
    fn shell(&mut self, a: (i32, i32, i32), b: (i32, i32, i32), i: u8) { for y in a.1..=b.1 { for z in a.2..=b.2 { for x in a.0..=b.0 { if x == a.0 || x == b.0 || z == a.2 || z == b.2 { self.set(x, y, z, i); } } } } }
    fn finish(self) -> (StructureDef, u32) {
        // Crop to what was drawn so the size is honest.
        let (mut lo, mut hi) = ((self.x + EDGE, self.y, self.z + EDGE), (-EDGE, -FOOT, -EDGE));
        for y in -FOOT..self.y { for z in -EDGE..self.z + EDGE { for x in -EDGE..self.x + EDGE { if self.get(x, y, z) != 0 { lo = (lo.0.min(x), lo.1.min(y), lo.2.min(z)); hi = (hi.0.max(x), hi.1.max(y), hi.2.max(z)); } } } }
        if hi.0 < lo.0 { lo = (0, 0, 0); hi = (0, 0, 0); }
        // Never larger than a building may be: the margin gives way first.
        while hi.1 - lo.1 >= 48 { lo.1 += 1; } while hi.0 - lo.0 >= 48 { if lo.0 < 0 { lo.0 += 1; } else { hi.0 -= 1; } } while hi.2 - lo.2 >= 48 { if lo.2 < 0 { lo.2 += 1; } else { hi.2 -= 1; } }
        let air = Sym::new("air"); let mut n = 0u32;
        let mut layers = Vec::with_capacity((hi.1 - lo.1 + 1) as usize);
        for y in lo.1..=hi.1 { let mut rows = Vec::new(); for z in lo.2..=hi.2 { let mut s = String::new(); for x in lo.0..=hi.0 { let i = self.get(x, y, z) as usize; if i > 0 && self.pal[i] != air { n += 1; } s.push(match i { 0 => '.', 1..=26 => (b'a' + i as u8 - 1) as char, _ => (b'A' + i as u8 - 27) as char }); } rows.push(s); } layers.push(rows); }
        // Layers under the template's own ground line go into the earth.
        (StructureDef { size: ((hi.0 - lo.0 + 1) as u8, (hi.1 - lo.1 + 1) as u8, (hi.2 - lo.2 + 1) as u8), palette: self.pal, layers, sink: (-lo.1).max(0) as u8, ..Default::default() }, n)
    }
    /// A porch and a cleared way in front of a doorway `wide` across at (x, y, z), facing -z: steps out over a drop, a notch into a rise.
    fn porch(&mut self, x: i32, y: i32, z: i32, half: i32, dz: i32, step: u8, air: u8) {
        for out in 1..=EDGE { let zz = z + dz * out; for dx in -half..=half { if self.get(x + dx, y - 1, zz) == 0 { self.put(x + dx, y - 1, zz, step); } for h in 0..3 { let cur = self.get(x + dx, y + h, zz); if cur == 0 { self.put(x + dx, y + h, zz, air); } } } }
    }
    /// Carry whatever stands on the ground line down into the earth, so nothing floats on a slope.
    fn footing(&mut self, depth: i32, block: u8, air: u8, skip: &[u8]) {
        for z in -EDGE..self.z + EDGE { for x in -EDGE..self.x + EDGE { let base = self.get(x, 0, z); if base == 0 || base == air || skip.contains(&base) { continue; } for y in 1..=depth { if self.get(x, -y, z) == 0 { self.put(x, -y, z, block); } } } }
    }
}

fn first(reg: &Registry, prefs: &[&str]) -> Sym { prefs.iter().map(|k| Sym::new(k)).find(|k| reg.block_ix.contains_key(k)).unwrap_or_else(|| Sym::new(prefs[0])) }
fn odd(v: f32, lo: i32, hi: i32) -> i32 { let n = (v.round() as i32).clamp(lo, hi); if n % 2 == 0 { (n + 1).min(hi) } else { n } }
fn rng(seed: u64, i: u64) -> u64 { rng::hash2(seed, i) }

/// The solid block whose colour is closest.
pub fn nearest_by_colour(c: u32, reg: &Registry) -> Option<Sym> {
    let mut best: Option<(f32, Sym)> = None;
    for (i, d) in reg.blocks.iter().enumerate().skip(1) { let p = reg.bprops(BlockId(i as u16)); if d.key.is_none() || d.origin != Origin::Core || p.get(Prop::Solid) < 50 || p.get(Prop::Opaque) < 50 || p.get(Prop::Loose) > 0 || d.role != BlockRole::None || d.shape != Shape::Cube { continue; } let dist = color::dist(c, d.look.base); if best.is_none_or(|b| dist < b.0 || (dist == b.0 && d.key < b.1)) { best = Some((dist, d.key)); } }
    best.map(|b| b.1)
}
/// The block most like some other thing, for "a house made of cheese" in a world without cheese.
pub fn nearest_block(props: &Props, look: Look, reg: &Registry) -> Option<Sym> {
    let mut best: Option<(f32, Sym)> = None;
    for (i, d) in reg.blocks.iter().enumerate().skip(1) { let p = reg.bprops(BlockId(i as u16)); if d.key.is_none() || d.origin != Origin::Core || p.get(Prop::Solid) < 50 || d.role != BlockRole::None || d.shape != Shape::Cube { continue; } let dist = p.distance(props) as f32 / 400.0 + color::dist(look.base, d.look.base) * 3.0; if best.is_none_or(|b| dist < b.0 || (dist == b.0 && d.key < b.1)) { best = Some((dist, d.key)); } }
    best.map(|b| b.1)
}

pub fn plain(tpl: Tpl, word: &str, reg: &Registry) -> StructureDef { let mut d = construct(&Spec::new(tpl), reg).def; d.key = Sym::slug(word); d.name = text::title_case(word); d }

pub fn construct(s: &Spec, reg: &Registry) -> Built {
    use Tpl::*;
    let has = |p: PartKind| s.with.contains(&p); let no = |p: PartKind| s.without.contains(&p);
    let defwall: &[&str] = match s.tpl { House | Barn | Hut | Windmill => &["plank", "stonework", "brick"], Dome => &["snow", "ice", "stonework"], Tent => &["wool", "thatch"], Maze => &["paleleaf_leaves", "pine_leaves", "bramble", "stonework"], Ship | Bridge => &["plank", "stonework"], Circle => &["standing_stone", "stone", "stonework"], Statue | Pillar | Pyramid | Tomb => &["stone", "stonework", "chalk"], Garden => &["fence", "plank"], _ => &["stonework", "brick", "stone", "plank"] };
    let wall_k = s.wall.unwrap_or_else(|| first(reg, defwall));
    let roof_k = s.roof.unwrap_or_else(|| match s.tpl { House | Hut | Barn | Well => first(reg, &["thatch", "plank", "slab"]), Windmill | Lighthouse => first(reg, &["plank", "thatch"]), _ => wall_k });
    let floor_k = s.floor.unwrap_or_else(|| match s.tpl { House | Hut | Barn | Tower | Lighthouse | Windmill | Ship => first(reg, &["plank", "stonework"]), Garden => first(reg, &["meadow_turf", "loam"]), _ => wall_k });
    let sc = s.scale.clamp(0.5, 2.6); let mut feats: Vec<&'static str> = vec![];
    let dims: (i32, i32, i32) = match s.tpl {
        House => { let w = odd(7.0 * sc * s.wide, 5, 19); let d = odd(6.0 * sc, 5, 15); (w + 4, 3 * 2 + (d + 3) / 2 + 6 + (3.0 * s.tall) as i32, d + 4) }
        Hut => { let w = odd(5.0 * sc * s.wide, 5, 9); (w + 2, 12, w + 2) }
        Barn => { let w = odd(9.0 * sc * s.wide, 7, 19); let d = odd(11.0 * sc, 7, 23); (w + 2, 20, d + 2) }
        Tower | Lighthouse | Windmill => { let w = odd(5.0 * sc * s.wide, 5, 11); (w + 10, 48, w + 6) }
        Wall => (odd(15.0 * sc * s.wide, 7, 47), 14, 4), Bridge => (odd(13.0 * sc * s.wide, 7, 47), 8, 3),
        Temple => { let w = odd(9.0 * sc * s.wide, 7, 21); (w + 4, 14, odd(11.0 * sc, 7, 25) + 4) }
        Pyramid => { let n = odd(13.0 * sc, 7, 41); (n, n / 2 + 2, n) }
        Well => (5, 6, 5), Fountain => (odd(7.0 * sc, 7, 13), 6, odd(7.0 * sc, 7, 13)),
        Statue => (13, 16, 13), Pillar => (3, 24, 3), Arch => (11, 16, 3), Stairs => (24, 24, 5),
        Castle => { let n = odd(23.0 * sc * s.wide, 17, 45); (n, 24, n) }
        Dome => { let r = (4.0 * sc).round().clamp(3.0, 10.0) as i32; (2 * r + 1, r + 2, 2 * r + 1) }
        Tent => (odd(5.0 * sc, 5, 11), 8, odd(6.0 * sc, 5, 13)),
        Circle => { let r = (5.0 * sc).round().clamp(4.0, 14.0) as i32; (2 * r + 1, 6, 2 * r + 1) }
        Maze => { let n = odd(15.0 * sc * s.wide, 9, 41); (n, 4, n) }
        Garden => (odd(9.0 * sc * s.wide, 7, 25), 4, odd(9.0 * sc, 7, 25)), Tomb => (7, 8, 9),
        Ship => (7, 14, odd(15.0 * sc, 11, 31)),
    };
    let mut c = Canvas::new(dims.0, dims.1, dims.2);
    let wall = c.ix(wall_k); let roof = c.ix(roof_k); let floor = c.ix(floor_k); let air = c.ix(Sym::new("air"));
    let trim = c.ix(first(reg, &["paleleaf_log", "pine_log", "elder_log", "plank"]));
    let glass = c.ix(first(reg, &["clearpane", "saltglass", "glasstone"])); let light = c.ix(first(reg, &["lantern", "torch", "lumen"])); let door = c.ix(first(reg, &["door"]));
    let mut sink = 0u8;
    let lit = !no(PartKind::Light);
    let found = c.ix(first(reg, &["stonework", "stone", "brick"]));
    // (x, y of the feet, z, half width) of each way in that faces -z; how deep the footings go; whether the floor sits flush with the ground.
    let mut doors: Vec<(i32, i32, i32, i32)> = vec![]; let mut back_doors: Vec<(i32, i32, i32, i32)> = vec![]; let mut foot = 0; let mut flush = false;
    match s.tpl {
        House | Hut | Barn => {
            let hut = s.tpl == Hut; let barn = s.tpl == Barn; let m = if s.tpl == House { 2 } else { 1 };
            let w = c.x - 2 * m; let d = c.z - 2 * m; let h = if hut { 2 } else if barn { (4.0 * s.tall) as i32 } else { (3.0 * s.tall).round() as i32 }.clamp(2, 8);
            let (x0, z0, x1, z1) = (m, m, m + w - 1, m + d - 1);
            c.fill((x0, 0, z0), (x1, 0, z1), floor); c.shell((x0, 1, z0), (x1, h, z1), wall); c.fill((x0 + 1, 1, z0 + 1), (x1 - 1, h, z1 - 1), air);
            for (x, z) in [(x0, z0), (x1, z0), (x0, z1), (x1, z1)] { c.fill((x, 1, z), (x, h, z), trim); }
            // roof: gable along x for houses and barns, pyramid for huts
            let mut top = h;
            if hut { for i in 0..=(w + 1) / 2 { let y = h + 1 + i; let (a, b) = (x0 - 1 + i, x1 + 1 - i); if a > b { break; } c.fill((a, y, z0 - 1 + i), (b, y, z1 + 1 - i), roof); if a + 1 < b { c.fill((a + 1, y, z0 + i), (b - 1, y, z1 - i), air); } top = y; } }
            else { for i in 0..=(d + 1) / 2 { let y = h + 1 + i; let (a, b) = (z0 - 1 + i, z1 + 1 - i); if a > b { break; } c.fill((x0 - 1, y, a), (x1 + 1, y, a), roof); c.fill((x0 - 1, y, b), (x1 + 1, y, b), roof); if a + 1 < b { c.fill((x0, y, a + 1), (x0, y, b - 1), wall); c.fill((x1, y, a + 1), (x1, y, b - 1), wall); c.fill((x0 + 1, y, a + 1), (x1 - 1, y, b - 1), air); } top = y; } }
            let cx = x0 + w / 2;
            if !no(PartKind::Door) { let dw = if barn { 1 } else { 0 }; c.fill((cx - dw, 1, z0), (cx + dw, if barn { 3 } else { 2 }, z0), if barn { air } else { door }); doors.push((cx, 1, z0, dw)); feats.push("a door"); }
            foot = FOOT; flush = true;
            if !no(PartKind::Window) && h >= 2 { for (x, z) in [(x0, z0 + d / 2), (x1, z0 + d / 2), (cx - 2, z1), (cx + 2, z1)] { if x >= x0 && x <= x1 && c.get(x, 2, z) == wall { c.set(x, 2, z, glass); } } if !hut { for x in [cx - 2, cx + 2] { if x > x0 && x < x1 { c.set(x, 2, z0, glass); } } } feats.push("windows"); }
            if has(PartKind::Chimney) || (s.tpl == House && !no(PartKind::Chimney) && has(PartKind::Hearth)) { let ch = c.ix(first(reg, &["brick", "stonework", "stone"])); let hearth = c.ix(first(reg, &["hearth"])); c.fill((x1 - 1, 1, z1 - 1), (x1 - 1, top + 1, z1 - 1), ch); c.set(x1 - 1, 1, z1 - 1, hearth); c.set(x1 - 1, 2, z1 - 1, air); feats.push("chimney and hearth"); }
            if lit { c.set(x0 + 1, 1, z0 + 1, light); feats.push("a light"); }
            if has(PartKind::Bed) || s.tpl == House { let bed = c.ix(first(reg, &["bedroll"])); c.set(x0 + 1, 1, z1 - 1, bed); feats.push("a bed"); }
            if has(PartKind::Crate) || barn { let cr = c.ix(first(reg, &["crate"])); c.set(x1 - 1, 1, z0 + 1, cr); if barn { c.set(x1 - 1, 1, z0 + 2, cr); c.fill((x0 + 1, h, z0 + d / 2), (x1 - 1, h, z1 - 1), floor); feats.push("a hay loft"); } feats.push("storage"); }
            if has(PartKind::Bell) { let b = c.ix(first(reg, &["bell"])); c.set(cx, top + 1, z0 + d / 2, b); feats.push("a bell"); }
            if has(PartKind::Garden) && m >= 2 { let fl = [c.ix(first(reg, &["daisy", "poppy"])), c.ix(first(reg, &["poppy", "bluebell"])), c.ix(first(reg, &["bluebell", "daisy"]))]; for x in x0..=x1 { if x != cx { c.set(x, 1, z0 - 2, fl[(rng(s.seed, x as u64) % 3) as usize]); } } feats.push("a flower bed"); }
            if has(PartKind::Fence) && m >= 2 { let f = c.ix(first(reg, &["fence"])); for x in 0..c.x { if x != cx { c.set(x, 1, 0, f); } c.set(x, 1, c.z - 1, f); } for z in 0..c.z { c.set(0, 1, z, f); c.set(c.x - 1, 1, z, f); } feats.push("a fence"); }
            // Whatever stands in the yard gets ground of its own, so it holds on a slope.
            let turf = c.ix(first(reg, &["meadow_turf", "loam"])); for z in 0..c.z { for x in 0..c.x { if c.get(x, 1, z) != 0 && c.get(x, 1, z) != air && c.get(x, 0, z) == 0 { c.set(x, 0, z, turf); } } }
        }
        Tower | Lighthouse | Windmill => {
            let w = c.x - 10; let (x0, z0) = (5, 3); let (x1, z1) = (x0 + w - 1, z0 + w - 1); let cx = x0 + w / 2; let cz = z0 + w / 2;
            let h = ((if s.tpl == Windmill { 9.0 } else if s.tpl == Lighthouse { 16.0 } else { 12.0 }) * sc * s.tall).round().clamp(6.0, 40.0) as i32;
            let ladder = c.ix(first(reg, &["ladder"]));
            c.fill((x0, 0, z0), (x1, 0, z1), floor); c.shell((x0, 1, z0), (x1, h, z1), wall); c.fill((x0 + 1, 1, z0 + 1), (x1 - 1, h, z1 - 1), air);
            if w >= 7 { for (x, z) in [(x0, z0), (x1, z0), (x0, z1), (x1, z1)] { c.fill((x, 0, z), (x, h + 2, z), 0); } for (x, z) in [(x0 + 1, z0 + 1), (x1 - 1, z0 + 1), (x0 + 1, z1 - 1), (x1 - 1, z1 - 1)] { c.fill((x, 0, z), (x, h, z), wall); } }
            for y in (4..h).step_by(4) { c.fill((x0 + 1, y, z0 + 1), (x1 - 1, y, z1 - 1), floor); if lit && y + 1 < h { c.set(x1 - 1 - i32::from(w >= 7), y + 1, cz, light); } }
            c.fill((x0 + 1, 1, cz), (x0 + 1, h, cz), ladder);
            for y in (2..h).step_by(4) { let side = (y / 4) % 4; let (x, z) = match side { 0 => (cx, z1), 1 => (x1, cz), 2 => (cx, z0), _ => (x0, cz) }; if c.get(x, y, z) == wall { c.set(x, y, z, if no(PartKind::Window) { wall } else { glass }); } }
            if !no(PartKind::Door) { c.fill((cx, 1, z0), (cx, 2, z0), door); doors.push((cx, 1, z0, 0)); feats.push("a door"); }
            foot = FOOT; flush = true;
            feats.push("ladder and floors");
            match s.tpl {
                Lighthouse => { c.fill((x0, h, z0), (x1, h, z1), floor); c.set(x0 + 1, h, cz, ladder); c.shell((x0, h + 1, z0), (x1, h + 2, z1), glass); c.fill((x0 + 1, h + 1, z0 + 1), (x1 - 1, h + 2, z1 - 1), air); let lamp = c.ix(first(reg, &["lumen", "lantern", "torch"])); c.fill((cx, h + 1, cz), (cx, h + 2, cz), lamp); c.fill((x0, h + 3, z0), (x1, h + 3, z1), roof); c.fill((x0 + 1, h + 4, z0 + 1), (x1 - 1, h + 4, z1 - 1), roof); feats.push("a lamp room"); }
                Windmill => { for i in 0..=(w + 1) / 2 { let y = h + 1 + i; if x0 - 1 + i > x1 + 1 - i { break; } c.fill((x0 - 1 + i, y, z0 - 1 + i), (x1 + 1 - i, y, z1 + 1 - i), roof); } let sail = c.ix(first(reg, &["wool", "plank", "thatch"])); let hub = h - 2; c.set(cx, hub, z0 - 1, trim); c.set(cx, hub, z0 - 2, trim); for i in 1..=4.min(hub - 1) { for (dx, dy) in [(i, 0), (-i, 0), (0, i), (0, -i)] { c.set(cx + dx, hub + dy, z0 - 2, if i == 1 { trim } else { sail }); if i > 1 { let (ox, oy) = if dx != 0 { (0, if dx > 0 { 1 } else { -1 }) } else { (if dy > 0 { -1 } else { 1 }, 0) }; c.set(cx + dx + ox, hub + dy + oy, z0 - 2, sail); } } } feats.push("four sails"); }
                _ => { c.fill((x0, h, z0), (x1, h, z1), floor); c.set(x0 + 1, h, cz, ladder); for x in x0..=x1 { for z in z0..=z1 { if (x == x0 || x == x1 || z == z0 || z == z1) && (x + z) % 2 == 0 { c.set(x, h + 1, z, wall); } } } if has(PartKind::Roof) { for i in 0..=(w + 1) / 2 { let y = h + 2 + i; if x0 + i > x1 - i { break; } c.fill((x0 + i, y, z0 + i), (x1 - i, y, z1 - i), roof); } feats.push("a pointed roof"); } else { feats.push("battlements"); if lit { c.set(cx, h + 1, cz, light); } }
                    if has(PartKind::Bell) { let b = c.ix(first(reg, &["bell"])); c.set(cx, h - 1, cz, b); feats.push("a bell"); }
                    if has(PartKind::Flag) { let f = c.ix(first(reg, &["wool"])); c.fill((x1, h + 1, z1), (x1, h + 4, z1), trim); c.fill((x1 + 1, h + 3, z1), (x1 + 2, h + 4, z1), f); feats.push("a flag"); } }
            }
        }
        Wall => {
            let h = (4.0 * s.tall).round().clamp(2.0, 10.0) as i32; let n = c.x;
            c.fill((0, 0, 1), (n - 1, h, 2), wall); for x in 0..n { if x % 2 == 0 { c.set(x, h + 1, 1, wall); } }
            if has(PartKind::Door) || n >= 15 { let cx = n / 2; c.fill((cx - 1, 1, 1), (cx + 1, 3.min(h - 1), 2), air); c.fill((cx - 1, 0, 1), (cx + 1, 0, 2), floor); doors.push((cx, 1, 1, 1)); back_doors.push((cx, 1, 2, 1)); feats.push("a gate"); }
            if has(PartKind::Turret) { for x0 in [0, n - 3] { c.fill((x0, 0, 0), (x0 + 2, h + 2, 3), wall); for (x, z) in [(x0, 0), (x0 + 2, 0), (x0, 3), (x0 + 2, 3)] { c.set(x, h + 3, z, wall); } if lit { c.set(x0 + 1, h + 3, 1, light); } } feats.push("end turrets"); }
            feats.push("battlements"); foot = FOOT; flush = true;
        }
        Bridge => {
            let n = c.x; let fence = c.ix(first(reg, &["fence"])); let rise = 3;
            c.fill((0, rise, 0), (n - 1, rise, 2), floor);
            for x in 0..n { let e = x.min(n - 1 - x); if e < 2 { c.fill((x, 0, 0), (x, rise - 1, 2), wall); } else if e < 3 { c.fill((x, 1, 0), (x, rise - 1, 2), wall); } else if e < 5 { c.fill((x, 2, 0), (x, rise - 1, 2), wall); }
                if !no(PartKind::Fence) { c.set(x, rise + 1, 0, fence); c.set(x, rise + 1, 2, fence); } }
            if lit { for x in [0, n - 1] { c.set(x, rise + 2, 0, light); c.set(x, rise + 2, 2, light); } }
            sink = rise as u8; feats.push("an arch and railings");
        }
        Temple => {
            let (w, d) = (c.x - 4, c.z - 4); let h = (4.0 * s.tall).round().clamp(3.0, 8.0) as i32;
            c.fill((0, 0, 0), (c.x - 1, 0, c.z - 1), wall); c.fill((1, 1, 1), (c.x - 2, 1, c.z - 2), wall);
            let (x0, z0, x1, z1) = (2, 2, 1 + w, 1 + d);
            c.fill((x0, 2, z0), (x1, 2, z1), floor);
            for x in (x0..=x1).step_by(2) { for z in [z0, z1] { c.fill((x, 3, z), (x, 2 + h, z), wall); } } for z in (z0..=z1).step_by(2) { for x in [x0, x1] { c.fill((x, 3, z), (x, 2 + h, z), wall); } }
            c.fill((x0 - 1, 3 + h, z0 - 1), (x1 + 1, 3 + h, z1 + 1), roof); c.fill((x0, 4 + h, z0 + 1), (x1, 4 + h, z1 - 1), roof); if d >= 9 { c.fill((x0, 5 + h, z0 + 3), (x1, 5 + h, z1 - 3), roof); }
            if has(PartKind::Window) { for z in (z0 + 1..z1).step_by(2) { for x in [x0, x1] { c.fill((x, 3, z), (x, 3, z), wall); c.fill((x, 4, z), (x, 2 + h, z), glass); } } feats.push("windows between the pillars"); }
            let altar = c.ix(first(reg, &["altar", "shrine", "stonework"])); c.set(x0 + w / 2, 3, z0 + d / 2 + 1, altar);
            if lit { for (x, z) in [(x0 + 1, z0 + 1), (x1 - 1, z0 + 1), (x0 + 1, z1 - 1), (x1 - 1, z1 - 1)] { c.set(x, 3, z, light); } }
            doors.push((x0 + w / 2, 1, 0, 1)); foot = FOOT;
            feats.push("a pillared hall and an altar");
        }
        Pyramid => {
            let n = c.x; for i in 0..=n / 2 { c.fill((i, i, i), (n - 1 - i, i, n - 1 - i), wall); }
            let m = n / 2; c.fill((m - 1, 1, m - 1), (m + 1, 2, m + 1), air); c.fill((m, 1, 0), (m, 2, m - 2), air);
            let cr = c.ix(first(reg, &["crate"])); c.set(m, 1, m + 1, cr); if lit { c.set(m - 1, 1, m, light); }
            if has(PartKind::Light) { c.set(m, n / 2, m, light); }
            doors.push((m, 1, 0, 0)); foot = FOOT; flush = true;
            feats.push("a hidden chamber");
        }
        Well => {
            let water = c.ix(first(reg, &["water"])); c.shell((1, 0, 1), (3, 2, 3), wall); c.fill((2, 0, 2), (2, 1, 2), water); c.set(2, 2, 2, air);
            for (x, z) in [(1, 1), (3, 3)] { c.fill((x, 3, z), (x, 4, z), trim); } c.fill((1, 5, 1), (3, 5, 3), roof); sink = 2; feats.push("water and a little roof");
        }
        Fountain => {
            let n = c.x; let m = n / 2; let water = c.ix(first(reg, &["water"]));
            for x in 0..n { for z in 0..n { let d2 = (x - m) * (x - m) + (z - m) * (z - m); if d2 <= m * m + 1 { c.set(x, 0, z, wall); if d2 > (m - 1) * (m - 1) { c.set(x, 1, z, wall); } else { c.set(x, 1, z, water); } } } }
            c.fill((m, 1, m), (m, 3, m), wall); c.set(m, 4, m, water); if lit && n >= 9 { c.set(m, 2, m, light); } foot = 2; flush = true; feats.push("a basin and a spout");
        }
        Statue => {
            foot = FOOT;
            let (m, y0) = (6, 2); c.fill((m - 2, 0, m - 2), (m + 2, 0, m + 2), wall); c.fill((m - 1, 1, m - 1), (m + 1, 1, m + 1), wall);
            let k = if sc >= 1.5 { 2 } else { 1 };
            match s.figure {
                BodyPlan::Quadruped | BodyPlan::Crab | BodyPlan::Bug => { for (x, z) in [(m - 1, m - 2), (m + 1, m - 2), (m - 1, m + 2), (m + 1, m + 2)] { c.fill((x, y0, z), (x, y0 + k, z), wall); } c.fill((m - 1, y0 + k + 1, m - 2), (m + 1, y0 + k + 2, m + 2), wall); c.fill((m - 1, y0 + k + 2, m - 4), (m + 1, y0 + k + 4, m - 3), wall); c.set(m, y0 + k + 3, m + 3, wall); c.set(m - 1, y0 + k + 5, m - 3, wall); c.set(m + 1, y0 + k + 5, m - 3, wall); feats.push("a four-legged figure"); }
                BodyPlan::Bird | BodyPlan::Ray => { c.fill((m, y0, m), (m, y0 + 1, m), wall); c.fill((m - 1, y0 + 2, m - 1), (m + 1, y0 + 4, m + 1), wall); c.fill((m - 5, y0 + 4, m), (m + 5, y0 + 4, m), wall); c.fill((m - 4, y0 + 5, m), (m - 3, y0 + 5, m), wall); c.fill((m + 3, y0 + 5, m), (m + 4, y0 + 5, m), wall); c.fill((m, y0 + 5, m - 1), (m, y0 + 6, m - 1), wall); c.set(m, y0 + 6, m - 2, wall); feats.push("a winged figure"); }
                BodyPlan::Serpent | BodyPlan::Fish | BodyPlan::Blob | BodyPlan::Wisp => { for i in 0..(8 * k) { let dx = [0, 1, 1, 0, -1, -1][(i % 6) as usize]; c.set(m + dx, y0 + i, m, wall); c.set(m + dx, y0 + i, m + 1, wall); } c.fill((m - 1, y0 + 8 * k, m - 1), (m + 1, y0 + 8 * k + 1, m + 1), wall); feats.push("a coiling figure"); }
                _ => { let l = 2 * k + 1; c.fill((m - 1, y0, m), (m - 1, y0 + l, m), wall); c.fill((m + 1, y0, m), (m + 1, y0 + l, m), wall); c.fill((m - 1, y0 + l + 1, m), (m + 1, y0 + l + 3 * k, m), wall); c.fill((m - 2, y0 + l + 2 * k, m), (m - 2, y0 + l + 3 * k, m), wall); c.fill((m + 2, y0 + l + 2 * k, m), (m + 2, y0 + l + 3 * k, m), wall); c.fill((m + 2, y0 + l + 3 * k, m), (m + 2, y0 + l + 3 * k + 2, m), wall); c.fill((m, y0 + l + 3 * k + 1, m), (m, y0 + l + 3 * k + k + 1, m), wall); if lit && has(PartKind::Light) { c.set(m + 2, y0 + l + 3 * k + 3, m, light); } feats.push("a standing figure with one arm raised"); }
            }
        }
        Pillar => { let h = (8.0 * sc * s.tall).round().clamp(4.0, 20.0) as i32; c.fill((0, 0, 0), (2, 0, 2), wall); c.fill((1, 1, 1), (1, h, 1), wall); c.fill((0, h + 1, 0), (2, h + 1, 2), wall); if lit { c.set(1, h + 2, 1, light); } foot = FOOT; feats.push("a capital"); }
        Arch => { let h = (5.0 * sc * s.tall).round().clamp(4.0, 12.0) as i32; let n = c.x; c.fill((0, 0, 0), (1, h, 2), wall); c.fill((n - 2, 0, 0), (n - 1, h, 2), wall); c.fill((0, h + 1, 0), (n - 1, h + 2, 2), wall); c.fill((2, h, 0), (2, h, 2), wall); c.fill((n - 3, h, 0), (n - 3, h, 2), wall); c.fill((n / 2, h + 3, 0), (n / 2, h + 3, 2), wall); if lit { c.set(n / 2, h, 1, light); } foot = FOOT; feats.push("a keystone"); }
        Stairs => { let h = (8.0 * sc * s.tall).round().clamp(4.0, 22.0) as i32; for i in 0..h { c.fill((i, 0, 1), (i, i, 3), wall); } c.fill((h, 0, 0), (h + 1, h - 1, 4), wall); if lit { c.set(h, h, 0, light); c.set(h, h, 4, light); } foot = FOOT; feats.push("a landing"); }
        Castle => {
            let n = c.x; let h = (5.0 * s.tall).round().clamp(4.0, 9.0) as i32; let t = 5; let m = n / 2;
            // A level yard: the hill is cut away inside the walls and paved.
            let yard = c.ix(first(reg, &["path", "gravel", "stonework"])); c.fill((3, 0, 3), (n - 4, 0, n - 4), yard); c.fill((3, 1, 3), (n - 4, (h + 9).min(c.y - 1), n - 4), air);
            doors.push((m, 1, 2, 1)); foot = FOOT; flush = true;
            c.shell((2, 0, 2), (n - 3, h, n - 3), wall); for i in 2..n - 2 { if i % 2 == 0 { c.set(i, h + 1, 2, wall); c.set(i, h + 1, n - 3, wall); c.set(2, h + 1, i, wall); c.set(n - 3, h + 1, i, wall); } }
            for (x0, z0) in [(0, 0), (n - t, 0), (0, n - t), (n - t, n - t)] { c.shell((x0, 0, z0), (x0 + t - 1, h + 3, z0 + t - 1), wall); c.fill((x0 + 1, 1, z0 + 1), (x0 + t - 2, h + 2, z0 + t - 2), air); c.fill((x0, h + 3, z0), (x0 + t - 1, h + 3, z0 + t - 1), floor); for (x, z) in [(x0, z0), (x0 + t - 1, z0), (x0, z0 + t - 1), (x0 + t - 1, z0 + t - 1), (x0 + 2, z0), (x0 + 2, z0 + t - 1), (x0, z0 + 2), (x0 + t - 1, z0 + 2)] { c.set(x, h + 4, z, wall); } if lit { c.set(x0 + 2, h + 4, z0 + 2, light); } }
            c.fill((m - 1, 1, 2), (m + 1, 3, 2), air); c.fill((m - 1, 0, 2), (m + 1, 0, 2), floor);
            let k = 3; c.fill((m - k, 0, m - k), (m + k, 0, m + k), floor); c.shell((m - k, 1, m - k), (m + k, h + 5, m + k), wall); c.fill((m - k + 1, 1, m - k + 1), (m + k - 1, h + 4, m + k - 1), air); c.fill((m - k, h + 5, m - k), (m + k, h + 5, m + k), floor); for i in -k..=k { if i % 2 == 0 { c.set(m + i, h + 6, m - k, wall); c.set(m + i, h + 6, m + k, wall); c.set(m - k, h + 6, m + i, wall); c.set(m + k, h + 6, m + i, wall); } }
            c.fill((m, 1, m - k), (m, 2, m - k), door); c.fill((m - k + 1, 5, m - k + 1), (m + k - 1, 5, m + k - 1), floor); for (x, z) in [(m - k, m), (m + k, m), (m, m + k)] { c.set(x, 3, z, glass); c.set(x, 7.min(h + 3), z, glass); }
            if lit { c.set(m - k + 1, 1, m - k + 1, light); } let bed = c.ix(first(reg, &["bedroll"])); c.set(m + k - 1, 1, m + k - 1, bed);
            if has(PartKind::Moat) { let water = c.ix(first(reg, &["water"])); for i in 0..n { for (x, z) in [(i, 0), (i, n - 1), (0, i), (n - 1, i)] { if c.get(x, 0, z) == 0 { c.set(x, 0, z, water); } } } feats.push("a moat"); }
            if has(PartKind::Flag) { let f = c.ix(first(reg, &["wool"])); c.fill((m, h + 6, m), (m, h + 9, m), trim); c.fill((m + 1, h + 8, m), (m + 2, h + 9, m), f); feats.push("a flag"); }
            feats.push("four towers, a gate and a keep");
        }
        Dome => {
            let r = c.x / 2; for x in 0..c.x { for z in 0..c.z { for y in 0..=r { let d2 = (x - r) * (x - r) + (z - r) * (z - r) + y * y; if d2 <= r * r + r / 2 { c.set(x, y + 1, z, if d2 > (r - 1) * (r - 1) { wall } else { air }); } } if (x - r) * (x - r) + (z - r) * (z - r) <= r * r + r / 2 { c.set(x, 0, z, floor); } } }
            if !no(PartKind::Door) { c.fill((r, 1, 0), (r, 2, 1), air); doors.push((r, 1, 0, 0)); feats.push("a doorway"); }
            foot = FOOT; flush = true;
                if lit { c.set(r, 1, r, light); }
                if has(PartKind::Window) { c.set(r, r + 1, r, glass); feats.push("a skylight"); }
        }
        Tent => { let (w, d) = (c.x, c.z); let pole = trim; for z in 0..d { for x in 0..w { let y = x.min(w - 1 - x) + 1; c.set(x, y, z, wall); if z == d - 1 { for yy in 1..y { c.set(x, yy, z, wall); } } } } c.fill((w / 2, 1, d / 2), (w / 2, w / 2, d / 2), pole); let bed = c.ix(first(reg, &["bedroll"])); c.set(w / 2 - 1, 1, d - 2, bed); if lit { c.set(w / 2 + 1, 1, 1, light); } let ground = c.ix(first(reg, &["thatch", "wool", "plank"])); for z in 0..d { for x in 0..w { if c.get(x, 0, z) == 0 { c.set(x, 0, z, ground); } } } for z in 0..d - 1 { for x in 1..w - 1 { for y in 1..(x.min(w - 1 - x) + 1) { if c.get(x, y, z) == 0 { c.set(x, y, z, air); } } } } doors.push((w / 2, 1, 0, 1)); foot = 2; flush = true; feats.push("a bedroll inside"); }
        Circle => {
            let r = c.x / 2; let n = (r * 2).clamp(8, 16);
            for i in 0..n { let a = i as f32 / n as f32 * std::f32::consts::TAU; let (x, z) = (r + (a.cos() * r as f32).round() as i32, r + (a.sin() * r as f32).round() as i32); let h = 2 + (rng(s.seed, i as u64) % 2) as i32 + i32::from(i % (n / 4) == 0); c.fill((x, 0, z), (x, h, z), wall); }
            let altar = c.ix(first(reg, &["altar", "shrine", "standing_stone", "stone"])); c.set(r, 0, r, altar); if has(PartKind::Light) { c.set(r, 1, r, light); } feats.push("a ring of standing stones");
        }
        Maze => {
            let n = c.x; let h = (3.0 * s.tall).round().clamp(2.0, 3.0) as i32; c.fill((0, 0, 0), (n - 1, h - 1, n - 1), wall);
            let cells = (n - 1) / 2; let mut seen = vec![false; (cells * cells) as usize]; let mut stack = vec![(0i32, 0i32)]; seen[0] = true; let mut step = 0u64;
            c.fill((1, 0, 1), (1, h - 1, 1), air);
            while let Some(&(cx, cz)) = stack.last() {
                step += 1; let mut dirs = [(1, 0), (-1, 0), (0, 1), (0, -1)]; let mut rr = Rng::from_seed(rng(s.seed, step)); rr.shuffle(&mut dirs);
                let next = dirs.iter().map(|(dx, dz)| (cx + dx, cz + dz, *dx, *dz)).find(|(x, z, _, _)| *x >= 0 && *z >= 0 && *x < cells && *z < cells && !seen[(*x + *z * cells) as usize]);
                match next { Some((x, z, dx, dz)) => { seen[(x + z * cells) as usize] = true; c.fill((1 + 2 * cx + dx, 0, 1 + 2 * cz + dz), (1 + 2 * cx + dx, h - 1, 1 + 2 * cz + dz), air); c.fill((1 + 2 * x, 0, 1 + 2 * z), (1 + 2 * x, h - 1, 1 + 2 * z), air); stack.push((x, z)); } None => { stack.pop(); } }
            }
            c.fill((1, 0, 0), (1, h - 1, 0), air); c.fill((n - 2, 0, n - 1), (n - 2, h - 1, n - 1), air);
            let m = 1 + 2 * (cells / 2); if lit { c.set(m, 0, m, light); }
            // A level floor under the whole maze, so its paths hold on a slope.
            let path = c.ix(first(reg, &["path", "gravel", "loam"])); for z in 0..n { for x in 0..n { c.put(x, -1, z, path); c.put(x, -2, z, found); c.put(x, -3, z, found); } }
            feats.push("one way in, one way out");
        }
        Garden => {
            let (w, d) = (c.x, c.z); let path = c.ix(first(reg, &["path", "gravel", "loam"])); let water = c.ix(first(reg, &["water"]));
            c.fill((0, 0, 0), (w - 1, 0, d - 1), floor); c.shell((0, 1, 0), (w - 1, 1, d - 1), wall); c.set(w / 2, 1, 0, air);
            let fl = [c.ix(first(reg, &["daisy"])), c.ix(first(reg, &["poppy", "daisy"])), c.ix(first(reg, &["bluebell", "daisy"])), c.ix(first(reg, &["lily", "fern", "daisy"])), 0, 0];
            for x in 1..w - 1 { for z in 1..d - 1 { if x == w / 2 || z == d / 2 { c.set(x, 0, z, path); } else { let k = fl[(rng(s.seed, (x * 64 + z) as u64) % 6) as usize]; if k != 0 { c.set(x, 1, z, k); } } } }
            c.set(w / 2, 0, d / 2, water); if lit { c.set(1, 1, 1, light); c.set(w - 2, 1, d - 2, light); } doors.push((w / 2, 1, 0, 0)); foot = 2; flush = true; feats.push("flower beds, paths and a pond");
        }
        Tomb => {
            c.fill((0, 0, 0), (6, 0, 8), wall); c.shell((1, 1, 1), (5, 3, 7), wall); c.fill((2, 1, 2), (4, 3, 6), air); c.fill((0, 4, 0), (6, 4, 8), wall); c.fill((1, 5, 1), (5, 5, 7), wall); c.fill((2, 6, 3), (4, 6, 5), wall);
            c.fill((3, 1, 1), (3, 2, 1), door); let cr = c.ix(first(reg, &["crate"])); c.fill((3, 1, 5), (3, 1, 6), cr); let cairn = c.ix(first(reg, &["cairn", "standing_stone", "stone"])); c.set(3, 7, 4, cairn); if has(PartKind::Light) { c.set(2, 1, 2, light); }
            doors.push((3, 1, 0, 0)); foot = FOOT; flush = true; feats.push("a sealed door and a stone coffer");
        }
        Ship => {
            let (w, l) = (c.x, c.z); let m = w / 2; let sail = c.ix(first(reg, &["wool", "thatch"]));
            for z in 0..l { let e = z.min(l - 1 - z); let half = if e == 0 { 0 } else if e < 3 { 1 } else if e < 5 { 2 } else { 3.min(m) }; c.set(m, 0, z, wall); for x in (m - (half - 1).max(0))..=(m + (half - 1).max(0)) { c.set(x, 1, z, wall); } for x in (m - half)..=(m + half) { let rim = x == m - half || x == m + half || e == 0; c.set(x, 2, z, if rim { wall } else { floor }); if rim { c.set(x, 3, z, wall); } } }
            c.fill((m, 3, l / 2), (m, 11, l / 2), trim); c.fill((m - 2, 6, l / 2 + 1), (m + 2, 10, l / 2 + 1), sail); if lit { c.set(m, 3, 1, light); }
                if has(PartKind::Flag) { c.set(m, 12, l / 2, sail); }
            sink = 1; feats.push("a mast and a square sail");
        }
    }
    let _ = (roof, floor, glass, air);
    let missing: Vec<Sym> = c.pal.iter().skip(1).copied().filter(|k| k.as_str() != "air" && !reg.block_ix.contains_key(k)).collect();
    // Standing on real ground: footings under everything, a porch and a cleared way at each door, and floors level with the grass.
    for (x, y, z, half) in &doors { c.porch(*x, *y, *z, *half, -1, found, air); }
    for (x, y, z, half) in &back_doors { c.porch(*x, *y, *z, *half, 1, found, air); }
    if foot > 0 { let water = c.pal.iter().position(|k| k.as_str() == "water").map_or(255, |i| i as u8); c.footing(foot, found, air, &[water]); }
    let (mut def, blocks) = c.finish(); def.sink = def.sink + sink + u8::from(flush);
    // places that are meant to have the sky over them (promise.rs asks for no roof, lamp or door there)
    if matches!(s.tpl, Wall | Bridge | Well | Fountain | Statue | Pillar | Arch | Stairs | Circle | Maze | Garden | Ship) { def.tags.push(Sym::new(OPEN_AIR)); }
    Built { def, wall: wall_k, roof: roof_k, blocks, features: feats, missing }
}
