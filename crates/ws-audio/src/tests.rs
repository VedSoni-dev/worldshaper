use super::*;
use crate::engine;
use crate::dsp::Svf;
use glam::Vec3;

const SR: f32 = 48_000.0;
fn peak(x: &[f32]) -> f32 { x.iter().fold(0.0, |a, b| a.max(b.abs())) }
fn rms(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt() }
fn chan(x: &[f32], c: usize) -> Vec<f32> { x.iter().skip(c).step_by(2).copied().collect() }
/// RMS of the mono mix between two frequencies.
fn band(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (mut h, mut l) = (Svf::new(lo, 0.7, SR), Svf::new(hi, 0.7, SR));
    let (mut h2, mut l2) = (h, l);
    rms(&x.chunks(2).map(|c| l2.lp(l.lp(h2.hp(h.hp(0.5 * (c[0] + c[1])))))).collect::<Vec<_>>())
}
fn crossings(x: &[f32]) -> usize { let m = chan(x, 0); m.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count() }
fn day(biome: &str) -> Scene { Scene { time: 0.25, wind: 0.2, mood: 100.0, biome: Sym::new(biome), ..Default::default() } }
fn ambience_only(seed: u32, s: Scene, secs: f32) -> Vec<f32> { let mut o = Offline::new(seed); o.music(false); o.scene(s); o.render(secs) }
fn music_only(seed: u32, s: Scene, strange: f32, secs: f32) -> Vec<f32> { let mut o = Offline::new(seed); o.ambience(false); o.strangeness(strange); o.scene(s); o.music_now(); o.render(secs) }

