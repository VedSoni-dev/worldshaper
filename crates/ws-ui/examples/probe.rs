//! Font probe: prints the faces and writes one strip of text to a png.
use ws_ui::*;
fn main() {
    let mut f = Fonts::new(); let px = 2.0; f.begin(px, 1.0);
    let (w, h) = (1400usize, 1200usize); let mut img = vec![24u8; w * h];
    let mut y = 10.0;
    for st in TextStyle::ALL {
        println!("{st:?}: {} {:?}", f.face_name(st), f.metrics(st));
        f.quads.clear(); let m = f.metrics(st);
        f.emit("Wrenfold · Hollow Vale, Day 41 · 17 laws — To AV Wa 0123456789 fi fl “because you felled 34 trees”", st, 10.0, y, 680.0);
        y += m.line + 6.0;
        for q in &f.quads { let a = f.atlas(); for r in 0..q.uv[3] as usize { for c in 0..q.uv[2] as usize {
            let (x, yy) = ((q.r.x * px).round() as usize + c, (q.r.y * px).round() as usize + r); if x < w && yy < h { let v = a[(q.uv[1] as usize + r) * ATLAS + q.uv[0] as usize + c] as u32; let d = &mut img[yy * w + x]; *d = (*d as u32 + (240 - *d as u32) * v / 255) as u8; } } } }
    }
    f.quads.clear();
    let all = [Icon::Close, Icon::Check, Icon::ChevronRight, Icon::ChevronLeft, Icon::ChevronDown, Icon::ChevronUp, Icon::Plus, Icon::Minus, Icon::Search, Icon::Lock, Icon::Unlock, Icon::Gear, Icon::Hand, Icon::Speech, Icon::Spark, Icon::Hourglass, Icon::Eye, Icon::Rune, Icon::Temple, Icon::Globe, Icon::Book, Icon::Map, Icon::Pack, Icon::Hammer, Icon::Fuse, Icon::Quill, Icon::Wand, Icon::Heart, Icon::Leaf, Icon::Drop, Icon::Flame, Icon::Bolt, Icon::Sun, Icon::Moon, Icon::Cloud, Icon::Rain, Icon::Snow, Icon::Storm, Icon::Fog, Icon::North, Icon::Pin, Icon::Undo, Icon::Redo, Icon::Trash, Icon::Dice, Icon::Star, Icon::Person, Icon::People, Icon::Paw, Icon::Cube, Icon::Warn, Icon::Info, Icon::Play, Icon::Pause, Icon::Dot, Icon::ArrowRight, Icon::ArrowUp, Icon::Home, Icon::Folder, Icon::Import, Icon::Export, Icon::Copy, Icon::Pencil, Icon::Sound, Icon::Key, Icon::Shield, Icon::Bell, Icon::Clock, Icon::Filter, Icon::Sliders, Icon::More];
    for (i, ic) in all.iter().enumerate() { f.icon(*ic, Rect::new(10.0 + (i % 18) as f32 * 38.0, y + 8.0 + (i / 18) as f32 * 40.0, 28.0, 28.0)); }
    for (i, ic) in all.iter().enumerate() { f.icon(*ic, Rect::new(10.0 + (i % 36) as f32 * 19.0, y + 180.0 + (i / 36) as f32 * 22.0, 16.0, 16.0)); }
    for q in &f.quads { let a = f.atlas(); for r in 0..q.uv[3] as usize { for c in 0..q.uv[2] as usize {
        let (x, yy) = ((q.r.x * px).round() as usize + c, (q.r.y * px).round() as usize + r); if x < w && yy < h { let v = a[(q.uv[1] as usize + r) * ATLAS + q.uv[0] as usize + c] as u32; let d = &mut img[yy * w + x]; *d = (*d as u32 + (240 - *d as u32) * v / 255) as u8; } } } }
    let out = std::env::args().nth(1).unwrap_or("probe.png".into());
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&out).unwrap()), w as u32, h as u32); e.set_color(png::ColorType::Grayscale); e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&img).unwrap();
}
