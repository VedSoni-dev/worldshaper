//! The list of extra passes. This file belongs to the entities/particles/icons/forming/ui agent: construct your passes here.
//! Order matters only within a stage: passes draw in the order they are returned.
use crate::{gpu::Gpu, hooks::{Pass, Shared}};

pub(crate) fn install(_gpu: &Gpu, _shared: &Shared) -> Vec<Box<dyn Pass>> {
    Vec::new()
}