#[test] fn every_key_sounds_stays_clean_and_ends() {
    for key in SOUND_KEYS {
        let x = render(Sym::new(key), 10.0);
        assert_eq!(x.len(), 960_000);
        assert!(x.iter().all(|v| v.is_finite()), "{key} has NaN");
        let p = peak(&x);
        assert!(p > 0.02 && p < 0.9, "{key} peak {p}");
        assert!(x[0].abs() < 0.03 && x[1].abs() < 0.03, "{key} starts with a click");
        assert!(peak(&x[x.len() - 24_000..]) < 1e-3, "{key} never ends");
        assert!((x.iter().sum::<f32>() / x.len() as f32).abs() < 0.003, "{key} has dc");
    }
}
#[test] fn the_same_sound_twice_in_a_row_is_never_identical() {
    for key in ["dig_stone", "step_grass", "break_wood", "place_soil", "bell", "bird", "voice_mid", "howl", "eat", "splash"] {
        let mut o = Offline::dry(3); let mut prev: Option<Vec<f32>> = None; let mut distinct = std::collections::HashSet::new();
        for _ in 0..8 {
            o.play(None, Sym::new(key), 1.0, 1.0);
            let x = o.render(10.0);
            if let Some(p) = &prev { assert!(p.iter().zip(&x).any(|(a, b)| (a - b).abs() > 1e-3), "{key} repeated exactly"); }
            distinct.insert(x.iter().map(|v| (v * 1e4) as i64).fold(0i64, |a, b| a.wrapping_mul(31).wrapping_add(b)));
            prev = Some(x);
        }
        assert!(distinct.len() >= 4, "{key}: {} variations", distinct.len());
    }
}
#[test] fn unknown_keys_still_make_a_sound() {
    assert!(peak(&render(Sym::new("dig_moonrock"), 1.0)) > 0.05);
    assert!(peak(&render(Sym::new("never_heard_of_it"), 1.0)) > 0.01);
    assert!(peak(&render(Sym::NONE, 1.0)) > 0.01);
}
#[test] fn pitch_parameter_moves_the_tone() {
    let f = |p: f32| { let mut o = Offline::dry(1); o.play(None, sym!("pickup"), 1.0, p); crossings(&o.render(0.5)) };
    assert!(f(2.0) as f32 > f(1.0) as f32 * 1.5 && (f(1.0) as f32) > f(0.5) as f32 * 1.5);
}
#[test] fn sounds_pan_fade_with_distance_and_ring_in_caves() {
    let at = |x: f32, z: f32| { let mut o = Offline::dry(4); o.play(Some(Vec3::new(x, 0.0, z)), sym!("dig_wood"), 1.0, 1.0); o.render(1.0) };
    let r = at(5.0, 0.0); assert!(rms(&chan(&r, 1)) > 2.0 * rms(&chan(&r, 0)), "right");
    let l = at(-5.0, 0.0); assert!(rms(&chan(&l, 0)) > 2.0 * rms(&chan(&l, 1)), "left");
    let c = at(0.0, -5.0); assert!((rms(&chan(&c, 0)) / rms(&chan(&c, 1)) - 1.0).abs() < 0.05, "centre");
    assert!(rms(&at(0.0, -3.0)) > 1.5 * rms(&at(0.0, -15.0)) && peak(&at(0.0, -500.0)) < 1e-9, "distance");
    // turning the listener to face +X puts a sound at -Z on the left
    let mut o = Offline::dry(4); o.listener(Vec3::ZERO, std::f32::consts::FRAC_PI_2); o.play(Some(Vec3::new(0.0, 0.0, -5.0)), sym!("dig_wood"), 1.0, 1.0);
    let t = o.render(1.0); assert!(rms(&chan(&t, 0)) > 2.0 * rms(&chan(&t, 1)), "yaw");
    let tail = |cave: f32| { let mut o = Offline::new(4); o.music(false).ambience(false); o.scene(Scene { cave, ..Default::default() }); o.play(Some(Vec3::new(2.0, 0.0, -3.0)), sym!("dig_stone"), 1.0, 1.0); rms(&o.render(2.5)[48_000..]) };
    assert!(tail(1.0) > 50.0 * tail(0.0).max(1e-9), "cave tail {} vs {}", tail(1.0), tail(0.0));
}
#[test] fn volumes_and_pause() {
    let run = |f: &dyn Fn(&mut AppSettings), paused: bool| {
        let mut s = AppSettings { vol_master: 100, vol_music: 100, vol_world: 100, vol_voices: 100, vol_ui: 100, ..Default::default() }; f(&mut s);
        let mut o = Offline::new(2); o.settings(&s); o.scene(Scene { paused, ..day("home_valley") }); o.music_now();
        o.play(None, sym!("click"), 1.0, 1.0); let a = o.render(0.5);
        o.play(None, sym!("dig_stone"), 1.0, 1.0); let b = o.render(0.5);
        (peak(&a), peak(&b))
    };
    assert_eq!(run(&|s| s.vol_master = 0, false), (0.0, 0.0));
    let (ui, world) = run(&|s| { s.vol_world = 0; s.vol_music = 0; }, false); assert!(ui > 0.02 && world < 1e-4, "{ui} {world}");
    let (ui, _) = run(&|s| { s.vol_ui = 0; s.vol_music = 0; s.vol_world = 0; }, false); assert!(ui < 1e-4);
    let (_, world) = run(&|s| s.vol_music = 0, true); assert!(world < 1e-4, "paused world {world}");
    let (_, music) = run(&|s| s.vol_world = 0, true); assert!(music > 1e-4, "music keeps playing in pause");
}
#[test] fn sixty_loud_sounds_do_not_clip_and_the_pool_holds() {
    let mut o = Offline::dry(8);
    for i in 0..60 { o.play(None, Sym::new(["explode", "thunder", "bell", "law", "break_stone"][i % 5]), 2.0, 1.0); }
    let x = o.render(0.2);
    assert!(o.voices() <= engine::MAX_VOICES as u32, "{}", o.voices());
    let y = o.render(3.0);
    assert!(peak(&x) <= 0.98 && peak(&y) <= 0.98 && x.iter().chain(&y).all(|v| v.is_finite()));
    assert!(o.limiter_reduction() < 0.5);
}
#[test] fn an_overloaded_callback_sheds_voices_and_recovers() {
    let mut e = Engine::new(SR, 1, None);
    assert_eq!(e.voice_cap(), engine::MAX_VOICES);
    for _ in 0..200 { e.governor(0.2, 8192); }
    assert_eq!(e.voice_cap(), engine::MIN_VOICES); assert!(e.lite());
    let mut r = dsp::Xs::new(1);
    for _ in 0..40 { e.apply(Cmd::Play { patch: sounds::build(sounds::Snd::Bell, 0, &mut r, 1.0), at: None, gain: 1.0, seed: 3, occ: 0.0, tag: 0 }); }
    let mut buf = vec![0f32; 2048]; e.process(&mut buf);
    assert!(e.active_voices() as usize <= engine::MIN_VOICES, "{}", e.active_voices());
    for _ in 0..200 { e.governor(0.001, 8192); }
    assert_eq!(e.voice_cap(), engine::MAX_VOICES); assert!(!e.lite());
}
#[test] fn important_sounds_survive_a_crowd() {
    // a law arriving in the middle of 100 footsteps must still be heard after the steps have gone
    let mut o = Offline::dry(8);
    o.play(None, sym!("law"), 1.0, 1.0);
    for i in 0..100 { o.play(Some(Vec3::new(i as f32 * 0.1, 0.0, 2.0)), sym!("step_stone"), 1.0, 1.0); }
    let x = o.render(3.0);
    assert!(rms(&x[96_000 * 2..]) > 0.003);
}
#[test] fn offline_renders_are_deterministic() {
    let f = || { let mut o = Offline::new(5); o.scene(Scene { rain: 0.5, water_near: 0.5, night: 1.0, time: 0.7, ..day("fen") }); o.music_now(); o.play(Some(Vec3::new(1.0, 0.0, 1.0)), sym!("bell"), 1.0, 1.0); o.say(None, sym!("voice_low"), "Who goes there?", Mood::Fear); o.render(4.0) };
    assert_eq!(f(), f());
}
#[test] fn night_has_crickets_dawn_has_birds_and_caves_have_neither() {
    let cr = |s: Scene| band(&ambience_only(6, s, 20.0), 4000.0, 5000.0);
    let night = cr(Scene { time: 0.75, night: 1.0, wind: 0.05, ..day("home_valley") });
    let noon = cr(day("home_valley"));
    assert!(night > 2.5 * noon, "crickets {night} vs {noon}");
    assert!(cr(Scene { time: 0.75, night: 1.0, ..day("snowfell") }) < 0.6 * night, "no crickets in the snow");
    let birds = |s: Scene| band(&ambience_only(6, s, 30.0), 2500.0, 6500.0);
    let dawn = birds(Scene { time: 0.01, night: 0.2, wind: 0.0, ..day("paleleaf_wood") });
    let cave = birds(Scene { time: 0.01, night: 0.2, wind: 0.0, cave: 1.0, ..day("paleleaf_wood") });
    let midnight = birds(Scene { time: 0.75, night: 1.0, wind: 0.0, ..day("highcrag") });
    assert!(dawn > 3.0 * cave && dawn > 2.0 * midnight, "birds dawn {dawn} cave {cave} midnight {midnight}");
}
#[test] fn birds_hush_when_ducked() {
    let f = |duck: bool| { let mut o = Offline::new(6); o.music(false); o.scene(Scene { time: 0.01, wind: 0.0, ..day("paleleaf_wood") }); o.render(4.0); if duck { o.duck_birds(12.0); } band(&o.render(12.0)[24_000..], 2500.0, 6500.0) };
    assert!(f(true) < 0.5 * f(false), "{} {}", f(true), f(false));
}
#[test] fn weather_water_and_depth_change_the_spectrum() {
    let b = |s: Scene, lo: f32, hi: f32| band(&ambience_only(7, s, 12.0), lo, hi);
    assert!(b(Scene { rain: 1.0, ..day("home_valley") }, 5000.0, 12_000.0) > 4.0 * b(day("home_valley"), 5000.0, 12_000.0), "rain");
    assert!(b(Scene { wind: 1.0, ..day("highcrag") }, 200.0, 1500.0) > 2.5 * b(Scene { wind: 0.0, ..day("highcrag") }, 200.0, 1500.0), "wind");
    assert!(b(Scene { water_near: 1.0, ..day("home_valley") }, 600.0, 3000.0) > 2.5 * b(day("home_valley"), 600.0, 3000.0), "water");
    assert!(b(Scene { cave: 1.0, ..day("lumen_grotto") }, 50.0, 150.0) > 3.0 * b(day("home_valley"), 50.0, 150.0), "cave drone");
    assert!(b(Scene { underwater: true, rain: 1.0, ..day("shore") }, 3000.0, 12_000.0) < 0.2 * b(Scene { rain: 1.0, ..day("shore") }, 3000.0, 12_000.0), "underwater is dull");
    assert!(b(day("shore"), 150.0, 2500.0) > 1.5 * b(day("dry_steppe"), 150.0, 2500.0), "surf");
    // running water follows its source
    let mut o = Offline::new(7); o.music(false); o.water_source(Some(Vec3::new(8.0, 0.0, 0.0))); o.scene(Scene { water_near: 1.0, wind: 0.0, ..day("dry_steppe") });
    let x = o.render(6.0); assert!(rms(&chan(&x, 1)) > 1.5 * rms(&chan(&x, 0)), "weir on the right");
}
#[test] fn music_plays_rests_and_follows_the_world() {
    // starts by itself a few seconds into a world, and takes long rests
    let mut o = Offline::new(9); o.ambience(false); o.scene(day("home_valley"));
    let (mut on, mut off_after_on, mut on_again) = (false, false, false);
    let mut first = None;
    for sec in 0..600 {
        let x = o.render(1.0);
        assert!(peak(&x) < 0.9 && x.iter().all(|v| v.is_finite()));
        let p = o.music_playing();
        if p && first.is_none() { first = Some(sec); }
        if p && off_after_on { on_again = true; }
        if on && !p { off_after_on = true; }
        on |= p;
    }
    assert!(first.is_some_and(|s| s < 15), "music start {first:?}");
    assert!(off_after_on && on_again, "pieces should come and go");
    let menu = music_only(9, Scene { menu: true, ..day("home_valley") }, 0.0, 30.0);
    assert!(rms(&menu[48_000 * 2 * 4..]) > 0.005, "menu theme");
    let calm = music_only(9, day("home_valley"), 0.0, 40.0);
    let danger = music_only(9, Scene { tension: 0.95, ..day("home_valley") }, 0.0, 40.0);
    assert!(band(&danger, 40.0, 130.0) > 2.0 * band(&calm, 40.0, 130.0), "danger has a pulse");
    assert!(band(&calm, 500.0, 2000.0) > 1.5 * band(&danger, 500.0, 2000.0), "danger drops the tune");
    let differs = |a: &[f32], b: &[f32]| rms(&a.iter().zip(b).map(|(x, y)| x - y).collect::<Vec<_>>()) > 0.3 * rms(a);
    assert!(differs(&calm, &music_only(9, day("home_valley"), 1.0, 40.0)), "strangeness");
    assert!(differs(&calm, &music_only(9, Scene { time: 0.75, night: 1.0, ..day("home_valley") }, 0.0, 40.0)), "night");
    assert!(differs(&calm, &music_only(9, day("snowfell"), 0.0, 40.0)), "biome");
    assert!(differs(&calm, &music_only(9, Scene { cave: 1.0, ..day("home_valley") }, 0.0, 40.0)), "cave");
    let cave = music_only(9, Scene { cave: 1.0, ..day("home_valley") }, 0.0, 40.0);
    assert!(band(&cave, 1000.0, 4000.0) / rms(&cave) < band(&calm, 1000.0, 4000.0) / rms(&calm), "caves are lower");
}
#[test] fn creature_voices_follow_body_and_size() {
    let cry = |b: BodyPlan, size: f32| { let mut o = Offline::dry(3); o.creature(None, b, size, Call::Idle, 1.0); let x = o.render(6.0); assert!(peak(&x) > 0.03 && peak(&x) < 0.9, "{b:?} {size}: {}", peak(&x)); x };
    let all = [BodyPlan::Quadruped, BodyPlan::Biped, BodyPlan::Bird, BodyPlan::Fish, BodyPlan::Serpent, BodyPlan::Bug, BodyPlan::Blob, BodyPlan::Ray, BodyPlan::Crab, BodyPlan::Giant, BodyPlan::Person, BodyPlan::Wisp];
    for b in all {
        let (small, big) = (cry(b, 0.4), cry(b, 2.5));
        let rate = |x: &[f32]| crossings(x) as f32 / x.iter().rposition(|v| v.abs() > 2e-3).unwrap_or(1) as f32;
        if b == BodyPlan::Giant { assert!(band(&big, 20.0, 60.0) / rms(&big) > band(&small, 20.0, 60.0) / rms(&small), "giant"); }
        // hisses and clicks are noise: size shows in length there, not in pitch
        else if !matches!(b, BodyPlan::Serpent | BodyPlan::Crab) { assert!(rate(&small) > 1.15 * rate(&big), "{b:?}: bigger should be deeper ({} vs {})", rate(&small), rate(&big)); }
        for c in [Call::Alert, Call::Hurt, Call::Attack, Call::Death] { let mut o = Offline::dry(3); o.creature(None, b, 1.0, c, 1.0); let x = o.render(7.0); assert!(peak(&x) > 0.02 && peak(&x) < 0.9 && peak(&x[x.len() - 9600..]) < 1e-3, "{b:?} {c:?}"); }
    }
    assert!(crossings(&cry(BodyPlan::Bird, 1.0)[..48_000]) > 3 * crossings(&cry(BodyPlan::Giant, 1.0)[..48_000]));
}
#[test] fn villager_voices_have_their_own_pitch_and_mood() {
    let say = |v: &str, text: &str, m: Mood| { let mut o = Offline::dry(3); o.say(None, Sym::new(v), text, m); o.render(4.0) };
    let line = "The river remembers what you did.";
    let (lo, mid, hi) = (say("voice_low", line, Mood::Content), say("voice_mid", line, Mood::Content), say("voice_high", line, Mood::Content));
    let low_share = |x: &[f32]| band(x, 60.0, 180.0) / rms(x);
    assert!(low_share(&lo) > low_share(&mid) && low_share(&mid) > low_share(&hi), "{} {} {}", low_share(&lo), low_share(&mid), low_share(&hi));
    assert_eq!(say("orla", line, Mood::Content), say("orla", line, Mood::Content), "a line sounds the same each time");
    assert_ne!(say("orla", line, Mood::Content), say("tam", line, Mood::Content));
    assert!(rms(&say("orla", "Get out!", Mood::Anger)) > 1.3 * rms(&say("orla", "Get out.", Mood::Sorrow)));
    let len = |x: &[f32]| x.iter().rposition(|v| v.abs() > 1e-3).unwrap_or(0);
    assert!(len(&say("orla", "Yes.", Mood::Content)) < len(&say("orla", line, Mood::Content)), "longer lines take longer");
}
#[test] fn captions_name_the_sound_and_its_direction() {
    let mut o = Offline::dry(1); let mut caps = Vec::new();
    o.play(Some(Vec3::new(10.0, 0.0, 0.0)), sym!("bell"), 1.0, 1.0); o.captions(&mut caps);
    assert!(caps.is_empty(), "captions are off by default");
    o.settings(&AppSettings { captions: true, ..Default::default() });
    o.play(Some(Vec3::new(10.0, 0.0, 0.0)), sym!("bell"), 1.0, 1.0);
    o.play(Some(Vec3::new(10.0, 0.0, 0.0)), sym!("bell"), 1.0, 1.0);
    o.play(Some(Vec3::new(-3.0, 0.0, -3.0)), sym!("howl"), 1.0, 1.0);
    o.play(None, sym!("step_grass"), 1.0, 1.0); o.play(None, sym!("click"), 1.0, 1.0);
    o.play(Some(Vec3::new(0.0, 0.0, 900.0)), sym!("dig_stone"), 1.0, 1.0);
    o.captions(&mut caps);
    assert_eq!(caps.len(), 2, "{caps:?}");
    assert_eq!(caps[0].text, "Bell tolls"); assert!((caps[0].dir.unwrap() - std::f32::consts::FRAC_PI_2).abs() < 0.01 && (caps[0].dist - 10.0).abs() < 0.01);
    assert!(caps[1].dir.unwrap() < 0.0);
    let mut again = Vec::new(); o.captions(&mut again); assert!(again.is_empty());
}
#[test] fn bad_numbers_are_ignored() {
    let mut o = Offline::new(1);
    o.scene(Scene { time: f32::NAN, rain: f32::INFINITY, wind: -5.0, water_near: f32::NAN, cave: 9.0, night: f32::NAN, tension: f32::NAN, mood: f32::NAN, ..Default::default() });
    o.listener(Vec3::new(f32::NAN, 0.0, 0.0), f32::NAN);
    o.play(Some(Vec3::new(f32::NAN, 1.0, 1.0)), sym!("bell"), 1.0, 1.0); o.play(None, sym!("bell"), f32::NAN, f32::NAN); o.play(None, sym!("bell"), -1.0, 0.0); o.play(None, sym!("bell"), 1e9, 1e9);
    o.creature(None, BodyPlan::Giant, f32::NAN, Call::Attack, f32::INFINITY); o.say(None, Sym::NONE, "", Mood::Awe); o.strangeness(f32::NAN); o.strain(7.0); o.duck_birds(f32::NAN);
    let x = o.render(3.0);
    assert!(x.iter().all(|v| v.is_finite()) && peak(&x) <= 0.98);
}
#[test] fn the_live_engine_starts_and_stops_with_or_without_a_device() {
    let mut a = Audio::start(&AppSettings { vol_master: 0, ..Default::default() });
    a.scene(Scene { menu: true, ..Default::default() }); a.listener(Vec3::ZERO, 0.3);
    for _ in 0..600 { a.play(None, sym!("click"), 1.0, 1.0); }
    a.say(None, sym!("voice_mid"), "hello", Mood::Joy); a.creature(Some(Vec3::X), BodyPlan::Bird, 1.0, Call::Idle, 1.0);
    std::thread::sleep(std::time::Duration::from_millis(300));
    let s = a.stats();
    assert!(s.peak == 0.0 && s.cpu < 0.5, "{s:?}");
    drop(a);
}

