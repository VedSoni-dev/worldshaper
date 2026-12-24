//! Checks for the feature passes on shipped content: valley landmarks, sight lines, walkability, ores, caves, trees, stamping.
use crate::{structures, trees, valley, ColumnBuf, Generator};
use std::{collections::{HashMap, VecDeque}, sync::{Arc, Mutex, OnceLock}};
use ws_types::*;

/// 0 air, 1 soft (plants), 2 solid, 3 liquid; plus the block ids for counting.
struct World { g: Generator, cols: Mutex<HashMap<(i32, i32), Arc<Vec<Cell>>>> }
impl World {
    fn col(&self, cx: i32, cz: i32) -> Arc<Vec<Cell>> {
        if let Some(c) = self.cols.lock().unwrap().get(&(cx, cz)) { return c.clone(); }
        let mut b = ColumnBuf::new(ColumnPos::new(cx, cz)); self.g.fill(ColumnPos::new(cx, cz), &mut b);
        let c = Arc::new(b.cells); self.cols.lock().unwrap().insert((cx, cz), c.clone()); c
    }
    fn get(&self, x: i32, y: i32, z: i32) -> BlockId { if !(0..256).contains(&y) { return BlockId::AIR; } self.col(x >> 5, z >> 5)[(x & 31) as usize | ((z & 31) as usize) << 5 | (y as usize) << 10].block() }
    fn key(&self, x: i32, y: i32, z: i32) -> &'static str { self.g.reg.block(self.get(x, y, z)).key.as_str() }
    fn solid(&self, b: BlockId) -> bool { !b.is_air() && self.g.reg.bprops(b).get(Prop::Solid) > 0 }
    fn fluid(&self, b: BlockId) -> bool { !b.is_air() && self.g.reg.bprops(b).get(Prop::Fluid) > 0 }
}
fn world() -> &'static World {
    static W: OnceLock<World> = OnceLock::new();
    W.get_or_init(|| { let c = ws_content::content(); World { g: Generator::new(&WorldSettings::default(), Arc::new(c.registry.clone())), cols: Mutex::new(HashMap::new()) } })
}
fn place(k: &str) -> BlockPos { world().g.valley.as_ref().unwrap().place(k).unwrap_or_else(|| panic!("no place {k}")) }

