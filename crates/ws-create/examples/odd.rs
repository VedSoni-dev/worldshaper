//! One line per prompt of a file: what the describer hears and makes. For odd inputs.
//!   scripts/cargo-lock.sh run --release -p ws-create --example odd -- crates/ws-sim/examples/proving_odd.txt
fn main() {
    let reg = { let mut r = ws_content::content().registry.clone(); r.rebuild(&[]); r };
    for words in std::fs::read_to_string(std::env::args().nth(1).expect("file")).unwrap().lines().filter(|l| !l.is_empty()) {
        match ws_create::describe(words, &reg) { Ok(m) => { let lost: Vec<&str> = m.words.iter().filter(|w| !w.1).map(|w| w.0.as_str()).collect();
            let said: Vec<&String> = m.notes.iter().filter(|n| ["I read", "belong", "keep it kind", "could not make sense", "Just \"", "Real people", "joke", "did not understand"].iter().any(|k| n.contains(k)) && !n.starts_with("I did not")).collect();
            println!("{words} => {} [{}]{}{}", m.creation.name(), m.creation.thing().kind.label(), if lost.is_empty() { String::new() } else { format!(" lost: {}", lost.join(",")) }, said.first().map(|s| format!(" // {s}")).unwrap_or_default()) }
            Err(e) => println!("{words} => !! {e}") }
    }
}
