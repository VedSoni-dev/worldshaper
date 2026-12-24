//! Counting allocator. Tracks live bytes and counts allocations made inside "hot" scopes
//! (the sim tick and the frame), so benchmarks can prove the hot paths do not allocate.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

pub struct CountingAlloc;

static LIVE: AtomicU64 = AtomicU64::new(0);
static COUNT: AtomicU64 = AtomicU64::new(0);

thread_local! {
    static HOT_DEPTH: Cell<u32> = const { Cell::new(0) };
    static HOT_ALLOCS: Cell<u64> = const { Cell::new(0) };
}

#[inline]
fn note() {
    COUNT.fetch_add(1, Relaxed);
    // `try_with` because allocations also happen while a thread is being torn down.
    let _ = HOT_DEPTH.try_with(|d| {
        if d.get() > 0 {
            let _ = HOT_ALLOCS.try_with(|a| a.set(a.get() + 1));
        }
    });
}

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        note();
        LIVE.fetch_add(l.size() as u64, Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Relaxed);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        note();
        LIVE.fetch_add(l.size() as u64, Relaxed);
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        note();
        LIVE.fetch_add(new as u64, Relaxed);
        LIVE.fetch_sub(l.size() as u64, Relaxed);
        unsafe { System.realloc(p, l, new) }
    }
}

/// Bytes currently allocated through the Rust allocator (not GPU memory).
pub fn live_bytes() -> u64 { LIVE.load(Relaxed) }
/// Allocations since process start, all threads.
pub fn total_allocs() -> u64 { COUNT.load(Relaxed) }

/// While alive, allocations on this thread are counted as hot.
pub struct HotScope(());
impl HotScope {
    pub fn enter() -> HotScope { HOT_DEPTH.with(|d| d.set(d.get() + 1)); HotScope(()) }
}
impl Drop for HotScope {
    fn drop(&mut self) { HOT_DEPTH.with(|d| d.set(d.get().saturating_sub(1))); }
}
/// Hot allocations made by this thread since the last call.
pub fn take_hot_allocs() -> u64 { HOT_ALLOCS.with(|a| a.replace(0)) }