#[test]
fn spawn_and_landmark_blocks() {
    let w = world();
    let (s, yaw) = w.g.spawn();
    assert_eq!((s.x, s.z, yaw), (0, 0, 0.0));
    assert!(w.solid(w.get(0, s.y - 1, 0)) && w.get(0, s.y, 0).is_air() && w.get(0, s.y + 1, 0).is_air(), "spawn at {s:?}");
    assert_eq!(s.y, 109);
    for (place_key, block) in [("bell_bell", "bell"), ("shrine_shrine", "shrine"), ("home_venn_bed", "bedroll"), ("home_venn_bed2", "bedroll"), ("home_tull_bed", "bedroll"), ("home_karsh_bed", "bedroll"), ("home_quill_bed", "bedroll"),
        ("home_orrel_bed", "bedroll"), ("home_hesk_bed", "bedroll"), ("home_ilka_bed", "bedroll"), ("home_dell_bed", "bedroll"), ("home_fennick_bed", "bedroll"), ("hut_bed", "bedroll"), ("hut_rock", "stone"), ("stall_weight", "crate"), ("bell_top", "thatch")] {
        let p = place(place_key);
        if block == "bedroll" { assert_eq!(w.g.reg.block(w.get(p.x, p.y, p.z)).role, BlockRole::Bed, "{place_key} at {p:?} is {}", w.key(p.x, p.y, p.z)); continue; }
        assert_eq!(w.key(p.x, p.y, p.z), block, "{place_key} at {p:?}");
    }
    // Doors lead somewhere: the spot outside each door is free and has a floor.
    for k in ["home_venn", "home_tull", "home_karsh", "home_quill", "home_orrel", "home_hesk", "home_ilka", "home_dell", "home_fennick", "forge", "bakery", "shrine", "hut", "barn", "bell"] {
        let p = place(&format!("{k}_door"));
        assert!(!w.solid(w.get(p.x, p.y, p.z)) && !w.solid(w.get(p.x, p.y + 1, p.z)) && w.solid(w.get(p.x, p.y - 1, p.z)), "{k}_door at {p:?}: {} {} {}", w.key(p.x, p.y - 1, p.z), w.key(p.x, p.y, p.z), w.key(p.x, p.y + 1, p.z));
    }
    let near = |c: BlockPos, r: i32, key: &str| { let mut n = 0; for z in -r..=r { for y in -r..=r { for x in -r..=r { if w.key(c.x + x, c.y + y, c.z + z) == key { n += 1; } } } } n };
    assert!(near(place("forge"), 5, "forge") >= 1 && near(place("bakery"), 5, "kiln") >= 1 && near(place("well"), 2, "water") >= 2);
    assert_eq!(near(place("stones"), 8, "standing_stone"), 28);
    assert_eq!(near(place("stones"), 3, "altar"), 1);
    assert!(near(place("boundary"), 10, "boundary_stone") >= 4 && near(place("farm"), 12, "tilled_soil") > 200 && near(place("farm"), 3, "scarecrow") == 1);
    assert!(near(place("oak"), 12, "elder_log") > 40 && near(place("grove"), 14, "elder_log") > 100 && near(place("first_alder"), 3, "paleleaf_log") >= 4);
    assert!(near(place("pen"), 8, "fence") > 30 && near(place("bridge"), 8, "plank") >= 20 && near(place("wolf_wood"), 12, "pine_log") > 40);
    assert!(near(place("yawn_chamber"), 9, "glowcap") >= 5 && near(place("yawn_chamber"), 12, "char_seam") >= 4 && near(place("yawn_chamber"), 12, "russet_ore") >= 4);
    // The bakery and the Dell house have cellars.
    for k in ["bakery_cellar", "home_dell_cellar"] { let p = place(k); assert!(w.get(p.x, p.y, p.z).is_air() && w.solid(w.get(p.x, p.y - 1, p.z)), "{k}"); }
    assert!(w.g.landmarks(0, 0, 300).len() >= 35);
}

