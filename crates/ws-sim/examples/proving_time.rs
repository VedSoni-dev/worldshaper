//! Where the time of a trial goes. scripts/cargo-lock.sh run --release -p ws-sim --example proving_time
use std::{sync::Arc, time::Instant};
use ws_sim::proving::{arena::Lab, checks, draft, Ground};
fn main() {
    let mut reg = ws_content::content().registry.clone(); reg.rebuild(&[]); let reg = Arc::new(reg);
    let ms = |t: Instant| t.elapsed().as_secs_f32() * 1000.0;
    let words = ["a tiny angry sheep that explodes when touched", "a block that floats and sings at night", "sword made of ice that freezes enemies", "a glowing blue mushroom", "a hat that lets you fly", "a fireball", "a small stone house with a red roof"];
    for _ in 0..2 { for w in words {
        let t = Instant::now(); let d = draft(w, &reg).unwrap(); let a = ms(t);
        let t = Instant::now(); let p = ws_create::promise::read(w, d.main.thing().kind, &reg).promises; let b = ms(t);
        let t = Instant::now(); let mut lab = Lab::new(&reg, &[]); let c = ms(t);
        let t = Instant::now(); let e = ws_create::repair::eager(&d.main); lab.register(&e); let r = ms(t);
        let n = checks::Needs::of(&e, &p); let before = lab.w.tick;
        let t = Instant::now(); let _ = checks::tour(&mut lab, &e, &n); let to = ms(t); let ticks = lab.w.tick - before;
        let t = Instant::now(); let _ = checks::wild(&reg, &[], std::slice::from_ref(&d.main), 500); let wi = ms(t);
        let mut g = Ground::new(reg.clone(), vec![]); let _ = g.gate_words(1, "a stone", None); let t = Instant::now(); let o = g.gate_words(1, w, None).unwrap(); let all = ms(t);
        println!("draft {a:5.1}  read {b:4.1}  lab {c:5.1}  register {r:4.1}  tour {to:5.1} ({ticks} ticks)  wild {wi:5.1}  gate {all:6.1} ({} trials)   {w}", o.main.trials);
    } }
    // the slowest parts of a tick in the pocket
    let mut lab = Lab::new(&reg, &[]); lab.dress_stage(); lab.w.set_profile(true); let mut sum: std::collections::BTreeMap<&str, u32> = Default::default();
    let t = Instant::now(); for _ in 0..500 { lab.tick(); for (n, us) in lab.w.phase_times() { *sum.entry(n).or_default() += us; } } println!("500 ticks {:.1} ms: {sum:?}", ms(t));
}
