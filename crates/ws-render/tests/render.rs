//! Offscreen renderer tests. They need a GPU; on a machine without one they report that and pass.
use glam::Vec3;
use ws_render::{Camera, FrameInput, Renderer};
use ws_types::*;
use ws_voxel::{CubeQuad, LodTile, MeshOutput, Quad, ALL_CONNECTED};

const W: u32 = 320;
const H: u32 = 180;

fn renderer() -> Option<Renderer> {
    // the world renderer on its own: these tests must not fail because an entity or UI pass is mid-change
    // (no motes: a speck of pollen against land the colour of the sky would count as a hole)
    match Renderer::new_without_hooks(W, H, &AppSettings { particles_pct: 0, ..AppSettings::default() }) { Ok(r) => Some(r), Err(e) => { eprintln!("no GPU, skipping: {e}"); None } }
}
fn cam(pos: Vec3, yaw: f32, pitch: f32) -> Camera { Camera { pos, yaw, pitch, fov_deg: 70.0, third_person: false } }
fn frames(r: &mut Renderer, snap: &Snapshot, c: Camera, t0: f32, n: usize) -> ws_render::FrameStats {
    let mut st = ws_render::FrameStats::default();
    for i in 0..n { st = r.frame(&FrameInput { snap, alpha: 1.0, cam: c, time: t0 + i as f32 / 60.0, dt: 1.0 / 60.0, ui: None, atlas: &[], hide_hand: true }); }
    st
}
fn px(img: &[u8], x: u32, y: u32) -> [u8; 3] { let i = ((y * W + x) * 4) as usize; [img[i], img[i + 1], img[i + 2]] }
fn dist(a: [u8; 3], b: [u8; 3]) -> i32 { (0..3).map(|i| (a[i] as i32 - b[i] as i32).abs()).sum() }

/// One opaque section made of `quads`, already grouped by face.
fn mesh(pos: SectionPos, quads: &[CubeQuad], conn: u16) -> MeshOutput {
    let mut sorted: Vec<CubeQuad> = quads.to_vec();
    sorted.sort_by_key(|q| q.face);
    let mut m = MeshOutput { pos, version: 1, connectivity: conn, ..Default::default() };
    let mut start = [0u32; 7];
    for f in 0..6 { start[f + 1] = start[f] + sorted.iter().filter(|q| q.face as usize == f).count() as u32; }
    m.face_start = start;
    m.opaque = sorted.iter().map(Quad::pack).collect();
    if !quads.is_empty() { m.aabb_min = [0; 3]; m.aabb_max = [32; 3]; }
    m
}
fn top(x: u8, y: u8, z: u8, w: u8, h: u8, material: u16) -> CubeQuad {
    CubeQuad { x, y, z, w, h, face: 2, flip: false, light: [0xF0; 4], material, aux: CubeQuad::aux_ao([3; 4], 0), flags: 0 }
}
fn day() -> Snapshot { Snapshot { sky: SkyState { time: 0.25, cloud: 0.0, ..SkyState::default() }, ..Default::default() } }

/// The WGSL decode agrees with `Quad::pack`: a top face lands where the Rust corner positions say, and nowhere else.
#[test]
fn quad_lands_where_the_packer_says() {
    let Some(mut r) = renderer() else { return };
    let reg = std::sync::Arc::new(ws_content::content().registry.clone());
    let brick = reg.block_id(Sym::new("brick")).0;
    assert!(brick != 0, "content has a brick block");
    r.registry(reg);
    let snap = day();
    // camera 30 m above the quad, looking straight down
    let c = cam(Vec3::new(16.0, 40.0, 16.0), 0.0, -1.57);
    frames(&mut r, &snap, c, 10.0, 3);
    let empty = r.capture(W, H);
    // a 6 x 4 rectangle around the point under the camera, top face of cells y = 9 (surface at y = 10)
    r.mesh(mesh(SectionPos::new(0, 0, 0), &[top(13, 9, 14, 6, 4, brick)], ALL_CONNECTED));
    r.flush_uploads();
    let st = frames(&mut r, &snap, c, 20.0, 3);
    assert_eq!(st.sections, 1);
    let img = r.capture(W, H);
    if let Some(dir) = std::env::var_os("WS_TEST_DUMP") {
        let f = std::io::BufWriter::new(std::fs::File::create(std::path::Path::new(&dir).join("quad.png")).unwrap());
        let mut e = png::Encoder::new(f, W, H); e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&img).unwrap();
    }
    let centre = px(&img, W / 2, H / 2);
    assert!(dist(centre, px(&empty, W / 2, H / 2)) > 40, "quad covers the centre: {centre:?}");
    // 30 m below the eye at fov 70 the view spans about 42 m vertically: the 4 m side covers ~17 px, the 6 m side ~26 px
    for (x, y) in [(W / 2 - 40, H / 2), (W / 2 + 40, H / 2), (W / 2, H / 2 - 30), (W / 2, H / 2 + 30)] {
        assert!(dist(px(&img, x, y), px(&empty, x, y)) < 12, "nothing drawn at ({x}, {y})");
    }
    let covered = (0..W * H).filter(|i| dist(px(&img, i % W, i / W), px(&empty, i % W, i / W)) > 40).count();
    assert!((250..900).contains(&covered), "about 26 x 17 px covered, got {covered}");
}

