//! What one call into wgpu costs in heap allocations, to see where the frame's go. `cargo run --release -p ws-render --example alloc_costs`
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
struct A; static N: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for A {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { N.fetch_add(1, Relaxed); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { unsafe { System.dealloc(p, l) } }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { N.fetch_add(1, Relaxed); unsafe { System.realloc(p, l, n) } }
}
#[global_allocator] static G: A = A;
fn main() {
    let inst = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let ad = pollster::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("adapter");
    let (d, q) = pollster::block_on(ad.request_device(&wgpu::DeviceDescriptor::default())).expect("device");
    let bufs: Vec<_> = (0..16).map(|_| d.create_buffer(&wgpu::BufferDescriptor { label: None, size: 65536, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::VERTEX, mapped_at_creation: false })).collect();
    let tex = d.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: 64, height: 64, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[], texture_binding_view_dimension: None });
    let v = tex.create_view(&Default::default()); let data = [1u8; 1024];
    let frame = |writes: usize, passes: usize| { let a = N.load(Relaxed); for _ in 0..200 {
        for w in 0..writes { q.write_buffer(&bufs[w % 16], 0, &data); }
        let mut e = d.create_command_encoder(&Default::default());
        for _ in 0..passes { let _ = e.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &v, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None }); }
        q.submit([e.finish()]); let _ = d.poll(wgpu::PollType::Poll);
    } (N.load(Relaxed) - a) as f64 / 200.0 };
    frame(16, 16);
    let base = frame(0, 0); println!("empty frame {base:.1}; one pass {:.1}; one write_buffer {:.1} (of 8), {:.1} (of 32)", (frame(0, 16) - base) / 16.0, (frame(8, 0) - base) / 8.0, (frame(32, 0) - base) / 32.0);
}
