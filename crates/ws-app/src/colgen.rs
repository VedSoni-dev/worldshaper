//! Building a column: generate from the seed, then lay saved (edited) sections over it.
//! Pure with respect to worker timing, so it may run on any thread in any order.
use parking_lot::RwLock;
use rustc_hash::FxHashMap;
use std::sync::Arc;
use ws_gen::Generator;
use ws_save::Store;
use ws_types::*;
use ws_voxel::{Column, Section};

/// Edited sections that left the sim but are not yet accepted by the save thread (read-your-writes).
pub type Overlay = Arc<RwLock<FxHashMap<SectionPos, Arc<Section>>>>;

pub struct ColumnSource { pub generator: Arc<Generator>, pub store: Option<Arc<Store>>, pub overlay: Overlay }

impl ColumnSource {
    pub fn build(&self, pos: ColumnPos, reg: &Registry) -> Column {
        let mut col = self.generator.column(pos);
        let mut changed = false;
        let stored = self.store.as_ref().is_some_and(|s| s.has_column(pos));
        let overlay = self.overlay.read();
        if stored || !overlay.is_empty() {
            for y in 0..COLUMN_SECTIONS {
                let sp = pos.section(y);
                let saved = overlay.get(&sp).cloned().or_else(|| if stored { self.store.as_ref().and_then(|s| s.section(sp)) } else { None });
                if let Some(sec) = saved { col.sections[y as usize] = sec; changed = true; }
            }
        }
        drop(overlay);
        if changed { col.recompute_height(); col.light_alone(reg); }
        col
    }
}