/// Solid rock around the camera's section hides what lies beyond it; opening one wall shows what is behind that wall.
#[test]
fn solid_neighbours_cull_what_lies_beyond() {
    let Some(mut r) = renderer() else { return };
    let snap = day();
    let c = cam(Vec3::new(16.0, 16.0, 16.0), 0.0, 0.0);
    let floor = [top(0, 2, 0, 32, 32, 0)];
    let ring = |dx: i32, dz: i32| dx.abs().max(dz.abs()) == 1;
    for dz in -3..=3i32 { for dx in -3..=3i32 {
        // the eight sections around the camera are solid (no face sees another), everything else is open air over a floor
        r.mesh(mesh(SectionPos::new(dx, 0, dz), &floor, if ring(dx, dz) { 0 } else { ALL_CONNECTED }));
    } }
    r.flush_uploads();
    let st = frames(&mut r, &snap, c, 10.0, 3);
    assert!(r.visible(SectionPos::new(0, 0, 0)) && r.visible(SectionPos::new(0, 0, -1)), "own section and the wall ahead are drawn");
    assert!(!r.visible(SectionPos::new(0, 0, -2)) && !r.visible(SectionPos::new(1, 0, -3)), "nothing behind the wall");
    assert!(st.sections <= 4, "only the camera section and the walls in view: {}", st.sections);
    assert!(r.visible(SectionPos::new(40, 0, 40)), "unknown sections count as visible");
    let mut open = mesh(SectionPos::new(0, 0, -1), &floor, ALL_CONNECTED);
    open.version = 2;
    r.mesh(open);
    r.flush_uploads();
    let st2 = frames(&mut r, &snap, c, 20.0, 3);
    assert!(st2.sections > st.sections, "the view opens up: {} then {}", st.sections, st2.sections);
    assert!(r.visible(SectionPos::new(0, 0, -2)), "through the opening");
    assert!(!r.visible(SectionPos::new(0, 0, 2)), "behind the camera stays culled");
}

/// Same input, same bytes; a different time of day, different bytes.
#[test]
fn capture_is_deterministic() {
    let shot = |time: f32| -> Option<Vec<u8>> {
        let mut r = renderer()?;
        let mut snap = day();
        snap.sky.time = time; snap.sky.cloud = 0.4;
        r.mesh(mesh(SectionPos::new(0, 0, 0), &[top(0, 4, 0, 32, 32, 0)], ALL_CONNECTED));
        r.flush_uploads();
        frames(&mut r, &snap, cam(Vec3::new(16.0, 12.0, 30.0), 0.0, -0.4), 50.0, 6);
        Some(r.capture(W, H))
    };
    let (Some(a), Some(b), Some(c)) = (shot(0.25), shot(0.25), shot(0.6)) else { return };
    assert_eq!(a.len(), (W * H * 4) as usize);
    assert!(a == b, "two runs of the same frames differ");
    assert!(a != c, "time of day changes the picture");
    let lum = |v: &[u8]| v.chunks(4).map(|p| p[0] as u64 + p[1] as u64 + p[2] as u64).sum::<u64>() / (W * H) as u64;
    assert!(lum(&a) > lum(&c) + 60, "noon {} is brighter than dusk {}", lum(&a), lum(&c));
}

/// Distant tiles close the view: looking down on flat LOD land leaves no sky pixel, and full detail takes over without a hole.
#[test]
fn lod_covers_and_hands_over() {
    let Some(mut r) = renderer() else { return };
    let reg = std::sync::Arc::new(ws_content::content().registry.clone());
    let turf = reg.block_id(Sym::new("meadow_turf"));
    r.registry(reg);
    let snap = day();
    let c = cam(Vec3::new(16.0, 160.0, 16.0), 0.0, -1.5);
    frames(&mut r, &snap, c, 5.0, 2);
    let sky = r.capture(W, H);
    for z in -4..=4 { for x in -4..=4 { r.lod(LodTile { pos: ColumnPos::new(x, z), height: [100; 256], top: [turf; 256], canopy: [0; 256], canopy_block: [BlockId::AIR; 256], water: [0; 8], trees: Vec::new() }); } }
    let mut t = 10.0;
    while r.pending_uploads() > 0 { frames(&mut r, &snap, c, t, 4); t += 1.0; }
    frames(&mut r, &snap, c, t, 2);
    let land = r.capture(W, H);
    let holes = |img: &[u8]| (0..W * H).filter(|i| dist(px(img, i % W, i / W), px(&sky, i % W, i / W)) < 10).count();
    assert_eq!(holes(&land), 0, "LOD land leaves no sky showing");
    // full detail arrives under the camera: during and after the cross-fade there is still no hole
    r.mesh(mesh(SectionPos::new(0, 3, 0), &[top(0, 3, 0, 32, 32, turf.0)], ALL_CONNECTED));
    for k in 0..40 {
        frames(&mut r, &snap, c, t + 2.0 + k as f32 / 30.0, 1);
        if k % 8 == 0 { assert_eq!(holes(&r.capture(W, H)), 0, "hole during hand-over at step {k}"); }
    }
}