// ---------- round two: walls, rooms, steady sources, the mix, the twelve pieces ----------
fn sur(enclosed: f32, room: f32) -> Surround { Surround { enclosed, room_size: room, ..Default::default() } }

#[test] fn walls_muffle_and_rooms_ring() {
    let hear = |occ: f32| { let mut o = Offline::dry(4); o.set_occlusion(occ); o.play(Some(Vec3::new(3.0, 0.0, -4.0)), sym!("dig_stone"), 1.0, 1.0); o.render(1.0) };
    let (open, wall) = (hear(0.0), hear(1.0));
    assert!(rms(&open) > 2.5 * rms(&wall), "walls should quieten: {} vs {}", rms(&open), rms(&wall));
    assert!(band(&open, 3000.0, 12_000.0) / rms(&open) > 2.5 * band(&wall, 3000.0, 12_000.0) / rms(&wall), "and dull");
    let tail = |s: Surround, cave: f32| { let mut o = Offline::new(4); o.music(false).ambience(false); o.scene(Scene { cave, ..Default::default() }); o.surround(s); o.play(Some(Vec3::new(2.0, 0.0, -3.0)), sym!("dig_stone"), 1.0, 1.0); let x = o.render(4.0); (rms(&x[24_000..96_000]), rms(&x[192_000..])) };
    let (field, hut, hall, cavern) = (tail(sur(0.0, 8.0), 0.0), tail(sur(1.0, 3.0), 0.0), tail(sur(1.0, 20.0), 0.0), tail(sur(1.0, 12.0), 1.0));
    assert!(hut.0 > 3.0 * field.0, "a hut rings more than a field: {hut:?} {field:?}");
    assert!(hall.1 > 5.0 * hut.1.max(1e-9), "a hall rings longer than a hut: {hall:?} {hut:?}");
    assert!(cavern.1 > 2.0 * hall.1 || cavern.1 > 1e-4, "{cavern:?}");
    // a roof keeps the weather out
    let rain = |s: Surround| { let mut o = Offline::new(7); o.music(false); o.scene(Scene { rain: 1.0, ..day("home_valley") }); o.surround(s); band(&o.render(8.0), 4000.0, 12_000.0) };
    assert!(rain(sur(0.0, 8.0)) > 1.8 * rain(sur(1.0, 4.0)), "rain under a roof");
    let snow = |snow: f32| { let mut o = Offline::new(7); o.music(false); o.scene(Scene { rain: 1.0, wind: 0.0, ..day("snowfell") }); o.surround(Surround { snow, ..Default::default() }); band(&o.render(8.0), 2000.0, 5000.0) };
    assert!(snow(0.0) > 1.5 * snow(1.0), "snow is a hush, not a patter");
    let wind = |h: f32| { let mut o = Offline::new(7); o.music(false); o.scene(Scene { wind: 0.6, ..day("home_valley") }); o.surround(Surround { height: h, ..Default::default() }); band(&o.render(10.0), 200.0, 1500.0) };
    assert!(wind(1.0) > 1.4 * wind(0.0), "more wind up high");
}
#[test] fn steady_sources_loop_in_place_and_fade() {
    for kind in EmitterKind::ALL {
        let mut o = Offline::new(3); o.music(false).ambience(false); o.scene(Scene { wind: 0.0, ..day("dry_steppe") });
        let quiet = 2e-4;
        let e = Emitter { id: 7, kind, at: Vec3::new(4.0, 0.0, 0.0), gain: 1.0, occlusion: 0.0 };
        o.emitters(&[e]);
        let x = o.render(4.0);
        assert!(x.iter().all(|v| v.is_finite()) && peak(&x) < 0.6, "{kind:?} peak {}", peak(&x));
        assert!(rms(&x[96_000..]) > 0.003, "{kind:?} should be heard: {}", rms(&x[96_000..]));
        assert!(rms(&chan(&x[96_000..], 1)) > 1.3 * rms(&chan(&x[96_000..], 0)), "{kind:?} is on the right");
        // behind walls it is fainter; far away or removed it is gone
        o.emitters(&[Emitter { occlusion: 1.0, ..e }]); o.render(2.0); let walled = rms(&o.render(2.0));
        assert!(walled < 0.6 * rms(&x[96_000..]), "{kind:?} walled {walled}");
        o.emitters(&[]); o.render(3.0); let gone = rms(&o.render(2.0));
        assert!(gone < quiet, "{kind:?} should fade out: {gone}");
        o.emitters(&[Emitter { at: Vec3::new(500.0, 0.0, 0.0), ..e }]); o.render(2.0);
        assert!(rms(&o.render(2.0)) < quiet, "{kind:?} too far to hear");
    }
    // more sources than slots: the nearest win, and shuffling the list changes nothing
    let many: Vec<Emitter> = (0..20).map(|i| Emitter { id: 100 + i, kind: EmitterKind::Fire, at: Vec3::new(2.0 + i as f32, 0.0, 0.0), gain: 1.0, occlusion: 0.0 }).collect();
    let mut rev = many.clone(); rev.reverse();
    let run = |l: &[Emitter], l2: &[Emitter]| { let mut o = Offline::new(3); o.music(false).ambience(true); o.scene(Scene { wind: 0.0, ..day("dry_steppe") }); o.emitters(l); o.render(1.0); o.emitters(l2); o.render(2.0) };
    assert_eq!(run(&many, &many), run(&many, &rev));
}
#[test] fn the_mix_makes_room_for_speech_and_big_moments() {
    let mut o = Offline::new(5); o.scene(Scene { wind: 0.5, ..day("home_valley") }); o.music_now(); o.render(3.0);
    assert!(o.ducking().0 > 0.97 && o.ducking().1 > 0.97);
    o.say(Some(Vec3::new(1.0, 0.0, -1.5)), sym!("voice_mid"), "Have you seen the river today, wanderer?", Mood::Content);
    o.render(0.5);
    let (amb, mus) = o.ducking(); assert!(amb < 0.85 && mus < 0.85, "speech should push the bed down: {amb} {mus}");
    o.render(4.0);
    assert!(o.ducking().0 > 0.95 && o.ducking().1 > 0.95, "and let it back up");
    o.play(None, sym!("law"), 1.0, 1.0); o.render(0.3);
    assert!(o.ducking().0 < 0.8, "a law arriving hushes the world: {:?}", o.ducking());
    // night is quieter than day in the same place and weather
    let bed = |time: f32, night: f32| { let mut o = Offline::new(5); o.music(false); o.scene(Scene { time, night, wind: 0.5, ..day("snowfell") }); rms(&o.render(10.0)) };
    assert!(bed(0.25, 0.0) > 1.2 * bed(0.75, 1.0), "night {} day {}", bed(0.75, 1.0), bed(0.25, 0.0));
}
#[test] fn nothing_machine_guns() {
    // the same event reported twenty times in one frame is one sound
    let mut o = Offline::dry(2);
    for _ in 0..20 { o.play(Some(Vec3::new(1.0, 0.0, -1.0)), sym!("dig_stone"), 1.0, 1.0); }
    o.render(0.01); assert_eq!(o.voices(), 1);
    // a stream of them keeps to a few voices and never repeats a shape
    let mut o = Offline::dry(2); let mut most = 0;
    for _ in 0..40 { o.play(Some(Vec3::new(1.0, 0.0, -1.0)), sym!("bell"), 1.0, 1.0); o.render(0.06); most = most.max(o.voices()); }
    assert!(most as usize <= engine::SAME_FAMILY + 1, "{most} bells at once");
    // quick repeats come in softer than the first
    let hit = |gap: f32| { let mut o = Offline::dry(2); o.play(None, sym!("dig_wood"), 1.0, 1.0); o.render(gap); o.play(None, sym!("dig_wood"), 1.0, 1.0); peak(&o.render(0.3)) };
    assert!(hit(0.06) < 0.95 * hit(0.5));
}
#[test] fn interface_keys_out_in_the_world_become_world_sounds() {
    let quiet_ui = AppSettings { vol_master: 100, vol_world: 100, vol_ui: 0, vol_music: 0, vol_voices: 100, ..Default::default() };
    let hear = |at: Option<Vec3>, key: &str| { let mut o = Offline::dry(2); o.settings(&quiet_ui); o.play(at, Sym::new(key), 1.0, 1.0); peak(&o.render(0.6)) };
    for key in ["click", "deny", "open", "close"] {
        assert!(hear(Some(Vec3::new(6.0, 0.0, 0.0)), key) > 0.004, "{key} at a machine should be a world sound");
        assert!(hear(None, key) < 1e-5 && hear(Some(Vec3::new(0.5, 0.0, 0.0)), key) < 1e-5, "{key} in the hand stays an interface sound");
    }
    assert_eq!(family("click"), "interface"); assert_eq!(family("machine_click"), "machine"); assert_eq!(family("land_stone"), "impact"); assert_eq!(family("nonsense"), "fallback");
}
#[test] fn twelve_pieces_each_their_own_and_the_world_chooses() {
    let scene_for = |p: PieceId| match p {
        PieceId::Menu => (Scene { menu: true, ..day("home_valley") }, Cue::Auto), PieceId::Dawn => (Scene { time: 0.0, ..day("home_valley") }, Cue::Auto), PieceId::Day => (day("home_valley"), Cue::Auto),
        PieceId::Dusk => (Scene { time: 0.47, ..day("home_valley") }, Cue::Auto), PieceId::Night => (Scene { time: 0.75, night: 1.0, ..day("home_valley") }, Cue::Auto), PieceId::Caves => (Scene { cave: 1.0, ..day("keening_hollows") }, Cue::Auto),
        PieceId::Snow => (day("snowfell"), Cue::Auto), PieceId::Sea => (day("shore"), Cue::Auto), PieceId::Danger => (Scene { tension: 0.9, ..day("home_valley") }, Cue::Auto), PieceId::Boss => (Scene { tension: 0.9, ..day("home_valley") }, Cue::Boss),
        PieceId::Wonder => (day("home_valley"), Cue::Wonder), PieceId::Grief => (day("home_valley"), Cue::Grief),
    };
    let mut all = Vec::new();
    for p in MUSIC_PIECES {
        let (s, cue) = scene_for(p);
        let mut o = Offline::new(9); o.ambience(false); o.music_cue(cue, 300.0); o.scene(s); o.music_now();
        let x = o.render(45.0);
        assert_eq!(o.music_piece(), p, "the world should call for {p:?}");
        assert!(x.iter().all(|v| v.is_finite()) && peak(&x) < 0.8 && rms(&x[48_000 * 2 * 5..]) > 0.004, "{p:?}: peak {} rms {}", peak(&x), rms(&x));
        all.push((p, x));
    }
    for i in 0..all.len() { for j in 0..i {
        let d = rms(&all[i].1.iter().zip(&all[j].1).map(|(a, b)| a - b).collect::<Vec<_>>());
        assert!(d > 0.5 * rms(&all[i].1).min(rms(&all[j].1)), "{:?} and {:?} are too alike", all[i].0, all[j].0);
    } }
    // a cue ends and the world's own piece returns; danger arrives at once and leaves when it is over
    let mut o = Offline::new(9); o.ambience(false); o.scene(day("home_valley")); o.music_now(); o.music_cue(Cue::Wonder, 6.0); o.render(2.0);
    assert_eq!(o.music_piece(), PieceId::Wonder); o.render(12.0); assert_eq!(o.music_piece(), PieceId::Day);
    o.scene_smooth(Scene { tension: 0.95, ..day("home_valley") }); o.render(6.0); assert_eq!(o.music_piece(), PieceId::Danger);
    o.scene_smooth(day("home_valley")); o.render(20.0); assert_ne!(o.music_piece(), PieceId::Danger);
}
#[test] fn moments_are_played_as_music() {
    for (s, key) in [(Sting::Law, "law"), (Sting::Gift, "gift"), (Sting::Sleep, "sleep"), (Sting::Wake, "wake")] {
        // the phrase sounds even while the music is resting, and the key alone is enough to call it
        let mut o = Offline::new(4); o.ambience(false); o.scene(day("home_valley")); assert!(!o.music_playing());
        o.moment(s); let x = o.render(4.0);
        assert!(band(&x, 250.0, 3000.0) > 0.004 && peak(&x) < 0.8, "{s:?}: {}", band(&x, 250.0, 3000.0));
        let with = |music: bool| { let mut o = Offline::new(4); o.ambience(false).music(music); o.scene(day("home_valley")); o.play(None, Sym::new(key), 1.0, 1.0); o.render(4.0) };
        assert!(band(&with(true), 400.0, 3000.0) > 1.3 * band(&with(false), 400.0, 3000.0), "`{key}` should bring its phrase");
    }
    for s in [Sting::Death, Sting::Discovery] { let mut o = Offline::new(4); o.ambience(false); o.scene(day("home_valley")); o.moment(s); let x = o.render(5.0); assert!(rms(&x) > 0.003 && peak(&x) < 0.8, "{s:?}"); }
}
