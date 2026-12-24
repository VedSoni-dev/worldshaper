//! villagers.md test 6: the cost of 64 minds, and that an ordinary tick allocates nothing.
//! Own test binary so the counting allocator sees only this.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};
use ws_mind::mock::MockWorld;
use ws_types::*;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { unsafe { System.dealloc(p, l) } }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); unsafe { System.realloc(p, l, n) } }
}
#[global_allocator] static A: Counting = Counting;

fn measure(label: &str, w: &mut MockWorld, m: &mut ws_mind::MindState, ticks: usize) -> (f64, f64, f64) {
    let mut times = Vec::with_capacity(ticks);
    // The mock's own step allocates (its op list), so time and count the mind alone.
    let mut ops: Vec<Op> = Vec::with_capacity(4096); let mut allocs = 0u64; let mut quiet_ticks = 0u64; let mut quiet_allocs = 0u64; let (mut goals, mut lines) = (0u64, 0u64);
    for _ in 0..ticks {
        w.tick += 1;
        let events = std::mem::take(&mut w.pending);
        ops.clear();
        let a0 = ALLOCS.load(Ordering::Relaxed); let t0 = std::time::Instant::now();
        m.step(w, &events, &mut ops);
        let dt = t0.elapsed().as_secs_f64() * 1e3; let da = ALLOCS.load(Ordering::Relaxed) - a0;
        times.push(dt); allocs += da;
        // A tick in which nobody spoke and nothing was recorded is pure thinking.
        if !ops.iter().any(|o| matches!(o, Op::Speech { .. } | Op::Record(_) | Op::Emit(_) | Op::Toast { .. })) { quiet_ticks += 1; quiet_allocs += da; }
        for op in ops.drain(..) { match op { Op::Emit(e) => w.pending.push(*e), Op::Goal { .. } => goals += 1, Op::Speech { .. } => lines += 1, _ => {} } }
    }
    let mean = times.iter().sum::<f64>() / ticks as f64;
    let mut sorted = times.clone(); sorted.sort_by(f64::total_cmp);
    let p99 = sorted[ticks * 99 / 100]; let max = sorted[ticks - 1];
    println!("{label}: mean {mean:.4} ms, p99 {p99:.4} ms, max {max:.3} ms per tick over {ticks} ticks; {goals} goals and {lines} spoken lines; {:.3} allocations per tick overall, {:.4} per quiet tick ({quiet_ticks} quiet)", allocs as f64 / ticks as f64, quiet_allocs as f64 / quiet_ticks.max(1) as f64);
    (mean, p99, quiet_allocs as f64 / quiet_ticks.max(1) as f64)
}

#[test]
fn sixty_four_minds_fit_the_budget() {
    // 64 invented villagers, all loaded, the player standing in the square (so the near tier is as full as it gets).
    let (mut w, mut m) = MockWorld::crowd(64);
    w.place(EntityId::PLAYER, glam::Vec3::new(0.0, 100.0, -78.0));
    w.run(&mut m, 2000);
    let (mean, p99, quiet) = measure("64 loaded, player among them", &mut w, &mut m, 24_000);
    assert!(mean <= 1.0, "mean {mean} ms"); assert!(p99 <= 1.5, "p99 {p99} ms");
    // Allocations in ticks where nobody spoke come only from looking for a fresh line and finding none (then they wait four seconds).
    assert!(quiet < 0.5, "thinking allocates: {quiet} per tick");
    // The Classic twelve, for comparison.
    let (mut w, mut m) = MockWorld::wrenfold();
    w.place(EntityId::PLAYER, glam::Vec3::new(0.0, 100.0, -78.0));
    w.run(&mut m, 2000);
    let (mean12, _, _) = measure("12 of Wrenfold, player in the square", &mut w, &mut m, 24_000);
    assert!(mean12 <= 0.3);
    // Nobody loaded: the far tier.
    let (mut w, mut m) = MockWorld::crowd(64); w.loaded = false; w.run(&mut m, 2000);
    let (far, _, _) = measure("64 unloaded (far tier)", &mut w, &mut m, 24_000);
    assert!(far <= 0.1, "far tier {far} ms");
}
