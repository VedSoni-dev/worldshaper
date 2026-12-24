//! Tests of the Proving Ground: the gate on real sentences, the hooks inside a real `World`, determinism, budgets.
use super::*;

fn reg() -> Arc<Registry> { let mut r = ws_content::content().registry.clone(); r.rebuild(&[]); Arc::new(r) }

#[test] fn sample_proofs() {
    let reg = reg(); let mut g = Ground::new(reg.clone(), vec![]);
    for words in ["a tiny angry sheep that explodes when touched", "a block that floats and sings at night", "sword made of ice that freezes enemies", "a small stone house with a red roof and a chimney", "a hat that lets you fly", "a bolt of lightning", "a glowing blue mushroom"] {
        let o = g.gate_words(1, words, None).expect("draft");
        let (k0, k1, n) = o.main.kept();
        println!("\"{words}\" -> {} [{:.1} ms, {} trials] kept {k0}->{k1} of {n}", o.main.creation.name(), o.ms, o.main.trials);
        for r in &o.main.rows { println!("    {:?} {:<40} {:?} -> {:?}", r.promise.src, r.promise.text, r.first, r.verdict); }
        for n in &o.main.repairs { println!("    mended: {n}"); }
    }
}
