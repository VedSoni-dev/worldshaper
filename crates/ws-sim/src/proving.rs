//! The Proving Ground (docs/PEAK.md 5). Notes: docs/build/proving.md.
use crate::world::World;
use glam::Vec3;
use std::sync::Arc;
use ws_types::*;
use ws_voxel::Column;

/// Ground top of the pocket world.
pub const GROUND: i32 = 63;

pub(crate) fn pocket_settings() -> WorldSettings {
    WorldSettings { seed: 0x9E0F, classic_valley: false, terrain: TerrainStyle::Flat, mode: GameMode::Survival, creature_pct: 0, villager_count: 0, director: DirectorKind::Silent, ai_enabled: false, powers: Powers::Given, seasons: false, weather: WeatherMode::Off,
        rules: RuleToggles { laws_enabled: false, disasters: false, magicians: false, hunger: false, ..Default::default() }, ..Default::default() }
}

/// A flat meadow `r` columns around the origin.
pub(crate) fn pocket(reg: &Arc<Registry>, r: i32) -> World {
    let mut w = World::fresh(pocket_settings(), &PlayerProfile::default());
    w.reg = Arc::new(Registry::clone(reg));
    let reg = w.reg.clone();
    let (stone, turf) = (Cell::new(reg.block_id(sym!("stone"))), Cell::new(reg.block_id(sym!("meadow_turf"))));
    let bi = reg.biome_ix.get(&sym!("home_valley")).copied().unwrap_or(0) as u8;
    for cz in -r..=r { for cx in -r..=r {
        let mut col = Column::from_fn(ColumnPos::new(cx, cz), |_, y, _| if y < GROUND { stone } else if y == GROUND { turf } else { Cell::AIR });
        col.biomes = Arc::new([bi; 1024]);
        w.provide(col);
    } }
    w.player.pos = Vec3::new(0.5, GROUND as f32 + 1.0, 0.5); w.player.prev = w.player.pos; w.player.spawn = w.player.pos; w.player.populated = true;
    crate::ops::refresh_laws(&mut w, true);
    w.render.clear();
    w
}

#[cfg(test)]
mod probe {
    use super::*;
    #[test] fn pocket_cost() {
        let reg = Arc::new(ws_content::content().registry.clone());
        for r in [0, 1, 2] {
            let t = std::time::Instant::now();
            let mut w = pocket(&reg, r);
            let built = t.elapsed();
            let t = std::time::Instant::now();
            w.step(&[]);
            let first = t.elapsed();
            for k in ["woolback", "wolf", "fenhen", "longear"] { for i in 0..3 { crate::spawn::spawn_creature(&mut w, Sym::new(k), Vec3::new(4.5 + i as f32 * 3.0, GROUND as f32 + 1.0, 6.5)); } }
            let t = std::time::Instant::now();
            for _ in 0..1000 { w.step(&[]); w.render.clear(); }
            let run = t.elapsed();
            let alive = w.ents.list.iter().filter(|e| e.alive).count();
            println!("r={r}: build {:.2} ms, first tick {:.2} ms, 1000 ticks {:.2} ms ({} ents, light {:?})", built.as_secs_f64() * 1e3, first.as_secs_f64() * 1e3, run.as_secs_f64() * 1e3, alive, w.light_at(BlockPos::new(0, GROUND + 1, 0)));
        }
    }
}