#[test]
fn sight_lines_are_clear() {
    let w = world();
    for (i, (eye, to)) in w.g.valley.as_ref().unwrap().sight_lines().iter().enumerate() {
        let len = (*to - *eye).length();
        let mut t = 0.3;
        while t < len - 1.6 {
            let p = *eye + (*to - *eye) * (t / len);
            let b = w.get(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
            assert!(!w.solid(b), "sight line {i} blocked by {} at {p:?} ({t:.1} of {len:.1})", w.g.reg.block(b).key);
            t += 0.2;
        }
        // And the thing itself is there.
        let hit = (0..12).any(|k| { let p = *to + (*to - *eye) * (k as f32 * 0.15 / len); !w.get(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32).is_air() });
        assert!(hit || i == 3, "nothing at the end of sight line {i}");
    }
}

#[test]
fn every_landmark_can_be_walked_to() {
    let w = world();
    let (s, _) = w.g.spawn();
    let free = |x: i32, y: i32, z: i32| { let b = w.get(x, y, z); (!w.solid(b) && !w.fluid(b)) || w.g.reg.block(b).role == BlockRole::Door };
    let stand = |x: i32, y: i32, z: i32| w.solid(w.get(x, y - 1, z)) && free(x, y, z) && free(x, y + 1, z);
    let mut seen: HashMap<(i32, i32, i32), u32> = HashMap::new();
    let mut q = VecDeque::new();
    seen.insert((s.x, s.y, s.z), 0); q.push_back((s.x, s.y, s.z));
    while let Some((x, y, z)) = q.pop_front() {
        let d = seen[&(x, y, z)];
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, nz) = (x + dx, z + dz);
            if nx.abs() > 232 || nz.abs() > 232 { continue; }
            // Step up one (needs headroom), walk level, or drop up to three.
            for ny in (y - 3..=y + 1).rev() {
                if !stand(nx, ny, nz) { continue; }
                if ny > y && !free(x, y + 2, z) { continue; }
                if ny < y && !(ny + 2..=y + 1).all(|yy| free(nx, yy, nz)) { continue; }
                if let std::collections::hash_map::Entry::Vacant(e) = seen.entry((nx, ny, nz)) { e.insert(d + 1); q.push_back((nx, ny, nz)); }
                break;
            }
        }
    }
    let reach = |p: BlockPos, r: i32| { let mut best = u32::MAX; for z in -r..=r { for x in -r..=r { for y in -3..=3 { if let Some(d) = seen.get(&(p.x + x, p.y + y, p.z + z)) { best = best.min(*d); } } } } best };
    for (k, r, limit) in [("knoll", 1, 10), ("first_alder", 2, 30), ("copse", 4, 60), ("pen", 4, 60), ("farm", 6, 80), ("fisher_rock", 2, 100), ("bridge", 2, 100), ("green", 3, 200), ("well", 2, 200), ("stall_customer", 1, 220),
        ("oak", 5, 260), ("grove", 6, 320), ("boundary", 6, 120), ("stones", 3, 400), ("old_arch", 6, 200), ("lake", 34, 260), ("wolf_wood", 10, 400), ("wolf_den", 3, 500), ("cave", 3, 260), ("yawn_chamber", 6, 420), ("stepping", 3, 260),
        ("gap", 6, 520), ("spring", 8, 600), ("hut_door", 1, 420), ("hut_bed", 2, 440), ("bell_ringer", 1, 9999), ("shrine_kneel", 1, 300), ("forge_work", 1, 260), ("bakery_work", 1, 260), ("barn_in", 1, 200),
        ("home_venn_bed", 1, 300), ("home_tull_bed", 1, 300), ("home_karsh_bed", 1, 300), ("home_quill_bed", 1, 300), ("home_orrel_bed", 1, 300), ("home_hesk_bed", 1, 300), ("home_ilka_bed", 1, 300), ("home_dell_bed", 1, 300), ("home_fennick_bed", 1, 300)] {
        let d = reach(place(k), r);
        // bell_ringer needs the ladder, which a walk does not climb.
        if k == "bell_ringer" { continue; }
        assert!(d <= limit, "{k}: {} steps from the knoll (limit {limit})", if d == u32::MAX { "no path".to_string() } else { d.to_string() });
    }
}

#[test]
fn ores_near_home_and_by_depth() {
    let w = world();
    let mut count: HashMap<&'static str, (u32, i32, i32)> = HashMap::new();
    for cz in -5..5 { for cx in -5..5 {
        let c = w.col(cx, cz);
        for (i, cell) in c.iter().enumerate() {
            let k = w.g.reg.block(cell.block()).key.as_str();
            if matches!(k, "char_seam" | "russet_ore" | "wen_ore" | "harrow_ore" | "keening_shard" | "lumen" | "chert" | "clay") { let y = (i >> 10) as i32; let e = count.entry(k).or_insert((0, 255, 0)); e.0 += 1; e.1 = e.1.min(y); e.2 = e.2.max(y); }
        }
    } }
    println!("ores within 160 m of the knoll: {count:?}");
    for (k, lo, hi) in [("char_seam", 60 - 6, 130 + 6), ("russet_ore", 64 - 6, 120 + 6), ("wen_ore", 14, 96), ("harrow_ore", 6, 54 + 22), ("keening_shard", 2, 26)] {
        let c = count.get(k).copied().unwrap_or((0, 0, 0));
        assert!(c.0 > 0, "no {k} near home");
        assert!(c.1 >= lo && c.2 <= hi, "{k} at y {}..{} outside {lo}..{hi}", c.1, c.2);
    }
    assert!(count.get("chert").is_some_and(|c| c.0 > 0));
}

