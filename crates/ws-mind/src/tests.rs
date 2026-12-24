//! Checks from villagers.md that can be run without a world.
use crate::{lex::*, mock::*, model::*, MindState};
use ws_types::*;

#[test]
fn content_loads_clean() {
    let d = crate::data::data();
    assert!(d.errors.is_empty(), "{}", d.errors.join("\n"));
    assert_eq!(d.preds.len(), 20); assert_eq!(d.voices.len(), 8);
    let (_, m) = MockWorld::wrenfold();
    assert_eq!(m.people.len(), 12);
}
