//! The audio callback must never touch the heap. This runs the same engine code offline under a counting allocator.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};
use ws_audio::{Call, Offline, Scene};
use ws_types::{BodyPlan, Mood, Sym, glam::Vec3};

thread_local! { static WATCH: Cell<bool> = const { Cell::new(false) }; }
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
struct Counting;
// Safety: defers to the system allocator; only counts.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if WATCH.with(|w| w.get()) { ALLOCS.fetch_add(1, Ordering::Relaxed); }
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { unsafe { System.dealloc(p, l) } }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if WATCH.with(|w| w.get()) { ALLOCS.fetch_add(1, Ordering::Relaxed); }
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator] static A: Counting = Counting;

#[test] fn mixing_never_allocates() {
    let keys: Vec<Sym> = ws_audio::SOUND_KEYS.iter().map(|k| Sym::new(k)).collect();
    let mut o = Offline::new(1);
    let busy = Scene { time: 0.75, night: 1.0, rain: 0.8, wind: 0.8, water_near: 1.0, cave: 0.3, tension: 0.7, mood: 100.0, biome: Sym::new("fen"), ..Default::default() };
    let calm = Scene { time: 0.01, mood: 100.0, biome: Sym::new("paleleaf_wood"), ..Default::default() };
    o.scene(busy); o.scene(calm); o.music_now();
    for k in &keys { o.play(None, *k, 0.2, 1.0); }
    o.say(None, Sym::new("orla"), "warm up", Mood::Joy);
    let mut buf = vec![0f32; 512 * 2];
    o.render_into(&mut buf);
    WATCH.with(|w| w.set(true));
    for i in 0..3000usize {
        // everything the game does per frame, including the main-thread half, stays off the heap once warm
        if i % 3 == 0 { o.play(Some(Vec3::new((i % 11) as f32 - 5.0, 0.0, -3.0)), keys[i / 3 % keys.len()], 0.5, 1.0 + (i % 4) as f32 * 0.1); }
        if i % 50 == 0 { o.creature(Some(Vec3::X), [BodyPlan::Giant, BodyPlan::Bird, BodyPlan::Wisp][i / 50 % 3], 1.0, Call::Alert, 1.0); o.say(None, Sym::new("orla"), "Is that so?", Mood::Curiosity); }
        if i % 200 == 0 { o.scene_smooth(if i % 400 == 0 { busy } else { calm }); o.strangeness((i % 7) as f32 / 7.0); o.duck_birds(1.0); }
        o.listener(Vec3::new(i as f32 * 0.01, 0.0, 0.0), i as f32 * 0.01);
        o.render_into(&mut buf);
    }
    WATCH.with(|w| w.set(false));
    assert_eq!(ALLOCS.load(Ordering::Relaxed), 0);
    assert!(buf.iter().all(|v| v.is_finite()));
}