#[test]
fn caves_exist_and_stay_dry_under_water() {
    let w = world();
    let (mut open, mut lumen) = (0u64, 0u64);
    let mut buf = ColumnBuf::new(ColumnPos::new(0, 0));
    let lum = w.g.reg.block_id(Sym::new("lumen"));
    for cz in 40..48 { for cx in -48..-40 {
        w.g.fill(ColumnPos::new(cx, cz), &mut buf);
        for i in 0..1024 {
            let (gy, wy) = (buf.ground[i] as usize, buf.water[i] as i32);
            for y in 5..gy.saturating_sub(8) { let c = buf.cells[i | y << 10]; if c.is_air() { open += 1; } else if c.block() == lum { lumen += 1; } }
            if wy > gy as i32 { for y in gy.saturating_sub(5)..=gy { assert!(!buf.cells[i | y << 10].is_air(), "cave opened under water at column {cx},{cz}"); } }
        }
    } }
    println!("open cave cells in 64 columns: {open} ({:.2}% of the rock), lumen {lumen}", open as f64 * 100.0 / (64.0 * 1024.0 * 90.0));
    assert!(open > 20_000);
    // Grottoes and hollows are findable and really hollow.
    let marks = w.g.landmarks(0, 3000, 1500);
    for key in ["lumen_grotto", "keening_hollow"] {
        let m = marks.iter().find(|m| m.key.as_str() == key).unwrap_or_else(|| panic!("no {key} within 1500 m"));
        let air = (-4..=4).flat_map(|x| (0..6).map(move |y| (x, y))).filter(|(x, y)| !w.solid(w.get(m.at.x + x, m.at.y + y, m.at.z))).count();
        assert!(air > 10 || w.g.ground(m.at.x, m.at.z).water >= 0, "{key} at {:?} is solid", m.at);
    }
}

#[test]
fn every_tree_shape_grows() {
    let reg = &world().g.reg;
    let base = BlockPos::new(100, 70, -40);
    for shape in TreeShape::ALL {
        for crown in [1u8, 3, 6] { for seed in 0..40u64 {
            let def = TreeDef { shape: *shape, trunk: Sym::new("pine_log"), leaf: Sym::new("pine_leaves"), fruit: Sym::new("hive"), h_min: 4 + crown, h_max: 9 + crown * 2, crown, ..Default::default() };
            let t = trees::grow(reg, &def, base, seed);
            assert!(!t.trunk.is_empty(), "{shape:?} has no trunk");
            assert!(t.trunk.iter().any(|b| b.0 == base), "{shape:?} does not start at its base");
            assert!(matches!(shape, TreeShape::Dead | TreeShape::Coral) || !t.leaves.is_empty(), "{shape:?} has no leaves");
            let r = trees::reach(&def);
            for (p, _) in t.trunk.iter().chain(&t.leaves) { assert!((p.x - base.x).abs() <= r + 1 && (p.z - base.z).abs() <= r + 1 && p.y >= base.y && p.y < base.y + 64, "{shape:?} crown {crown} reaches {:?}, allowed {r}", (p.x - base.x, p.y - base.y, p.z - base.z)); }
            let again = trees::grow(reg, &def, base, seed);
            assert!(t.trunk == again.trunk && t.leaves == again.leaves);
        } }
    }
    assert!(trees::tree_of_sapling(reg, Sym::new("pine_sapling")).is_some_and(|t| t.key.as_str() == "pine"));
}

#[test]
fn stamps_cross_borders_in_every_rotation() {
    let w = world();
    let reg = &w.g.reg;
    let def = reg.structure(Sym::new("wren_longhouse")).expect("longhouse");
    let want = def.layers.iter().flatten().flat_map(|r| r.bytes()).filter(|b| *b != b'.' && validate::palette_index(*b).is_some_and(|i| def.palette[i].as_str() != "air")).count();
    for rot in 0..4u8 {
        // Corner of four columns: each column draws only its own part and together they draw all of it, once.
        let origin = BlockPos::new(-5, 120, 27);
        let mut n = 0;
        for (cx, cz) in [(-1, 0), (0, 0), (-1, 1), (0, 1)] {
            let mut b = ColumnBuf::new(ColumnPos::new(cx, cz));
            structures::stamp(reg, def, origin, rot, &mut b, false);
            n += b.cells.iter().filter(|c| !c.is_air()).count();
        }
        assert_eq!(n, want, "rotation {rot}");
        let (fx, fz) = structures::rot_size(def, rot);
        let mut seen = std::collections::HashSet::new();
        for lz in 0..def.size.2 as i32 { for lx in 0..def.size.0 as i32 { let p = structures::rot_point(def, rot, lx, lz); assert!(p.0 >= 0 && p.0 < fx && p.1 >= 0 && p.1 < fz); assert!(seen.insert(p)); } }
    }
}

