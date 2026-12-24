//! The wild valley over many days: how many of each plant there are, whether any plant rule tires or runs away.
//! Long, so ignored by default:
//!   VALLEY_DAYS=100 scripts/cargo-lock.sh test --release -p ws-sim --test valley -- --ignored --nocapture
//! Writes one line per day to target/valley_<label>.csv (VALLEY_LABEL, default "run"); docs/build/valley_curves.py draws it.
//! VALLEY_PATCH="key:rule:chance:cap:regen,..." tries other numbers on shipped rules without touching the files.
//! OWNER: machines / plants content agent.
use std::{fmt::Write as _, sync::Arc};
use ws_sim::World;
use ws_types::*;

fn uid(key: Sym, j: usize) -> u64 { rng::hash2(rng::hash2(1, key.stable_hash()), j as u64) }

#[test]
#[ignore]
fn valley_census_over_days() {
    let days: u64 = std::env::var("VALLEY_DAYS").ok().and_then(|s| s.parse().ok()).unwrap_or(10);
    let label = std::env::var("VALLEY_LABEL").unwrap_or_else(|_| "run".into());
    let s = WorldSettings { ai_enabled: false, mode: GameMode::Creative, ..Default::default() };
    let mut w = World::new(s, &PlayerProfile::default());
    if let Ok(patch) = std::env::var("VALLEY_PATCH") {
        let mut reg = (*w.reg).clone();
        for item in patch.split(',').filter(|x| !x.is_empty()) {
            let f: Vec<&str> = item.split(':').collect();
            let (key, j) = (Sym::new(f[0]), f[1].parse::<usize>().unwrap());
            let d = reg.blocks.iter_mut().find(|d| d.key == key).unwrap_or_else(|| panic!("no block {key}"));
            let r = &mut d.rules[j];
            r.chance = f[2].parse().unwrap(); r.budget.cap = f[3].parse().unwrap(); r.budget.regen = f[4].parse().unwrap();
        }
        w.reg = Arc::new(reg);
        ws_sim::rules::rebuild(&mut w);
    }
    let reg = w.reg.clone();
    // every wild thing that grows: plants, flowers, fungi, grasses that are not crops or trees
    let watch: Vec<(BlockId, Sym)> = reg.blocks.iter().enumerate().skip(1).filter(|(_, d)| {
        let t = |x: &str| d.tags.contains(&Sym::new(x));
        d.key.is_some() && (t("plant") || t("flower") || t("fungus") || t("grass")) && !t("leaf") && !t("sapling") && !t("trunk")
    }).map(|(i, d)| (BlockId(i as u16), d.key)).collect();
    let day = w.settings.ticks_per_day();
    let mut csv = String::from("day,creatures,refused_rule,refused_lane,runaways,tired");
    let census = |w: &World, b: BlockId| w.rules.0.census.get(b.0 as usize).copied().unwrap_or(0);
    let t0 = std::time::Instant::now();
    let mut rows: Vec<Vec<u32>> = Vec::new();
    let mut header_done = false;
    let mut seen: Vec<bool> = vec![false; watch.len()];
    let mut prev = (0u64, 0u64);
    for d in 0..=days {
        if d > 0 { for _ in 0..day { while !w.ready() { w.pump_sync(); } w.advance(&[]); w.render.clear(); } }
        let row: Vec<u32> = watch.iter().map(|x| census(&w, x.0)).collect();
        for (k, v) in row.iter().enumerate() { seen[k] |= *v > 0; }
        let st = *w.rules.stats();
        let mut tired = Vec::new();
        for def in reg.blocks.iter().skip(1) { for j in 0..def.rules.len() { if let Some(b) = w.rules.0.bucket(uid(def.key, j)) && (b.fatigue >= 3 || b.runaway) { tired.push(format!("{}#{j}{}", def.key, if b.runaway { "!" } else { "" })); } } }
        rows.push(row);
        if !header_done { header_done = true; }
        let _ = write!(csv, "\n{d},{},{},{},{},{}", ws_sim::spawn::creature_total(&w), st.denied_rule - prev.0, st.denied_region - prev.1, st.runaways, tired.join(" "));
        prev = (st.denied_rule, st.denied_region);
        if d % 5 == 0 || d == days { println!("day {d:3}: {:.0} s; creatures {}; runaways {}; tired {}", t0.elapsed().as_secs_f32(), ws_sim::spawn::creature_total(&w), st.runaways, tired.join(" ")); }
    }
    // second table: the census, only the kinds that ever appeared
    let keep: Vec<usize> = (0..watch.len()).filter(|k| seen[*k]).collect();
    let mut out = String::from("day"); for k in &keep { let _ = write!(out, ",{}", watch[*k].1); }
    for (d, row) in rows.iter().enumerate() { let _ = write!(out, "\n{d}"); for k in &keep { let _ = write!(out, ",{}", row[*k]); } }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    std::fs::write(dir.join(format!("valley_{label}.csv")), out).unwrap();
    std::fs::write(dir.join(format!("valley_{label}_rules.csv")), csv).unwrap();
    println!("wrote target/valley_{label}.csv ({} kinds) and target/valley_{label}_rules.csv", keep.len());
}
