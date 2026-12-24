//! Lock-free triple buffer: the sim publishes the newest snapshot, the renderer always reads a complete one.
//! Neither side ever waits. Slots keep their Vec capacity, so publishing does not allocate.
use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

const DIRTY: u8 = 4;

struct Shared<T> { slots: [UnsafeCell<T>; 3], /** index of the middle slot, plus DIRTY when it holds unread data */ mid: AtomicU8 }
// Each slot is touched by exactly one side at a time: the index hand-off through `mid` is the ownership transfer.
unsafe impl<T: Send> Send for Shared<T> {}
unsafe impl<T: Send> Sync for Shared<T> {}

pub struct Writer<T> { sh: Arc<Shared<T>>, back: u8 }
pub struct Reader<T> { sh: Arc<Shared<T>>, front: u8 }

pub fn triple<T: Default>() -> (Writer<T>, Reader<T>) {
    let sh = Arc::new(Shared { slots: [UnsafeCell::new(T::default()), UnsafeCell::new(T::default()), UnsafeCell::new(T::default())], mid: AtomicU8::new(1) });
    (Writer { sh: sh.clone(), back: 0 }, Reader { sh, front: 2 })
}

impl<T> Writer<T> {
    /// The slot to fill before `publish`.
    pub fn back(&mut self) -> &mut T { unsafe { &mut *self.sh.slots[self.back as usize].get() } }
    pub fn publish(&mut self) { self.back = self.sh.mid.swap(self.back | DIRTY, Ordering::AcqRel) & 3; }
}
impl<T> Reader<T> {
    /// Take the newest published value if there is one. Returns true when the front changed.
    pub fn update(&mut self) -> bool {
        if self.sh.mid.load(Ordering::Acquire) & DIRTY == 0 { return false; }
        self.front = self.sh.mid.swap(self.front, Ordering::AcqRel) & 3;
        true
    }
    pub fn get(&self) -> &T { unsafe { &*self.sh.slots[self.front as usize].get() } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn latest_wins_and_nothing_tears() {
        let (mut w, mut r) = triple::<Vec<u64>>();
        assert!(!r.update());
        let t = std::thread::spawn(move || {
            for i in 1..=20_000u64 { let b = w.back(); b.clear(); b.extend([i; 16]); w.publish(); }
        });
        let mut last = 0;
        loop {
            // asked before looking: nothing can be published after it says yes
            let done = t.is_finished();
            if r.update() {
                let v = r.get();
                assert_eq!(v.len(), 16);
                assert!(v.iter().all(|x| *x == v[0]), "torn snapshot");
                assert!(v[0] > last, "went backwards");
                last = v[0];
                if last == 20_000 { break; }
            } else if done { break; }
        }
        t.join().unwrap();
        assert_eq!(last, 20_000);
    }
}
