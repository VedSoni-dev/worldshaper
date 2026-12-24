//! Greedy meshing on worker threads. Format is agreed with ws-render: see docs/design/renderer.md.
use crate::{LightSection, Section}; use std::sync::Arc; use ws_types::*;
/// Section plus its 26 neighbours (index (dx+1) + (dz+1)*3 + (dy+1)*9), None = not loaded.
pub struct MeshInput { pub pos: SectionPos, pub version: u32, pub sections: [Option<Arc<Section>>; 27], pub light: [Option<Arc<LightSection>>; 27], /** Small detail geometry; only near the camera. */ pub detail: bool }
/// 12 bytes, pulled by the vertex shader. Bit layout is documented on `Quad::pack`.
#[repr(C)] #[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)] pub struct Quad(pub [u32; 3]);
#[derive(Default)] pub struct MeshOutput { pub pos: SectionPos, pub version: u32, /** grouped by face, ranges below */ pub opaque: Vec<Quad>, pub face_start: [u32; 7], pub cutout: Vec<Quad>, pub water: Vec<Quad>, pub translucent: Vec<Quad>, /** bit pairs: which of the 6 faces see each other through this section, for occlusion culling */ pub connectivity: u16 }
#[derive(Default)] pub struct MeshScratch {}
pub fn mesh_section(_i: &MeshInput, _reg: &Registry, _s: &mut MeshScratch, out: &mut MeshOutput) { out.pos = _i.pos; out.version = _i.version; }
