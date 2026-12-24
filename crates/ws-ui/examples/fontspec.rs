//! Specimen of candidate fonts: every .ttf in a folder, one line each, on paper. Usage: fontspec <dir> <out.png> <px> [filter]
fn main() {
    let a: Vec<String> = std::env::args().collect(); let px: f32 = a[3].parse().unwrap(); let filter = a.get(4).cloned().unwrap_or_default();
    let mut files: Vec<_> = std::fs::read_dir(&a[1]).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "ttf") && p.file_name().unwrap().to_string_lossy().contains(&filter)).collect(); files.sort();
    let (w, h) = (1500usize, files.len() * (px as usize * 2 + 26) + 20); let mut img = vec![[0xEFu8, 0xE6, 0xD2]; w * h];
    let label = fontdue::Font::from_bytes(std::fs::read(format!("{}/Crimson-Regular.ttf", a[1])).unwrap(), fontdue::FontSettings::default()).unwrap();
    let mut draw = |img: &mut Vec<[u8; 3]>, f: &fontdue::Font, s: &str, x0: f32, base: f32, px: f32, ink: [u8; 3]| { let mut x = x0; let mut prev = None;
        for ch in s.chars() { let gi = f.lookup_glyph_index(ch); if let Some(p) = prev { x += f.horizontal_kern_indexed(p, gi, px).unwrap_or(0.0); } prev = Some(gi);
            let (m, bmp) = f.rasterize_indexed(gi, px); let (gx, gy) = (x.round() as i32 + m.xmin, base as i32 - m.ymin - m.height as i32);
            for r in 0..m.height { for c in 0..m.width { let (xx, yy) = (gx + c as i32, gy + r as i32); if xx < 0 || yy < 0 || xx as usize >= w || yy as usize >= h { continue; } let v = bmp[r * m.width + c] as u32; let d = &mut img[yy as usize * w + xx as usize]; for k in 0..3 { d[k] = (d[k] as u32 + (ink[k] as u32).wrapping_sub(d[k] as u32).wrapping_mul(v) / 255) as u8; d[k] = ((d[k] as i32)) as u8; } } }
            x += m.advance_width; } };
    let mut y = 10.0;
    for p in &files {
        let f = fontdue::Font::from_bytes(std::fs::read(p).unwrap(), fontdue::FontSettings::default()).unwrap(); let name = p.file_name().unwrap().to_string_lossy().to_string();
        draw(&mut img, &label, &name, 10.0, y + 16.0, 16.0, [0x8A, 0x7A, 0x60]);
        draw(&mut img, &f, "34 trees. I counted. The wolves hunt at night now, because you killed nine of them. Maren says the moon spoke first. 0123456789", 10.0, y + 20.0 + px * 1.1, px, [0x2A, 0x26, 0x20]);
        y += px * 2.0 + 26.0;
    }
    let mut out = Vec::new(); for p in &img { out.extend_from_slice(p); }
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&a[2]).unwrap()), w as u32, h as u32); e.set_color(png::ColorType::Rgb); e.set_depth(png::BitDepth::Eight); e.write_header().unwrap().write_image_data(&out).unwrap();
}
