//! Prints the promise list the game reads out of a sentence, and which of them the built-in draft keeps before
//! any world is involved. Run: scripts/cargo-lock.sh run --release -p ws-create --example promises ["a sentence"]
use ws_create::{promise::{self, Verdict}, *};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut reg = ws_content::content().registry.clone();
    make::seed_registry(&mut reg, lexicon::lexicon());
    let list: Vec<String> = if args.is_empty() { ["a tiny angry sheep that explodes when touched", "a block that floats and sings at night", "sword made of ice that freezes enemies", "a friendly giant frog with wings", "a small stone house with a red roof and a chimney", "a hat that lets you fly", "wolf that fears fire and howls at the moon", "a bee that makes it rain", "a glowing blue mushroom", "a train made of whales that carries me between two bells, and a law that bells ring at dawn"].iter().map(|s| s.to_string()).collect() } else { args };
    for words in list {
        println!("\"{words}\"");
        for piece in promise::pieces(&words) {
            if let Some(l) = piece.strip_prefix("law:") { println!("  law: {l} -> {}", truth_to_law(l, &reg).map(|l| l.name).unwrap_or_else(|| "(no law)".into())); continue; }
            let Ok(m) = describe(&piece, &reg) else { println!("  ?? {piece}"); continue };
            let r = promise::read(&piece, m.creation.thing().kind, &reg);
            println!("  {} [{}]", m.creation.name(), m.creation.thing().kind.label());
            for p in &r.promises { let v = match promise::holds(&p.check, &m.creation, &reg) { Some(Verdict::Kept) => "kept".to_string(), Some(Verdict::Broken(w)) => format!("BROKEN: {w}"), Some(Verdict::Untested) => "untested".into(), None => "needs the pocket world".into() }; println!("    - {:<44} {v}    {:?}", p.text, p.check); }
            if !r.unknown.is_empty() { println!("    not understood: {}", r.unknown.join(", ")); }
        }
    }
}
