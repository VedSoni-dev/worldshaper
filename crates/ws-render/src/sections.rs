//! Section meshes on the GPU, visibility and draw lists.
use ws_types::SectionPos;
pub struct Sections {}
impl Sections {
    pub fn is_visible(&self, _p: SectionPos) -> bool { true }
}
