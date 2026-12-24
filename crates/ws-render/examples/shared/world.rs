//! The Classic valley for the examples: columns from ws-gen, every section meshed with its neighbours, distant tiles all round.
use rustc_hash::FxHashMap;
use std::sync::Arc;
use std::time::Instant;
use ws_gen::Generator;
use ws_types::*;
use ws_voxel::{mesh_section, Column, LodTile, MeshInput, MeshOutput, MeshScratch};

#[allow(dead_code)]
pub struct World { pub reg: Arc<Registry>, pub generator: Generator, pub spawn: BlockPos, pub centre: ColumnPos, pub meshes: Vec<MeshOutput>, pub tiles: Vec<LodTile> }
/// The full-detail columns of a world, for finding a place to stand in them.
#[allow(dead_code)]
pub struct Cols(pub FxHashMap<ColumnPos, Column>);

#[allow(dead_code)]
impl Cols {
    pub fn cell(&self, p: BlockPos) -> Cell { self.0.get(&p.column()).map(|c| c.get(p)).unwrap_or(Cell::AIR) }
    pub fn biome(&self, x: i32, z: i32) -> u8 { self.0.get(&ColumnPos::new(x >> 5, z >> 5)).map(|c| c.biomes[((x & 31) | (z & 31) << 5) as usize]).unwrap_or(0) }
}

/// `radius` columns of full detail around the village, tiles out to 16 columns.
pub fn build(radius: i32) -> World {
    let reg = Arc::new(ws_content::content().registry.clone());
    build_in(&WorldSettings::default(), reg, radius, 16)
}

/// Any world: `radius` columns of full detail around its spawn (the Classic valley: around the village), tiles out to `far` columns.
#[allow(dead_code)]
pub fn build_in(settings: &WorldSettings, reg: Arc<Registry>, radius: i32, far: i32) -> World {
    let generator = Generator::new(settings, reg.clone());
    let (spawn, _) = generator.spawn();
    let centre = if settings.classic_valley { ColumnPos::new(spawn.x >> 5, (spawn.z - 48) >> 5) } else { ColumnPos::new(spawn.x >> 5, spawn.z >> 5) };
    build_at(generator, reg, spawn, centre, radius, far).0
}

/// Full detail around any column of a world.
#[allow(dead_code)]
pub fn build_at(generator: Generator, reg: Arc<Registry>, spawn: BlockPos, centre: ColumnPos, radius: i32, far: i32) -> (World, Cols) {
    let t0 = Instant::now();
    let mut wanted = Vec::new();
    for dz in -radius..=radius { for dx in -radius..=radius { wanted.push(ColumnPos::new(centre.x + dx, centre.z + dz)); } }
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 10);
    let chunk = wanted.len().div_ceil(threads);
    let cols: Vec<Column> = std::thread::scope(|sc| {
        let hs: Vec<_> = wanted.chunks(chunk).map(|part| { let g = &generator; sc.spawn(move || part.iter().map(|p| g.column(*p)).collect::<Vec<_>>()) }).collect();
        hs.into_iter().flat_map(|h| h.join().expect("gen thread")).collect()
    });
    let gen_ms = t0.elapsed().as_secs_f32() * 1000.0;
    let map: FxHashMap<ColumnPos, &Column> = cols.iter().map(|c| (c.pos, c)).collect();
    let t1 = Instant::now();
    let meshes: Vec<MeshOutput> = std::thread::scope(|sc| {
        let hs: Vec<_> = cols.chunks(chunk).map(|part| { let (map, reg) = (&map, &reg); sc.spawn(move || {
            let mut scratch = MeshScratch::default();
            let mut outs = Vec::new();
            for col in part { for sy in 0..8i32 {
                let mut input = MeshInput { pos: col.pos.section(sy), version: 1, sections: std::array::from_fn(|_| None), light: std::array::from_fn(|_| None), detail: true };
                for dy in -1..=1i32 { for dz in -1..=1i32 { for dx in -1..=1i32 {
                    let y = sy + dy;
                    if !(0..8).contains(&y) { continue; }
                    if let Some(c) = map.get(&ColumnPos::new(col.pos.x + dx, col.pos.z + dz)) {
                        let k = ((dx + 1) + (dz + 1) * 3 + (dy + 1) * 9) as usize;
                        input.sections[k] = Some(c.sections[y as usize].clone());
                        input.light[k] = Some(c.light[y as usize].clone());
                    }
                } } }
                let mut out = MeshOutput::default();
                mesh_section(&input, reg, &mut scratch, &mut out);
                outs.push(out);
            } }
            outs
        }) }).collect();
        hs.into_iter().flat_map(|h| h.join().expect("mesh thread")).collect()
    });
    let mesh_ms = t1.elapsed().as_secs_f32() * 1000.0;
    let quads: usize = meshes.iter().map(|m| m.quad_count()).sum();
    println!("{} columns in {:.0} ms, {} sections meshed in {:.0} ms, {} quads ({:.1} MB)", cols.len(), gen_ms, meshes.len(), mesh_ms, quads, quads as f32 * 12.0 / 1048576.0);
    let t2 = Instant::now();
    let mut tiles = Vec::new();
    for dz in -far..=far { for dx in -far..=far { tiles.push(generator.lod_tile(ColumnPos::new(centre.x + dx, centre.z + dz))); } }
    println!("{} LOD tiles in {:.0} ms", tiles.len(), t2.elapsed().as_secs_f32() * 1000.0);
    drop(map);
    (World { reg, generator, spawn, centre, meshes, tiles }, Cols(cols.into_iter().map(|c| (c.pos, c)).collect()))
}
