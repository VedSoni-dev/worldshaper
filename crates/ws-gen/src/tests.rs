use crate::*;
use std::sync::Arc;

fn world(f: impl FnOnce(&mut WorldSettings)) -> Generator {
    let mut s = WorldSettings { classic_valley: false, ..Default::default() };
    f(&mut s);
    Generator::new(&s, Arc::new(fixture::registry()))
}
fn terrain_only(g: &Generator, x: i32, z: i32) -> ColumnBuf { let mut b = ColumnBuf::new(ColumnPos::new(x, z)); terrain::fill(g, &mut b); b }
const SPOTS: [(i32, i32); 8] = [(0, 0), (-1, -1), (7, -12), (40, 33), (-90, 14), (300, -260), (-2000, 1500), (30000, -30000)];

#[test]
fn ground_and_lod_match_the_column() {
    for style in TerrainStyle::ALL {
        let g = world(|s| s.terrain = *style);
        for (cx, cz) in SPOTS {
            let b = terrain_only(&g, cx, cz);
            let (ox, oz) = b.origin();
            let t = g.lod_tile(b.pos);
            for lz in 0..32 { for lx in 0..32 {
                let i = lx | lz << 5;
                let gr = g.ground(ox + lx as i32, oz + lz as i32);
                assert_eq!(gr.y, b.ground[i] as i32, "{style:?} ground");
                assert_eq!(gr.water, b.water[i] as i32, "{style:?} water");
                assert_eq!(gr.biome, b.biomes[i]);
                assert_eq!(b.local(lx, gr.y as usize, lz).block(), gr.top, "{style:?} top block at {lx},{lz}");
                if gr.water > gr.y { let w = b.local(lx, gr.water as usize, lz).block(); assert!(w == g.ids.water || w == g.ids.ice); assert!(b.local(lx, gr.water as usize + 1, lz).block() != g.ids.water); }
                if lx % 2 == 0 && lz % 2 == 0 {
                    let k = lx / 2 | (lz / 2) << 4;
                    let real = if gr.water > gr.y { gr.water } else { gr.y };
                    assert!((t.height[k] as i32 - real).abs() <= 2, "{style:?} lod {} vs {}", t.height[k], real);
                    assert_eq!(t.water[k >> 5] >> (k & 31) & 1 == 1, gr.water > gr.y);
                }
            } }
        }
    }
}

#[test]
fn water_never_hangs_beside_air() {
    for style in TerrainStyle::ALL {
        let g = world(|s| s.terrain = *style);
        for (cx, cz) in SPOTS {
            let b = terrain_only(&g, cx, cz);
            for y in 1..255usize { for lz in 1..31usize { for lx in 1..31usize {
                if b.local(lx, y, lz).block() != g.ids.water { continue; }
                for (nx, nz) in [(lx - 1, lz), (lx + 1, lz), (lx, lz - 1), (lx, lz + 1)] { assert!(!b.local(nx, y, nz).is_air(), "{style:?} column {cx},{cz}: water at {lx},{y},{lz} beside air"); }
                assert!(!b.local(lx, y - 1, lz).is_air(), "{style:?}: water over air at {lx},{y},{lz}");
            } } }
        }
    }
}

#[test]
fn every_option_generates() {
    for style in TerrainStyle::ALL { for mix in BiomeMix::ALL { for size in WorldSize::ALL { for sea in [16u8, 96, 176] {
        let g = world(|s| { s.terrain = *style; s.biomes = *mix; s.size = *size; s.sea_level = sea; s.single_biome = 3; s.seed = 99; });
        let b = terrain_only(&g, 3, -2);
        assert!(b.ground.iter().all(|y| (1..=250).contains(y)));
        let far = size.half_extent().min(200_000);
        let edge = g.ground(far, far);
        if *size != WorldSize::Infinite { assert!(edge.water > edge.y || *style == TerrainStyle::Floating, "{size:?} must end in sea"); }
        if *mix == BiomeMix::Single { assert!(b.biomes.iter().all(|x| *x == 3)); }
        let (p, _) = g.spawn();
        let at = g.ground(p.x, p.z);
        assert_eq!(at.y + 1, p.y); assert!(at.water < 0, "{style:?} {size:?} {sea}: spawn in water");
    } } } }
}

#[test]
fn same_on_every_thread_and_seed_matters() {
    let g = Arc::new(world(|_| {}));
    let mut a = ColumnBuf::new(ColumnPos::new(5, 9)); g.fill(a.pos, &mut a);
    let h = a.hash();
    let g2 = g.clone();
    let other = std::thread::spawn(move || { let mut b = ColumnBuf::new(ColumnPos::new(0, 0)); g2.fill(ColumnPos::new(-3, 4), &mut b); g2.fill(ColumnPos::new(5, 9), &mut b); b.hash() }).join().unwrap();
    assert_eq!(h, other);
    let g3 = world(|s| s.seed = 12345);
    let mut c = ColumnBuf::new(ColumnPos::new(5, 9)); g3.fill(c.pos, &mut c);
    assert_ne!(h, c.hash());
}

#[test]
fn terrain_is_fast() {
    let g = world(|_| {});
    let mut b = ColumnBuf::new(ColumnPos::new(0, 0));
    let t = std::time::Instant::now();
    let n = 200;
    for i in 0..n { b.reset(ColumnPos::new(i * 7 - 300, i * 3)); terrain::fill(&g, &mut b); }
    let ms = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
    let t = std::time::Instant::now();
    for i in 0..n { std::hint::black_box(g.lod_tile(ColumnPos::new(i * 7 - 300, i * 3))); }
    let lod = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
    println!("terrain pass {ms:.3} ms per column, lod tile {lod:.3} ms");
    if !cfg!(debug_assertions) { assert!(ms < 3.0, "terrain pass took {ms} ms"); assert!(lod < 1.0); }
}
