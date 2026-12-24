//! Content checks for the echo library. The lives themselves run in the real World (ws-sim example `echo_lives`).
use super::defs::*;

#[test]
fn content_holds_the_craft_rules() {
    let lib = library();
    assert!(lib.errors.is_empty(), "{:#?}", lib.errors);
    assert!(lib.steps.len() >= 45, "steps {}", lib.steps.len());
    assert!(lib.blooms.len() >= 70, "blooms {}", lib.blooms.len());
    for b in &lib.blooms { assert!(b.outs.len() >= 3 && b.outs.iter().any(|o| o.kind == OutKind::Kind), "{}", b.id); }
}
