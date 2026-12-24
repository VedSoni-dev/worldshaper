//! Renders every sound and a set of scenes offline, measures them and writes spectrograms to look at.
//! `scripts/cargo-lock.sh run --release -p ws-audio --example analyse -- <out dir> [quick]`
use std::time::Instant;
use ws_audio::{Call, Cue, Emitter, EmitterKind, Offline, SOUND_KEYS, Scene, Sting, Surround};
use ws_types::{BodyPlan, Mood, Sym, glam::Vec3};

const SR: f32 = 48_000.0;

fn db(x: f32) -> f32 { 20.0 * x.max(1e-9).log10() }
fn mono(x: &[f32]) -> Vec<f32> { x.chunks(2).map(|c| 0.5 * (c[0] + c[1])).collect() }

fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len(); let mut j = 0;
    for i in 1..n { let mut bit = n >> 1; while j & bit != 0 { j ^= bit; bit >>= 1; } j ^= bit; if i < j { re.swap(i, j); im.swap(i, j); } }
    let mut len = 2;
    while len <= n {
        let ang = -std::f32::consts::TAU / len as f32; let (wr, wi) = (ang.cos(), ang.sin());
        for s in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1f32, 0f32);
            for k in 0..len / 2 {
                let (a, b) = (s + k, s + k + len / 2);
                let (tr, ti) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr);
                re[b] = re[a] - tr; im[b] = im[a] - ti; re[a] += tr; im[a] += ti;
                let t = cr * wr - ci * wi; ci = cr * wi + ci * wr; cr = t;
            }
        }
        len <<= 1;
    }
}
/// Power spectrum frames (Hann, `n` bins up to Nyquist).
fn stft(x: &[f32], n: usize, hop: usize) -> Vec<Vec<f32>> {
    let win: Vec<f32> = (0..n).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos()).collect();
    let mut out = Vec::new(); let mut p = 0;
    while p + n <= x.len() {
        let mut re: Vec<f32> = (0..n).map(|i| x[p + i] * win[i]).collect(); let mut im = vec![0f32; n];
        fft(&mut re, &mut im);
        out.push((0..n / 2).map(|i| (re[i] * re[i] + im[i] * im[i]) / (n as f32 * n as f32 / 16.0)).collect());
        p += hop;
    }
    out
}
struct M { peak: f32, rms: f32, dur: f32, centroid: f32, start: f32, dc: f32, bad: bool, bands: [f32; 5], corr: f32 }
fn measure(st: &[f32]) -> M {
    let x = mono(st);
    let peak = st.iter().fold(0f32, |a, b| a.max(b.abs()));
    let bad = st.iter().any(|v| !v.is_finite());
    let thr = (peak * 0.001).max(1e-5);
    let last = st.iter().rposition(|v| v.abs() > thr).unwrap_or(0) / 2;
    let act = &x[..(last + 1).min(x.len())];
    let rms = (act.iter().map(|v| v * v).sum::<f32>() / act.len().max(1) as f32).sqrt();
    let dc = act.iter().sum::<f32>() / act.len().max(1) as f32;
    let n = 4096; let fr = stft(&x, n, n / 2);
    let mut spec = vec![0f64; n / 2]; for f in &fr { for (i, v) in f.iter().enumerate() { spec[i] += *v as f64; } }
    let hz = |i: usize| i as f32 * SR / n as f32;
    let tot: f64 = spec.iter().sum::<f64>().max(1e-30);
    let centroid = (spec.iter().enumerate().map(|(i, v)| hz(i) as f64 * v).sum::<f64>() / tot) as f32;
    let mut bands = [0f32; 5];
    for (i, v) in spec.iter().enumerate() { let f = hz(i); let b = if f < 120.0 { 0 } else if f < 500.0 { 1 } else if f < 2000.0 { 2 } else if f < 6000.0 { 3 } else { 4 }; bands[b] += (*v / tot) as f32; }
    let (mut ll, mut rr, mut lr) = (0f64, 0f64, 0f64);
    for c in st.chunks(2) { ll += (c[0] * c[0]) as f64; rr += (c[1] * c[1]) as f64; lr += (c[0] * c[1]) as f64; }
    M { peak, rms, dur: last as f32 / SR, centroid, start: st[0].abs().max(st[1].abs()), dc, bad, bands, corr: (lr / (ll * rr).sqrt().max(1e-30)) as f32 }
}

