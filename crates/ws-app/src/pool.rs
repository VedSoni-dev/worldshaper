//! Priority worker pool for generation and meshing (performance.md 3 and 4).
//! Two "hot" workers take every priority; "cold" workers take P1..P3 and help with P0 only when it backs up.
use crate::platform::{self, Qos};
use parking_lot::{Condvar, Mutex};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::Arc;

/// Per-worker reusable memory handed to every job.
#[derive(Default)]
pub struct Scratch { pub mesh: ws_voxel::MeshScratch }

type Job = Box<dyn FnOnce(&mut Scratch) + Send + 'static>;
pub const PRIORITIES: usize = 4;
/// Queue capacity per priority. A full queue refuses; the submitter keeps the work and re-ranks later.
pub const CAPS: [usize; PRIORITIES] = [64, 512, 1024, 2048];

struct Shared {
    q: Mutex<[VecDeque<Job>; PRIORITIES]>,
    cv: Condvar,
    stop: AtomicBool,
    active_hot: AtomicUsize,
    active_cold: AtomicUsize,
    delay_ms: AtomicU32,
    busy: AtomicUsize,
    done: AtomicU64,
    lens: [AtomicUsize; PRIORITIES],
}

pub struct Pool { sh: Arc<Shared>, threads: Vec<std::thread::JoinHandle<()>>, pub hot: usize, pub cold: usize }

/// The default layout: 2 hot workers and `clamp(cores - 4, 1, 6)` cold ones.
pub fn default_layout() -> (usize, usize) {
    let cores = platform::hardware().cores() as usize;
    (2, cores.saturating_sub(4).clamp(1, 6))
}

impl Pool {
    pub fn new(hot: usize, cold: usize) -> Pool {
        let hot = hot.max(1);
        let sh = Arc::new(Shared {
            q: Mutex::new(std::array::from_fn(|i| VecDeque::with_capacity(CAPS[i]))), cv: Condvar::new(), stop: AtomicBool::new(false),
            active_hot: AtomicUsize::new(hot), active_cold: AtomicUsize::new(cold), delay_ms: AtomicU32::new(0), busy: AtomicUsize::new(0), done: AtomicU64::new(0),
            lens: std::array::from_fn(|_| AtomicUsize::new(0)),
        });
        let mut threads = Vec::new();
        for i in 0..hot + cold {
            let sh = sh.clone();
            let is_hot = i < hot;
            let ix = if is_hot { i } else { i - hot };
            let name = if is_hot { format!("ws-hot-{ix}") } else { format!("ws-cold-{ix}") };
            threads.push(platform::spawn(&name, if is_hot { Qos::Initiated } else { Qos::Utility }, move || worker(sh, is_hot, ix)));
        }
        Pool { sh, threads, hot, cold }
    }

    /// False when that priority's queue is full.
    pub fn submit(&self, pri: usize, job: impl FnOnce(&mut Scratch) + Send + 'static) -> bool {
        let pri = pri.min(PRIORITIES - 1);
        {
            let mut q = self.sh.q.lock();
            if q[pri].len() >= CAPS[pri] { return false; }
            q[pri].push_back(Box::new(job));
            self.sh.lens[pri].store(q[pri].len(), Relaxed);
        }
        self.sh.cv.notify_all();
        true
    }
    pub fn queued(&self, pri: usize) -> usize { self.sh.lens[pri.min(PRIORITIES - 1)].load(Relaxed) }
    pub fn queued_total(&self) -> usize { (0..PRIORITIES).map(|p| self.queued(p)).sum() }
    pub fn busy(&self) -> usize { self.sh.busy.load(Relaxed) }
    pub fn idle(&self) -> bool { self.queued_total() == 0 && self.busy() == 0 }
    pub fn jobs_done(&self) -> u64 { self.sh.done.load(Relaxed) }
    /// Battery mode and background throttling: how many workers of each kind may run.
    pub fn set_active(&self, hot: usize, cold: usize) {
        self.sh.active_hot.store(hot.clamp(1, self.hot), Relaxed);
        self.sh.active_cold.store(cold.min(self.cold), Relaxed);
        self.sh.cv.notify_all();
    }
    /// Test hook: sleep before every job, to prove results do not depend on worker timing.
    pub fn set_delay_ms(&self, ms: u32) { self.sh.delay_ms.store(ms, Relaxed); }
}

impl Drop for Pool {
    fn drop(&mut self) {
        self.sh.stop.store(true, Relaxed);
        { let mut q = self.sh.q.lock(); for x in q.iter_mut() { x.clear(); } }
        self.sh.cv.notify_all();
        for t in self.threads.drain(..) { let _ = t.join(); }
    }
}

fn worker(sh: Arc<Shared>, hot: bool, ix: usize) {
    let mut scratch = Scratch::default();
    loop {
        let job = {
            let mut q = sh.q.lock();
            loop {
                if sh.stop.load(Relaxed) { return; }
                let active = if hot { ix < sh.active_hot.load(Relaxed) } else { ix < sh.active_cold.load(Relaxed) };
                if active {
                    let first = if hot || q[0].len() > 2 { 0 } else { 1 };
                    let mut found = None;
                    for p in first..PRIORITIES {
                        if let Some(j) = q[p].pop_front() { sh.lens[p].store(q[p].len(), Relaxed); found = Some(j); break; }
                    }
                    if let Some(j) = found { sh.busy.fetch_add(1, Relaxed); break j; }
                }
                sh.cv.wait(&mut q);
            }
        };
        let d = sh.delay_ms.load(Relaxed);
        if d > 0 { std::thread::sleep(std::time::Duration::from_millis(d as u64)); }
        // A job that panics must not take the worker with it; jobs report their own failures.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&mut scratch)));
        sh.busy.fetch_sub(1, Relaxed);
        sh.done.fetch_add(1, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn runs_jobs_in_priority_order_and_survives_panics() {
        let pool = Pool::new(1, 0);
        let (tx, rx) = crossbeam_channel::unbounded();
        // Block the only worker so the queue fills in a known order.
        let (gate_tx, gate_rx) = crossbeam_channel::bounded::<()>(0);
        assert!(pool.submit(0, move |_| { let _ = gate_rx.recv(); }));
        for (p, name) in [(3, "c"), (1, "b"), (0, "a")] {
            let tx = tx.clone();
            assert!(pool.submit(p, move |_| { let _ = tx.send(name); }));
        }
        assert!(pool.submit(0, |_| panic!("job failure")));
        gate_tx.send(()).unwrap();
        let got: Vec<_> = (0..3).map(|_| rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap()).collect();
        assert_eq!(got, ["a", "b", "c"]);
    }
    #[test]
    fn full_queue_refuses() {
        let pool = Pool::new(1, 0);
        let (gate_tx, gate_rx) = crossbeam_channel::bounded::<()>(0);
        assert!(pool.submit(0, move |_| { let _ = gate_rx.recv(); }));
        std::thread::sleep(std::time::Duration::from_millis(50));
        let mut ok = 0;
        for _ in 0..CAPS[0] + 8 { if pool.submit(0, |_| {}) { ok += 1; } }
        assert_eq!(ok, CAPS[0]);
        gate_tx.send(()).unwrap();
    }
}
