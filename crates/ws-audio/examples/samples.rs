//! Renders listening samples to wav: `cargo run --example samples -- <dir>`.
use ws_audio::*; use ws_types::*; use std::io::Write;
fn wav(path: &str, d: &[f32]) {
    let peak = d.iter().fold(0.0f32, |a, b| a.max(b.abs())).max(1e-6); let g = (0.7 / peak).min(8.0);
    let mut f = std::io::BufWriter::new(std::fs::File::create(path).unwrap()); let n = d.len() as u32 * 2;
    f.write_all(b"RIFF").unwrap(); f.write_all(&(36 + n).to_le_bytes()).unwrap(); f.write_all(b"WAVEfmt ").unwrap(); f.write_all(&16u32.to_le_bytes()).unwrap(); f.write_all(&1u16.to_le_bytes()).unwrap(); f.write_all(&2u16.to_le_bytes()).unwrap();
    f.write_all(&48000u32.to_le_bytes()).unwrap(); f.write_all(&192000u32.to_le_bytes()).unwrap(); f.write_all(&4u16.to_le_bytes()).unwrap(); f.write_all(&16u16.to_le_bytes()).unwrap(); f.write_all(b"data").unwrap(); f.write_all(&n.to_le_bytes()).unwrap();
    for s in d { f.write_all(&(((s * g).clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).unwrap(); }
}
fn main() {
    let dir = std::env::args().nth(1).unwrap_or("samples".into()); std::fs::create_dir_all(&dir).unwrap();
    let sc = |b: &str, time: f32, night: f32| Scene { time, night, wind: 0.25, mood: 100.0, biome: Sym::new(b), ..Default::default() };
    for (n, s, cue) in [("menu", Scene { menu: true, ..sc("home_valley", 0.2, 0.0) }, Cue::Auto), ("night", sc("home_valley", 0.75, 1.0), Cue::Auto), ("boss", Scene { tension: 0.9, ..sc("home_valley", 0.3, 0.0) }, Cue::Boss)] {
        let mut o = Offline::new(7); o.scene(s); if cue != Cue::Auto { o.music_cue(cue, 600.0); } o.music_now(); wav(&format!("{dir}/{n}.wav"), &o.render(60.0));
    }
    let mut o = Offline::new(9); o.music(false); o.scene(Scene { water_near: 0.4, ..sc("paleleaf_wood", 0.05, 0.0) }); let mut out = o.render(2.0);
    for (k, t) in [("step_grass", 0.45), ("step_grass", 0.45), ("step_grass", 0.45), ("step_stone", 0.45), ("step_stone", 0.45), ("step_wood", 0.45), ("step_wood", 0.9), ("dig_wood", 0.35), ("dig_wood", 0.35), ("dig_wood", 0.35), ("break_wood", 1.0), ("place_wood", 0.8), ("dig_stone", 0.35), ("dig_stone", 0.35), ("break_stone", 1.2), ("howl", 3.0), ("growl", 1.5), ("cast", 1.6), ("thunder", 3.0), ("bell", 3.0), ("forming_start", 2.0), ("forming_end", 2.0), ("law", 4.0)] { o.play(None, Sym::new(k), 1.0, 1.0); out.extend(o.render(t)); }
    wav(&format!("{dir}/world_sounds.wav"), &out);
}