fn colour(t: f32) -> [u8; 3] {
    // dark blue -> magenta -> orange -> pale yellow
    const C: [[f32; 3]; 5] = [[0.02, 0.02, 0.08], [0.25, 0.07, 0.45], [0.75, 0.2, 0.4], [0.98, 0.6, 0.2], [1.0, 1.0, 0.8]];
    let t = t.clamp(0.0, 1.0) * 4.0; let i = (t as usize).min(3); let f = t - i as f32;
    std::array::from_fn(|k| ((C[i][k] + (C[i + 1][k] - C[i][k]) * f) * 255.0) as u8)
}
/// Log-frequency spectrogram, 40 Hz at the bottom to 20 kHz at the top, -96..-6 dB. White ticks mark `marks` (seconds).
fn spectrogram(path: &std::path::Path, st: &[f32], marks: &[f32]) {
    let x = mono(st); let n = 2048; let h = 400usize;
    let hop = (x.len() / 1500).max(128);
    let fr = stft(&x, n, hop);
    let w = fr.len().max(1);
    let mut img = vec![0u8; w * h * 3];
    for (xi, f) in fr.iter().enumerate() {
        for y in 0..h {
            let (f0, f1) = (40.0 * (500f32).powf(y as f32 / h as f32), 40.0 * (500f32).powf((y + 1) as f32 / h as f32));
            let (b0, b1) = ((f0 * n as f32 / SR) as usize, ((f1 * n as f32 / SR).ceil() as usize).min(n / 2));
            let p = f[b0.min(n / 2 - 1)..b1.max(b0 + 1).min(n / 2)].iter().cloned().fold(0f32, f32::max);
            let c = colour((10.0 * p.max(1e-12).log10() + 96.0) / 90.0);
            let o = ((h - 1 - y) * w + xi) * 3; img[o..o + 3].copy_from_slice(&c);
        }
    }
    for m in marks { let xi = (m * SR / hop as f32) as usize; if xi < w { for y in 0..10 { let o = (y * w + xi) * 3; img[o..o + 3].copy_from_slice(&[255, 255, 255]); } } }
    for hz in [100.0f32, 1000.0, 10_000.0] { let y = ((hz / 40.0).ln() / 500f32.ln() * h as f32) as usize; for xi in 0..6.min(w) { let o = ((h - 1 - y.min(h - 1)) * w + xi) * 3; img[o..o + 3].copy_from_slice(&[255, 255, 255]); } }
    let mut enc = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgb); enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&img).unwrap();
}

fn sheet(out: &std::path::Path, name: &str, items: &[(String, Vec<f32>)], gap: f32) {
    let mut all = Vec::new(); let mut marks = Vec::new();
    print!("  {name}.png:");
    for (label, s) in items { let t = all.len() as f32 / 2.0 / SR; marks.push(t); print!(" {label}@{t:.1}"); all.extend_from_slice(s); all.extend(std::iter::repeat_n(0.0, (gap * SR) as usize * 2)); }
    println!();
    spectrogram(&out.join(format!("{name}.png")), &all, &marks);
}
fn trim(mut s: Vec<f32>, min: f32) -> Vec<f32> {
    let last = s.iter().rposition(|v| v.abs() > 2e-4).unwrap_or(0);
    s.truncate(((last / 2 + 1) * 2).max((min * SR) as usize * 2)); s
}
fn one(key: &str, seed: u32) -> Vec<f32> { let mut o = Offline::dry(seed); o.play(None, Sym::new(key), 1.0, 1.0); trim(o.render(9.0), 0.05) }

