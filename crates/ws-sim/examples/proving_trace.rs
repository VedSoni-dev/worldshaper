//! What happens to one described creature in the pocket world, step by step.
//!   scripts/cargo-lock.sh run --release -p ws-sim --example proving_trace -- "a mouse that steals food"
use std::sync::Arc;
use ws_sim::proving::{arena::Lab, checks, draft};
use ws_types::*;
fn main() {
    let mut reg = ws_content::content().registry.clone(); reg.rebuild(&[]); let reg = Arc::new(reg);
    for words in std::env::args().skip(1) {
        let d = draft(&words, &reg).expect("draft"); let c = d.main;
        println!("\"{words}\" -> {} {:?}", c.name(), ws_create::make::props(&c));
        for r in ws_create::make::rules(&c) { println!("  rule {r:?}"); }
        let promises = ws_create::promise::read(&words, c.thing().kind, &reg).promises;
        let mut lab = Lab::new(&reg, &[]);
        let e = ws_create::repair::eager(&c); lab.register(&e);
        if let Creation::Species(s) = &c {
            lab.dress_stage(); lab.place_creature(s.key, 1); lab.park();
            for i in 0..160 { lab.tick(); if i % 10 == 0 { if let Some(e) = lab.sub() { println!("  {i:4} at {:.1} {:.1} {:.1} goal {:?} -> {:?} state {:?} anim {:?} hp {}/{} flags {} speed% {}", e.pos.x, e.pos.y, e.pos.z, e.goal, e.target, e.brain.state, e.anim, e.hp, e.hp_max, e.flags, e.speed_pct); } else { println!("  {i:4} gone"); } } }
        }
        let mut lab = Lab::new(&reg, &[]); lab.register(&e); let needs = checks::Needs::of(&e, &promises);
        let f = checks::tour(&mut lab, &e, &needs); { let s = lab.w.rules.stats(); println!("  denied rule {} region {} global {}", s.denied_rule, s.denied_region, s.denied_global); } println!("  {f:?}\n  needs {needs:?}\n  said {:?}", lab.denied);
        if std::env::var("WILD").is_ok() { println!("  wild {:?}\n  base {:?}", checks::wild(&reg, &[], std::slice::from_ref(&e), 500), checks::wild(&reg, &[], &[], 500)); }
        let mut last = String::new(); for o in &lab.log { let s = format!("{:?} {:?}", o.ctx.stim, o.seen); if s != last { println!("  {:4} {s} {:?} {:?}", o.t, o.ctx.phase, o.ctx.weather); last = s; } }
    }
}