#[test]
fn wild_structures_spawn_outside_the_valley() {
    let w = world();
    let marks = w.g.landmarks(3000, -2000, 1800);
    let mut kinds: Vec<&str> = marks.iter().map(|m| m.key.as_str()).collect(); kinds.sort(); kinds.dedup();
    println!("{} finds within 1800 m of (3000, -2000): {kinds:?}", marks.len());
    assert!(marks.len() >= 20 && kinds.len() >= 4);
    for m in &marks { assert!(m.at.x.abs().max(m.at.z.abs()) >= valley::HALF + valley::BLEND); }
    // A cairn is really there.
    let c = marks.iter().find(|m| m.key.as_str() == "stranger_cairn").expect("a cairn");
    let n = (-2..=2).flat_map(|x| (-2..=2).flat_map(move |z| (-2..=3).map(move |y| (x, y, z)))).filter(|(x, y, z)| w.key(c.at.x + x, c.at.y + y, c.at.z + z) == "rubble").count();
    assert!(n >= 10, "cairn at {:?} has {n} rubble", c.at);
    assert!(w.g.landmarks(0, 0, 250).iter().all(|m| m.key.as_str() != "stranger_cairn"));
}

#[test]
fn features_are_the_same_in_any_order() {
    let g = &world().g;
    let hash = |cx: i32, cz: i32| { let mut b = ColumnBuf::new(ColumnPos::new(cx, cz)); g.fill(ColumnPos::new(cx, cz), &mut b); b.hash() };
    let cols = [(-1, -3), (0, -3), (-5, 1), (0, 4), (3, 1), (40, -37), (-45, 44)];
    let a: Vec<u64> = cols.iter().map(|c| hash(c.0, c.1)).collect();
    let b: Vec<u64> = std::thread::scope(|s| cols.iter().rev().map(|c| s.spawn(move || hash(c.0, c.1))).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect());
    assert_eq!(a, b.into_iter().rev().collect::<Vec<_>>());
}

#[test]
fn no_liquid_stands_against_cave_air() {
    let w = world();
    let (mut wet, mut bad) = (0u32, Vec::new());
    for (x0, z0) in [(-1536, 1280), (2048, 640), (640, -2560)] {
        for z in z0..z0 + 192 { for x in x0..x0 + 192 {
            let gy = w.g.ground(x, z).y;
            for y in 5..gy - 8 {
                if !w.fluid(w.get(x, y, z)) { continue; }
                wet += 1;
                for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, -1, 0)] { if w.get(x + dx, y + dy, z + dz).is_air() && bad.len() < 5 { bad.push((x, y, z, w.key(x, y, z))); } }
            }
        } }
    }
    println!("underground liquid cells checked: {wet}");
    assert!(wet > 500, "too little cave liquid to judge: {wet}");
    assert!(bad.is_empty(), "liquid beside air: {bad:?}");
}

#[test]
fn stamped_blocks_face_the_right_way() {
    let w = world();
    let cell = |p: BlockPos| { let c = w.col(p.x >> 5, p.z >> 5)[(p.x & 31) as usize | ((p.z & 31) as usize) << 5 | (p.y as usize) << 10]; let d = w.g.reg.block(c.block()); (if d.role == BlockRole::Door { "door" } else { d.key.as_str() }, c.level() & 3) };
    // Sides: 0 +X, 1 -X, 2 +Z, 3 -Z. The door leaf sits on the side of the `_door` spot, which is outside.
    for (k, side) in [("home_venn", 0), ("home_karsh", 0), ("home_dell", 0), ("home_orrel", 1), ("home_ilka", 1), ("home_fennick", 2), ("shrine", 2), ("hut", 2), ("forge", 3), ("bakery", 3)] {
        let out = place(&format!("{k}_door"));
        let d = [(1, 0), (-1, 0), (0, 1), (0, -1)][side as usize];
        let door = out.offset(-d.0, 0, -d.1);
        if k == "forge" { continue; }
        assert_eq!(cell(door), ("door", side), "{k} door at {door:?}");
    }
    // Every ladder in the village hangs on a solid block.
    let mut ladders = 0;
    for z in -125..-45 { for x in -45..30 { for y in 94..118 {
        let (key, side) = cell(BlockPos::new(x, y, z));
        if key != "ladder" { continue; }
        ladders += 1;
        let d = [(1, 0), (-1, 0), (0, 1), (0, -1)][side as usize];
        assert!(w.solid(w.get(x + d.0, y, z + d.1)), "ladder at {x},{y},{z} faces {side} into {}", w.key(x + d.0, y, z + d.1));
    } } }
    assert!(ladders >= 20, "{ladders} ladders");
}