fn scene(biome: &str, time: f32, night: f32) -> Scene { Scene { time, night, wind: 0.25, mood: 100.0, biome: Sym::new(biome), ..Default::default() } }

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = std::path::PathBuf::from(args.get(1).cloned().unwrap_or_else(|| "target/audio-analysis".into()));
    let quick = args.iter().any(|a| a == "quick");
    std::fs::create_dir_all(&out).unwrap();
    let mut problems = Vec::new();

    println!("== one-shots (4 variations each): peak dBFS min..max | rms dB | length s | centroid Hz | bands sub/low/mid/high/air %");
    let mut by_group: std::collections::BTreeMap<String, Vec<(String, Vec<f32>)>> = Default::default();
    for key in SOUND_KEYS {
        let mut pk = (f32::MAX, f32::MIN); let mut first = None; let mut distinct = std::collections::HashSet::new(); let mut m0 = None;
        for seed in 0..8u32 {
            let s = one(key, 100 + seed);
            let m = measure(&s);
            pk = (pk.0.min(m.peak), pk.1.max(m.peak));
            distinct.insert(s.iter().map(|v| (v * 1e4) as i32).fold(0i64, |a, b| a.wrapping_mul(31).wrapping_add(b as i64)));
            if m.bad { problems.push(format!("{key}: NaN")); }
            if m.peak > 0.9 { problems.push(format!("{key}: peak {:.2}", m.peak)); }
            if m.peak < 0.02 { problems.push(format!("{key}: nearly silent, peak {:.3}", m.peak)); }
            if m.start > 0.03 { problems.push(format!("{key}: starts at {:.3} (click)", m.start)); }
            if m.dc.abs() > 0.02 { problems.push(format!("{key}: dc {:.3}", m.dc)); }
            if m.dur > 8.5 { problems.push(format!("{key}: does not end")); }
            if first.is_none() { first = Some(s); m0 = Some(m); }
        }
        if distinct.len() < 3 { problems.push(format!("{key}: only {} distinct renders of 8", distinct.len())); }
        let m = m0.unwrap();
        println!("{key:16} {:6.1}..{:5.1} | {:6.1} | {:5.2} | {:6.0} | {:3.0} {:3.0} {:3.0} {:3.0} {:3.0}", db(pk.0), db(pk.1), db(m.rms), m.dur, m.centroid, m.bands[0] * 100.0, m.bands[1] * 100.0, m.bands[2] * 100.0, m.bands[3] * 100.0, m.bands[4] * 100.0);
        let group = if let Some((a, _)) = key.split_once('_').filter(|(a, _)| ["step", "dig", "break", "place", "cry", "voice", "land", "slide", "spell", "craft"].contains(a) || (*a == "hit" && key.len() > 4)) { a.to_string() }
            else if ["toast", "page", "click", "hover", "deny", "open", "close", "levelup", "craft", "pickup", "pop", "drop", "equip", "heartbeat"].contains(key) { "ui".into() }
            else if ["bell", "law", "ripple", "shiver", "whisper", "omen", "forming_start", "forming_end", "cast", "miscast", "fizz", "heal"].contains(key) { "events".into() }
            else if ["thunder", "rain", "wind", "fire", "ignite", "explode", "splash", "swim", "drip", "land"].contains(key) { "nature".into() }
            else if ["machine_click", "machine_thunk", "lever", "gear", "piston", "spring", "spark", "machine_hum", "hammer", "anvil", "saw", "sweep", "oven", "crate_open", "crate_close", "chain", "coin"].contains(key) { "machines_village".into() }
            else if ["quill", "seal", "sign_creak", "paper", "book_open", "book_close", "gift", "sleep", "wake", "laughter", "song", "breath", "gasp"].contains(key) { "paper_moments".into() }
            else if ["swing", "swing_heavy", "throw", "bow_draw", "armor", "eat_crunch", "eat_soft", "eat_meat", "drink", "dive", "surface", "stomp", "rockfall", "echo", "gust", "leaves"].contains(key) { "body_world".into() }
            else if ["howl", "bird", "chirp", "hum", "growl", "squeak", "flap", "bleat", "cluck", "moo", "buzz", "hiss", "roar", "purr", "croak", "caw", "hoot"].contains(key) { "animals".into() }
            else { "misc".into() };
        by_group.entry(group).or_default().push((key.to_string(), first.unwrap()));
    }
    println!("== spectrogram sheets (label@seconds)");
    for (g, items) in &by_group { sheet(&out, &format!("sheet_{g}"), items, 0.12); }
    // variations of a few sounds side by side
    for key in ["dig_stone", "break_wood", "step_grass", "bell", "howl", "bird", "voice_mid"] {
        let items: Vec<_> = (0..6).map(|i| (format!("v{i}"), one(key, 500 + i))).collect();
        sheet(&out, &format!("var_{key}"), &items, 0.15);
    }
    // creature voices by body and size
    let bodies = [BodyPlan::Quadruped, BodyPlan::Biped, BodyPlan::Bird, BodyPlan::Fish, BodyPlan::Serpent, BodyPlan::Bug, BodyPlan::Blob, BodyPlan::Ray, BodyPlan::Crab, BodyPlan::Giant, BodyPlan::Wisp];
    println!("== creature voices: body, size -> peak dB, centroid Hz, length");
    let mut items = Vec::new();
    for b in bodies { for size in [0.4f32, 1.0, 2.5] {
        let mut o = Offline::dry(9); o.creature(None, b, size, Call::Idle, 1.0); let s = trim(o.render(6.0), 0.05); let m = measure(&s);
        println!("{:10} x{size:<4} {:6.1} dB {:6.0} Hz {:4.2} s", b.label(), db(m.peak), m.centroid, m.dur);
        if m.bad || m.peak > 0.9 || m.peak < 0.02 { problems.push(format!("creature {} {size}: peak {:.3}", b.label(), m.peak)); }
        items.push((format!("{}{size}", b.label()), s));
    } }
    sheet(&out, "creatures_by_size", &items, 0.12);
    let mut items = Vec::new();
    for c in [Call::Idle, Call::Alert, Call::Hurt, Call::Attack, Call::Death] { for b in [BodyPlan::Quadruped, BodyPlan::Bird, BodyPlan::Giant] { let mut o = Offline::dry(4); o.creature(None, b, 1.0, c, 1.0); items.push((format!("{}-{c:?}", b.label()), trim(o.render(6.0), 0.05))); } }
    sheet(&out, "creature_calls", &items, 0.12);
    println!("== villager speech: voice, mood -> peak dB, centroid, length");
    let mut items = Vec::new();
    for v in ["voice_low", "voice_mid", "voice_high", "orla", "tam"] { for (mood, text) in [(Mood::Content, "Good morning to you, wanderer."), (Mood::Anger, "You took my hens!"), (Mood::Curiosity, "Is the moon a god?"), (Mood::Sorrow, "The well has gone dry.")] {
        let mut o = Offline::dry(2); o.say(None, Sym::new(v), text, mood); let s = trim(o.render(5.0), 0.05); let m = measure(&s);
        println!("{v:10} {mood:?}: {:6.1} dB {:6.0} Hz {:4.2} s", db(m.peak), m.centroid, m.dur);
        if m.bad || m.peak > 0.9 || m.peak < 0.02 { problems.push(format!("say {v}: peak {:.3}", m.peak)); }
        items.push((format!("{v}-{mood:?}"), s));
    } }
    sheet(&out, "speech", &items, 0.15);

    println!("== scenes: rms dB | peak dB | bands sub/low/mid/high/air % | L/R correlation | limiter min gain");
    let secs = if quick { 20.0 } else { 45.0 };
    let amb: Vec<(&str, Scene)> = vec![
        ("day_valley", scene("home_valley", 0.25, 0.0)), ("dawn_forest", scene("paleleaf_wood", 0.01, 0.2)), ("night_valley", scene("home_valley", 0.75, 1.0)), ("night_fen", scene("fen", 0.7, 1.0)),
        ("storm", Scene { rain: 1.0, wind: 0.9, ..scene("home_valley", 0.3, 0.2) }), ("light_rain", Scene { rain: 0.35, ..scene("pinehold", 0.3, 0.0) }), ("brook", Scene { water_near: 1.0, ..scene("home_valley", 0.2, 0.0) }),
        ("cave", Scene { cave: 1.0, wind: 0.4, ..scene("lumen_grotto", 0.3, 0.0) }), ("shore", Scene { wind: 0.5, ..scene("shore", 0.3, 0.0) }), ("snow_wind", Scene { wind: 0.9, ..scene("snowfell", 0.3, 0.0) }),
        ("underwater", Scene { underwater: true, water_near: 1.0, ..scene("shore", 0.3, 0.0) }), ("calm_noon_steppe", Scene { wind: 0.0, ..scene("dry_steppe", 0.25, 0.0) }),
    ];
    for (name, sc) in &amb {
        let mut o = Offline::new(11); o.music(false); o.scene(*sc);
        let s = o.render(secs); let m = measure(&s); let lim = o.limiter_reduction();
        println!("amb {name:18} {:6.1} | {:6.1} | {:3.0} {:3.0} {:3.0} {:3.0} {:3.0} | {:5.2} | {:.2}", db(m.rms), db(m.peak), m.bands[0] * 100.0, m.bands[1] * 100.0, m.bands[2] * 100.0, m.bands[3] * 100.0, m.bands[4] * 100.0, m.corr, lim);
        if m.bad { problems.push(format!("scene {name}: NaN")); }
        if m.peak > 0.95 { problems.push(format!("scene {name}: peak {:.2}", m.peak)); }
        if m.rms < 1e-4 { problems.push(format!("scene {name}: silent")); }
        spectrogram(&out.join(format!("amb_{name}.png")), &s[..(s.len()).min((30.0 * SR) as usize * 2)], &[]);
    }
    let msecs = if quick { 40.0 } else { 90.0 };
    let pieces: Vec<(&str, Scene, Cue, f32)> = vec![
        ("menu", Scene { menu: true, ..scene("home_valley", 0.2, 0.0) }, Cue::Auto, 0.0), ("dawn", scene("paleleaf_wood", 0.0, 0.1), Cue::Auto, 0.0), ("day", scene("home_valley", 0.25, 0.0), Cue::Auto, 0.0), ("dusk", scene("dry_steppe", 0.47, 0.3), Cue::Auto, 0.0),
        ("night", scene("home_valley", 0.75, 1.0), Cue::Auto, 0.0), ("caves", Scene { cave: 1.0, ..scene("keening_hollows", 0.3, 0.0) }, Cue::Auto, 0.0), ("snow", scene("snowfell", 0.3, 0.0), Cue::Auto, 0.0), ("sea", scene("shore", 0.3, 0.0), Cue::Auto, 0.0),
        ("danger", Scene { tension: 0.9, ..scene("home_valley", 0.6, 0.8) }, Cue::Auto, 0.0), ("boss", Scene { tension: 0.9, ..scene("home_valley", 0.3, 0.0) }, Cue::Boss, 0.0), ("wonder", scene("home_valley", 0.25, 0.0), Cue::Wonder, 0.0), ("grief", scene("home_valley", 0.3, 0.0), Cue::Grief, 0.0),
        ("day_strange", scene("home_valley", 0.25, 0.0), Cue::Auto, 1.0), ("day_sad", Scene { mood: 20.0, ..scene("home_valley", 0.3, 0.0) }, Cue::Auto, 0.0),
    ];
    for (name, sc, cue, strange) in &pieces {
        let mut o = Offline::new(21); o.ambience(false); o.strangeness(*strange); o.music_cue(*cue, 600.0); o.scene(*sc); o.music_now();
        let s = o.render(msecs); let m = measure(&s);
        println!("mus {name:18} {:6.1} | {:6.1} | {:3.0} {:3.0} {:3.0} {:3.0} {:3.0} | {:5.2} | {:.2} | {:?}", db(m.rms), db(m.peak), m.bands[0] * 100.0, m.bands[1] * 100.0, m.bands[2] * 100.0, m.bands[3] * 100.0, m.bands[4] * 100.0, m.corr, o.limiter_reduction(), o.music_piece());
        if m.bad { problems.push(format!("music {name}: NaN")); }
        if m.peak > 0.95 { problems.push(format!("music {name}: peak {:.2}", m.peak)); }
        if m.rms < 1e-4 { problems.push(format!("music {name}: silent")); }
        spectrogram(&out.join(format!("mus_{name}.png")), &s[..s.len().min((40.0 * SR) as usize * 2)], &[]);
    }
    println!("== moments (musical phrases over a resting world): peak dB, rms dB");
    {
        let mut items = Vec::new();
        for (name, st) in [("law", Sting::Law), ("gift", Sting::Gift), ("death", Sting::Death), ("sleep", Sting::Sleep), ("wake", Sting::Wake), ("discovery", Sting::Discovery)] {
            let mut o = Offline::new(4); o.ambience(false); o.scene(scene("home_valley", 0.25, 0.0)); o.moment(st);
            if matches!(st, Sting::Law | Sting::Gift) { o.play(None, Sym::new(name), 1.0, 1.0); }
            let s = trim(o.render(9.0), 1.0); let m = measure(&s);
            println!("  {name:10} {:6.1} {:6.1}  {:.1} s", db(m.peak), db(m.rms), m.dur);
            if m.peak > 0.9 || m.peak < 0.03 { problems.push(format!("moment {name}: peak {:.3}", m.peak)); }
            items.push((name.to_string(), s));
        }
        sheet(&out, "moments", &items, 0.3);
    }
    println!("== steady sources at 4 m: rms dB open, behind walls");
    {
        let mut items = Vec::new();
        for kind in EmitterKind::ALL {
            let mut o = Offline::new(3); o.music(false).ambience(false);
            let e = Emitter { id: 5, kind, at: Vec3::new(3.0, 0.0, -2.5), gain: 1.0, occlusion: 0.0 };
            o.emitters(&[e]); o.render(1.5); let open = o.render(4.0);
            o.emitters(&[Emitter { occlusion: 1.0, ..e }]); o.render(1.5); let walled = o.render(2.0);
            let (a, b) = (measure(&open), measure(&walled));
            println!("  {kind:?}: {:6.1} dB, walled {:6.1} dB, peak {:6.1}", db(a.rms), db(b.rms), db(a.peak));
            if a.bad || a.peak > 0.6 || a.rms < 0.002 { problems.push(format!("emitter {kind:?}: rms {:.4} peak {:.3}", a.rms, a.peak)); }
            let mut both = open; both.extend(walled); items.push((format!("{kind:?}"), both));
        }
        sheet(&out, "emitters", &items, 0.2);
    }
    println!("== a full scene: a walk at dusk past a stream and a forge with a villager talking, then a law");
    {
        let mut o = Offline::new(31); o.scene(Scene { wind: 0.3, ..scene("home_valley", 0.46, 0.2) }); o.music_now();
        let mut all = Vec::new(); let mut worst = 1.0f32;
        for i in 0..(24.0 / 0.05) as usize {
            let t = i as f32 * 0.05; let x = t * 1.5;
            o.listener(Vec3::new(x, 0.0, 0.0), 1.57);
            o.emitters(&[Emitter { id: 1, kind: EmitterKind::Stream, at: Vec3::new(10.0, 0.0, 6.0), gain: 1.0, occlusion: 0.0 }, Emitter { id: 2, kind: EmitterKind::Forge, at: Vec3::new(26.0, 0.0, -5.0), gain: 1.0, occlusion: 0.4 }]);
            o.surround(Surround { enclosed: if x > 22.0 { 0.8 } else { 0.0 }, room_size: 5.0, ..Default::default() });
            if i % 9 == 0 { o.play(Some(Vec3::new(x, -1.6, 0.0)), Sym::new(if x > 22.0 { "step_wood" } else { "step_grass" }), 0.6, if i % 18 == 0 { 0.97 } else { 1.04 }); }
            if i == 120 { o.say(Some(Vec3::new(x + 2.0, 0.0, -1.0)), Sym::new("orla"), "The forge is lit again. Mind the sparks.", Mood::Joy); }
            if i == 300 { o.play(Some(Vec3::new(26.0, 0.0, -5.0)), Sym::new("anvil"), 1.0, 1.0); }
            if i == 380 { o.play(None, Sym::new("law"), 1.0, 1.0); }
            all.extend(o.render(0.05)); let d = o.ducking(); worst = worst.min(d.0).min(d.1);
        }
        let m = measure(&all);
        println!("  rms {:.1} dB, peak {:.1} dB, limiter min gain {:.2}, deepest duck {:.2}", db(m.rms), db(m.peak), o.limiter_reduction(), worst);
        if m.bad || m.peak > 0.9 { problems.push(format!("walk scene: peak {:.2}", m.peak)); }
        spectrogram(&out.join("scene_walk.png"), &all, &[6.0, 15.0, 19.0]);
    }

    println!("== space: a bell circling the listener, then walking away, then in a cave");
    {
        let mut o = Offline::dry(5); let mut all = Vec::new();
        for (i, (x, z)) in [(0.0, -6.0), (6.0, 0.0), (0.0, 6.0), (-6.0, 0.0), (0.0, -60.0), (0.0, -200.0)].iter().enumerate() {
            o.play(Some(Vec3::new(*x, 0.0, *z)), Sym::new("dig_wood"), 1.0, 1.0);
            let s = o.render(0.6); let (mut l, mut r) = (0f32, 0f32); for c in s.chunks(2) { l += c[0] * c[0]; r += c[1] * c[1]; }
            println!("  dig_wood #{i} at ({x},{z}): L {:6.1} dB  R {:6.1} dB", db((l / s.len() as f32 * 2.0).sqrt()), db((r / s.len() as f32 * 2.0).sqrt()));
            all.extend(s);
        }
        let mut o = Offline::new(5); o.music(false); o.ambience(false); o.scene(Scene { cave: 1.0, ..Default::default() });
        o.play(Some(Vec3::new(3.0, 0.0, -4.0)), Sym::new("dig_stone"), 1.0, 1.0); let cave = o.render(3.0);
        let mut o = Offline::dry(5); o.play(Some(Vec3::new(3.0, 0.0, -4.0)), Sym::new("dig_stone"), 1.0, 1.0); let open = o.render(3.0);
        let tail = |s: &[f32]| db((s[(0.5 * SR) as usize * 2..].iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt());
        println!("  dig_stone tail energy after 0.5 s: open {:.1} dB, cave {:.1} dB", tail(&open), tail(&cave));
        all.extend(open); all.extend(cave);
        spectrogram(&out.join("space.png"), &all, &[]);
    }

    println!("== cpu (offline render speed, single thread)");
    let bench = |name: &str, f: &mut dyn FnMut(&mut Offline, usize)| {
        let mut o = Offline::new(3); let mut buf = vec![0f32; 512 * 2]; let total = if quick { 20 } else { 60 } * 48_000 / 512;
        let t = Instant::now(); let mut worst = 0f32; let mut voices = 0;
        for i in 0..total { f(&mut o, i); let t1 = Instant::now(); o.render_into(&mut buf); worst = worst.max(t1.elapsed().as_secs_f32()); voices = voices.max(o.voices()); }
        let el = t.elapsed().as_secs_f32(); let audio = total as f32 * 512.0 / SR;
        println!("{name:34} {:5.2}% of one core avg, worst 10.7 ms buffer took {:.3} ms ({:.1}%), peak voices {voices}", el / audio * 100.0, worst * 1e3, worst / (512.0 / SR) * 100.0);
    };
    bench("quiet day, no music", &mut |o, i| { if i == 0 { o.music(false); o.scene(scene("home_valley", 0.25, 0.0)); } });
    bench("storm ambience only", &mut |o, i| { if i == 0 { o.music(false); o.scene(Scene { rain: 1.0, wind: 1.0, water_near: 1.0, ..scene("fen", 0.75, 1.0) }); } });
    bench("day music only", &mut |o, i| { if i == 0 { o.ambience(false); o.scene(scene("home_valley", 0.25, 0.0)); o.music_now(); } });
    bench("danger music only", &mut |o, i| { if i == 0 { o.ambience(false); o.scene(Scene { tension: 0.9, ..scene("fen", 0.75, 1.0) }); o.music_now(); } });
    bench("16 voices only", &mut |o, i| {
        if i == 0 { o.ambience(false); o.music(false); }
        if i % 6 == 0 { o.play(Some(Vec3::new((i % 7) as f32 - 3.0, 0.0, -2.0)), Sym::new(["hit", "growl", "hurt", "step_mud", "break_wood", "splash"][i / 6 % 6]), 1.0, 1.0); }
        if i % 90 == 0 { o.play(None, Sym::new("thunder"), 1.0, 1.0); }
    });
    bench("typical play (dig, steps, music)", &mut |o, i| {
        if i == 0 { o.scene(Scene { water_near: 0.4, ..scene("paleleaf_wood", 0.05, 0.0) }); o.music_now(); o.surround(Surround { enclosed: 0.4, room_size: 6.0, ..Default::default() });
            o.emitters(&[Emitter { id: 1, kind: EmitterKind::Stream, at: Vec3::new(5.0, 0.0, 3.0), gain: 1.0, occlusion: 0.0 }, Emitter { id: 2, kind: EmitterKind::Fire, at: Vec3::new(-3.0, 0.0, 2.0), gain: 1.0, occlusion: 0.2 }, Emitter { id: 3, kind: EmitterKind::Machine, at: Vec3::new(2.0, 0.0, -6.0), gain: 1.0, occlusion: 0.5 }]); }
        if i % 28 == 0 { o.play(Some(Vec3::new(1.0, 0.0, -1.0)), Sym::new("step_grass"), 1.0, 1.0); }
        if i % 19 == 0 { o.play(Some(Vec3::new(0.0, 0.0, -2.0)), Sym::new("dig_stone"), 1.0, 1.0 + (i % 5) as f32 * 0.05); }
        if i % 400 == 0 { o.say(Some(Vec3::new(4.0, 0.0, 2.0)), Sym::new("voice_mid"), "A fine day for it, wanderer.", Mood::Joy); }
    });
    bench("storm at night, fight, music", &mut |o, i| {
        if i == 0 { o.scene(Scene { rain: 1.0, wind: 1.0, water_near: 1.0, tension: 0.9, ..scene("fen", 0.75, 1.0) }); o.music_cue(Cue::Boss, 600.0); o.music_now();
            let e: Vec<Emitter> = (0..8).map(|k| Emitter { id: 10 + k, kind: EmitterKind::ALL[k as usize % 9], at: Vec3::new(k as f32 - 4.0, 0.0, 3.0), gain: 1.0, occlusion: 0.2 }).collect(); o.emitters(&e); }
        let p = Some(Vec3::new((i % 7) as f32 - 3.0, 0.0, (i % 5) as f32 - 2.0));
        if i % 6 == 0 { o.play(p, Sym::new(["hit", "growl", "hurt", "step_mud", "break_wood", "splash"][i / 6 % 6]), 1.0, 1.0); }
        if i % 90 == 0 { o.play(None, Sym::new("thunder"), 1.0, 1.0); o.creature(p, BodyPlan::Giant, 2.0, Call::Attack, 1.0); }
    });
    bench("worst case: every voice long + all", &mut |o, i| {
        if i == 0 { o.scene(Scene { rain: 1.0, wind: 1.0, water_near: 1.0, cave: 0.5, tension: 0.9, ..scene("fen", 0.75, 1.0) }); o.music_now(); }
        if i % 4 == 0 { o.play(Some(Vec3::new((i % 9) as f32 - 4.0, 0.0, -3.0)), Sym::new(["bell", "forming_start", "law", "howl", "thunder"][i / 4 % 5]), 0.3, 1.0); }
    });
    {
        let mut o = Offline::dry(8); for i in 0..60 { o.play(None, Sym::new(["explode", "thunder", "bell", "law", "break_stone"][i % 5]), 2.0, 1.0); }
        let s = o.render(3.0); let m = measure(&s);
        println!("limiter torture (60 loud sounds at once): peak {:.3}, limiter min gain {:.2}", m.peak, o.limiter_reduction());
        if m.peak > 0.981 { problems.push(format!("limiter let {:.3} through", m.peak)); }
    }
    if args.iter().any(|a| a == "live") {
        // the real callback on the real device, muted: what the game will actually pay
        for (name, heavy, music) in [("quiet day, no music", 0, false), ("typical play", 1, true), ("storm + fight + music", 2, true)] {
            let mut a = ws_audio::Audio::start(&ws_types::AppSettings { vol_master: 0, vol_music: if music { 60 } else { 0 }, ..Default::default() });
            a.scene(if heavy == 2 { Scene { rain: 1.0, wind: 1.0, water_near: 1.0, tension: 0.9, ..scene("fen", 0.75, 1.0) } } else { Scene { water_near: 0.4 * heavy as f32, ..scene("paleleaf_wood", 0.05, 0.0) } });
            if music { a.music_now(); }
            let t = Instant::now(); let mut i = 0usize; let (mut cpu, mut voices, mut n) = (0f32, 0u32, 0u32);
            while t.elapsed().as_secs_f32() < 8.0 {
                std::thread::sleep(std::time::Duration::from_millis(16)); i += 1;
                if heavy == 2 && i.is_multiple_of(4) { a.play(Some(Vec3::new((i % 7) as f32 - 3.0, 0.0, -2.0)), Sym::new(["hit", "growl", "hurt", "step_mud", "break_wood", "splash"][i / 4 % 6]), 1.0, 1.0); }
                if heavy == 2 && i.is_multiple_of(120) { a.play(None, Sym::new("thunder"), 1.0, 1.0); }
                if heavy == 1 && i.is_multiple_of(18) { a.play(Some(Vec3::new(1.0, 0.0, -1.0)), Sym::new(if i.is_multiple_of(36) { "step_grass" } else { "dig_stone" }), 1.0, 1.0); }
                if t.elapsed().as_secs_f32() > 3.0 { let s = a.stats(); cpu += s.cpu; voices = voices.max(s.voices); n += 1; }
            }
            let s = a.stats();
            println!("live {name:24} device {} at {} Hz, {} frames per callback, {:.2}% of one core avg, peak voices {voices}, voice cap now {}, lite {}", s.device, s.sample_rate, s.buffer, cpu / n.max(1) as f32 * 100.0, s.voice_cap, s.lite);
        }
    }
    println!("== problems: {}", problems.len());
    for p in &problems { println!("  {p}"); }
    println!("spectrograms in {}", out.display());
}