/// Sections that are loaded but lie beyond the view radius are not drawn, so their distant tile must stay: no void.
#[test]
fn loaded_but_out_of_range_stays_covered() {
    let Some(mut r) = renderer() else { return };
    let reg = std::sync::Arc::new(ws_content::content().registry.clone());
    let turf = reg.block_id(Sym::new("meadow_turf"));
    r.registry(reg);
    let snap = day();
    // look east and a little down at land 9 to 12 columns away; the view radius is 7 sections
    let c = cam(Vec3::new(16.0, 150.0, 16.0), std::f32::consts::FRAC_PI_2, -0.16);
    frames(&mut r, &snap, c, 5.0, 2);
    let sky = r.capture(W, H);
    for z in -3..=3 { for x in 5..=14 { r.lod(LodTile { pos: ColumnPos::new(x, z), height: [100; 256], top: [turf; 256], canopy: [0; 256], canopy_block: [BlockId::AIR; 256], water: [0; 8], trees: Vec::new() }); } }
    let mut t = 10.0;
    while r.pending_uploads() > 0 { frames(&mut r, &snap, c, t, 4); t += 1.0; }
    frames(&mut r, &snap, c, t, 2);
    let before = r.capture(W, H);
    let land: Vec<u32> = (0..W * H).filter(|i| dist(px(&before, i % W, i / W), px(&sky, i % W, i / W)) > 24).collect();
    assert!(land.len() > 2000, "the tiles are in view: {} px", land.len());
    // full detail arrives for columns 9..=12, far outside the radius
    for z in -1..=1 { for x in 9..=12 { r.mesh(mesh(SectionPos::new(x, 3, z), &[top(0, 3, 0, 32, 32, turf.0)], ALL_CONNECTED)); } }
    r.flush_uploads();
    for k in 0..6 {
        frames(&mut r, &snap, c, t + 2.0 + k as f32 * 0.4, 2);
        let img = r.capture(W, H);
        let holes = land.iter().filter(|&&i| dist(px(&img, i % W, i / W), px(&sky, i % W, i / W)) <= 12).count();
        assert_eq!(holes, 0, "void where loaded sections are out of range, step {k}");
    }
    assert!(!r.visible(SectionPos::new(10, 3, 0)), "those sections are not drawn");
}

/// Thumbnails arrive without blocking, quality steps and resizes keep rendering.
#[test]
fn thumbnail_quality_and_resize() {
    let Some(mut r) = renderer() else { return };
    let snap = day();
    let c = cam(Vec3::new(0.0, 100.0, 0.0), 0.3, 0.1);
    frames(&mut r, &snap, c, 1.0, 2);
    r.request_thumb();
    let mut got = None;
    for i in 0..200 { frames(&mut r, &snap, c, 2.0 + i as f32, 1); if let Some(t) = r.poll_thumb() { got = Some(t); break; } std::thread::sleep(std::time::Duration::from_millis(2)); }
    let t = got.expect("thumbnail within 200 frames");
    assert_eq!(t.len(), (Renderer::THUMB_SIZE.0 * Renderer::THUMB_SIZE.1 * 4) as usize);
    assert!(t.chunks(4).any(|p| p[2] > 60), "thumbnail shows the sky");
    for q in 0..=5u8 {
        r.quality_step(q);
        frames(&mut r, &snap, c, 300.0 + q as f32, 2);
        let img = r.capture(W, H);
        assert!(img.chunks(4).any(|p| p[0] as u32 + p[1] as u32 + p[2] as u32 > 120), "step {q} renders");
        assert!(r.quality().render_scale <= 1.0 && r.quality().step >= q);
    }
    r.quality_step(0);
    r.resize(200, 120);
    frames(&mut r, &snap, c, 400.0, 2);
    assert_eq!(r.capture(200, 120).len(), 200 * 120 * 4);
    let s = AppSettings { shadows: false, bloom: false, clouds: false, render_scale_pct: 50, color_vision: ColorVision::Deutan, ..Default::default() };
    r.settings(&s);
    frames(&mut r, &snap, c, 500.0, 2);
    assert!(!r.quality().shadows && r.quality().render_scale <= 0.5);
    r.event(&RenderEvent::Ripple { at: Vec3::new(0.0, 90.0, -20.0), color: 0x80C0FF });
    r.event(&RenderEvent::Shake { at: c.pos, power: 1.0 });
    r.clear_world();
    frames(&mut r, &snap, c, 600.0, 2);
}