/// What a distant tile says about its trees is what the column then holds: same trunks, same tops, and nothing else grows there.
#[test]
fn tiles_show_the_trees_that_will_stand_there() {
    let w = world();
    let trunk = sym!("trunk"); let leaf = sym!("leaf");
    let (mut seen, mut off) = (0, 0);
    for (cx, cz) in [(0, 0), (-3, -3), (-5, 1), (4, 6), (20, -31), (-40, 12), (61, 58), (-25, -47)] {
        let t = w.g.lod_tile(ColumnPos::new(cx, cz));
        assert_eq!(t.trees, w.g.lod_tile(ColumnPos::new(cx, cz)).trees);
        for tr in &t.trees {
            let (x, z) = (cx * 32 + tr.x as i32, cz * 32 + tr.z as i32);
            seen += 1;
            // (paths, streams of a village or a neighbour's crown may take a trunk block; a tree with none of its trunk is a ghost)
            let has = (0..4).any(|d| w.get(x, tr.y as i32 + d, z) == tr.trunk);
            let top = (0..64).rev().find(|d| { let b = w.get(x, tr.y as i32 + d, z); b == tr.trunk || b == tr.leaf || w.g.reg.block(b).tags.contains(&leaf) }).unwrap_or(0);
            if !has || (top + 1 - tr.height as i32).abs() > 4 { off += 1; println!("tree at {x},{z} y {}: trunk {has}, top {top} against {}", tr.y, tr.height); }
        }
    }
    println!("{seen} trees, {off} unlike their tile");
    assert!(seen > 60 && off * 25 <= seen);
    let _ = trunk;
}

/// Round story places and arenas whole trees stay away: every trunk that is left carries leaves.
#[test]
fn no_bare_poles_round_story_places() {
    let w = world();
    let (trunk, leaf) = (sym!("trunk"), sym!("leaf"));
    let is = |x: i32, y: i32, z: i32, t: Sym| w.g.reg.block(w.get(x, y, z)).tags.contains(&t);
    for key in ["arena_barrowlord", "leaf_heat", "leaf_sound", "arena_echo"] {
        let c = w.g.story_place(Sym::new(key)).unwrap_or_else(|| panic!("{key}"));
        let def = w.g.reg.structure(Sym::new(key)).unwrap();
        let r = def.size.0.max(def.size.2) as i32 / 2;
        let (mut poles, mut trees) = (0, 0);
        for dz in -r - 24..=r + 24 { for dx in -r - 24..=r + 24 {
            if dx.abs().max(dz.abs()) <= r + 1 { continue; }
            let (x, z) = (c.x + dx, c.z + dz);
            let Some(y) = (c.y - 12..c.y + 40).rev().find(|y| is(x, *y, z, trunk)) else { continue };
            if !is(x, y - 1, z, trunk) { continue; }
            trees += 1;
            if dx.abs().max(dz.abs()) < r + 13 { poles += 1; }
            if !(is(x, y + 1, z, leaf) || is(x + 1, y, z, leaf) || is(x - 1, y, z, leaf) || is(x, y, z + 1, leaf)) { poles += 1; }
        } }
        println!("{key}: {trees} trunks beyond the clearing, {poles} bare or inside it");
        assert!(poles <= trees / 40 + 1, "{key}: {poles} of {trees}");
    }
}
