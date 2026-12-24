//! Single-producer single-consumer ring for commands from the main thread to the audio callback. Wait-free on both ends.
use std::cell::UnsafeCell;
use std::mem::MaybeUninit;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Inner<T> { buf: Box<[UnsafeCell<MaybeUninit<T>>]>, mask: usize, head: AtomicUsize, tail: AtomicUsize }
// Safety: one thread only writes slots between tail and head+cap, the other only reads slots between head and tail.
unsafe impl<T: Send> Sync for Inner<T> {}
unsafe impl<T: Send> Send for Inner<T> {}

pub struct Producer<T>(Arc<Inner<T>>);
pub struct Consumer<T>(Arc<Inner<T>>);

/// `cap` is rounded up to a power of two.
pub fn ring<T: Copy + Send>(cap: usize) -> (Producer<T>, Consumer<T>) {
    let cap = cap.max(2).next_power_of_two();
    let inner = Arc::new(Inner { buf: (0..cap).map(|_| UnsafeCell::new(MaybeUninit::uninit())).collect(), mask: cap - 1, head: AtomicUsize::new(0), tail: AtomicUsize::new(0) });
    (Producer(inner.clone()), Consumer(inner))
}
impl<T: Copy + Send> Producer<T> {
    /// False when the ring is full; the value is dropped.
    pub fn push(&mut self, v: T) -> bool {
        let r = &*self.0;
        let tail = r.tail.load(Ordering::Relaxed);
        if tail.wrapping_sub(r.head.load(Ordering::Acquire)) > r.mask { return false; }
        // Safety: this slot is outside the readable range until tail is published below, and there is one producer.
        unsafe { (*r.buf[tail & r.mask].get()).write(v); }
        r.tail.store(tail.wrapping_add(1), Ordering::Release);
        true
    }
    pub fn free(&self) -> usize { let r = &*self.0; r.mask + 1 - r.tail.load(Ordering::Relaxed).wrapping_sub(r.head.load(Ordering::Acquire)) }
}
impl<T: Copy + Send> Consumer<T> {
    pub fn pop(&mut self) -> Option<T> {
        let r = &*self.0;
        let head = r.head.load(Ordering::Relaxed);
        if head == r.tail.load(Ordering::Acquire) { return None; }
        // Safety: slots between head and tail were written by the producer and T is Copy.
        let v = unsafe { (*r.buf[head & r.mask].get()).assume_init() };
        r.head.store(head.wrapping_add(1), Ordering::Release);
        Some(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn order_and_overflow() {
        let (mut p, mut c) = ring::<u32>(4);
        for i in 0..4 { assert!(p.push(i)); }
        assert!(!p.push(9)); assert_eq!(p.free(), 0);
        assert_eq!(c.pop(), Some(0)); assert!(p.push(4));
        for i in 1..5 { assert_eq!(c.pop(), Some(i)); }
        assert_eq!(c.pop(), None);
    }
    #[test] fn across_threads() {
        let (mut p, mut c) = ring::<u64>(64);
        let t = std::thread::spawn(move || { let mut i = 0u64; while i < 200_000 { if p.push(i) { i += 1; } else { std::hint::spin_loop(); } } });
        let mut want = 0u64;
        while want < 200_000 { if let Some(v) = c.pop() { assert_eq!(v, want); want += 1; } }
        t.join().unwrap();
    }
}
