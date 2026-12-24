//! The worker thread of the Proving Ground. The app owns one `Prover` next to its `Ai`: requests the simulation
//! emits go in, proven results come out as `Command`s. Nothing here touches the real world, the frame or the tick.
use super::{state::MINE, Ground, Outcome};
use std::sync::{atomic::{AtomicU32, Ordering}, mpsc, Arc, Mutex};
use ws_types::*;

enum Job { World(Arc<Registry>, Vec<Law>), Ask { id: u32, words: String, draft: Box<Creation> }, Drafts { id: u32, drafts: Vec<Vec<Creation>>, laws: Vec<Law> }, Stop }
/// How the built-in draft of a forming job came out, kept so an AI answer for the same job can be compared.
struct Known { id: u32, words: String, paid: Creation, score: i32, /** AI drafts already tried */ seen: usize, retried: bool }
/// A second chance for the AI: what its first draft promised and did not do.
#[derive(Clone, Debug, PartialEq)]
pub struct Retry { pub id: u32, pub failed: Vec<String> }

/// Timings and counts, for the HUD's debug line and the tests.
#[derive(Clone, Copy, Default, Debug)]
pub struct ProverStats { pub proofs: u32, pub refused: u32, pub last_ms: f32, pub worst_ms: f32, pub total_ms: f32 }

pub struct Prover {
    tx: mpsc::Sender<Job>, rx: Mutex<mpsc::Receiver<Command>>, retry: Mutex<mpsc::Receiver<Retry>>,
    busy: Arc<AtomicU32>, stats: Arc<Mutex<ProverStats>>, ids: Mutex<Vec<u32>>, thread: Option<std::thread::JoinHandle<()>>,
}
impl Prover {
    /// One idle thread. Call `set_world` before the first request (and on every `RenderEvent::Registry`).
    pub fn start() -> Prover {
        let (tx, jobs) = mpsc::channel::<Job>(); let (out, rx) = mpsc::channel::<Command>(); let (rtx, retry) = mpsc::channel::<Retry>();
        let busy = Arc::new(AtomicU32::new(0)); let stats = Arc::new(Mutex::new(ProverStats::default()));
        let (b2, s2) = (busy.clone(), stats.clone());
        let thread = std::thread::Builder::new().name("proving".into()).spawn(move || run(jobs, out, rtx, b2, s2)).ok();
        Prover { tx, rx: Mutex::new(rx), retry: Mutex::new(retry), busy, stats, ids: Mutex::new(Vec::new()), thread }
    }
    /// This world's definitions and laws: what the pocket worlds are made of.
    pub fn set_world(&self, reg: Arc<Registry>, laws: Vec<Law>) { let _ = self.tx.send(Job::World(reg, laws)); }
    /// Hand over a request the simulation emitted (`RenderEvent::Ai`). True = it will be answered with a command
    /// from `poll`; false = not for the proving ground (dialogue, flavour, world).
    pub fn request(&self, req: &AiRequest) -> bool {
        let AiRequest::Enrich { id, words, draft } = req else { return false };
        if let Ok(mut ids) = self.ids.lock() { if ids.len() >= 64 { ids.remove(0); } ids.push(*id); }
        self.busy.fetch_add(1, Ordering::Relaxed);
        self.tx.send(Job::Ask { id: *id, words: words.clone(), draft: draft.clone() }).is_ok()
    }
    /// Every AI answer passes through here on its way to the simulation. Drafts for a job the proving ground knows
    /// are kept and proven (None); a failure for such a job is dropped (the built-in result stands); the rest is
    /// handed back untouched.
    pub fn ai_reply(&self, r: AiReply) -> Option<AiReply> {
        let known = |id: u32| self.ids.lock().map(|v| v.contains(&id)).unwrap_or(false);
        match r {
            AiReply::Enriched { id, creation } if known(id) => { self.busy.fetch_add(1, Ordering::Relaxed); let _ = self.tx.send(Job::Drafts { id, drafts: vec![vec![creation]], laws: vec![] }); None }
            AiReply::Pack { id, drafts, laws, .. } if known(id) => { self.busy.fetch_add(1, Ordering::Relaxed); let _ = self.tx.send(Job::Drafts { id, drafts, laws }); None }
            AiReply::Failed { id } if known(id) => None,
            r => Some(r),
        }
    }
    /// Proven results, to be sent to the simulation with the tick's other commands.
    pub fn poll(&self) -> Option<Command> { self.rx.lock().ok()?.try_recv().ok() }
    /// At most once per job: a second ask for the AI, with the checks its drafts failed.
    pub fn retry(&self) -> Option<Retry> { self.retry.lock().ok()?.try_recv().ok() }
    pub fn busy(&self) -> u32 { self.busy.load(Ordering::Relaxed) }
    pub fn stats(&self) -> ProverStats { self.stats.lock().map(|s| *s).unwrap_or_default() }
}
impl Drop for Prover { fn drop(&mut self) { let _ = self.tx.send(Job::Stop); if let Some(t) = self.thread.take() { let _ = t.join(); } } }

fn run(jobs: mpsc::Receiver<Job>, out: mpsc::Sender<Command>, retry: mpsc::Sender<Retry>, busy: Arc<AtomicU32>, stats: Arc<Mutex<ProverStats>>) {
    let mut ground: Option<Ground> = None; let mut known: Vec<Known> = Vec::new();
    while let Ok(job) = jobs.recv() {
        if matches!(job, Job::Stop) { break; }
        // a draft that brings the trial down must not take the thread with it: the forming job falls back to the quick check
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| one(job, &mut ground, &mut known, &out, &retry, &busy, &stats)));
        if r.is_err() { busy.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| Some(n.saturating_sub(1))).ok(); }
    }
}
fn one(job: Job, ground: &mut Option<Ground>, known: &mut Vec<Known>, out: &mpsc::Sender<Command>, retry: &mpsc::Sender<Retry>, busy: &AtomicU32, stats: &Mutex<ProverStats>) {
    let done = |o: &Outcome| { if let Ok(mut s) = stats.lock() { s.proofs += 1; if o.main.refused.is_some() { s.refused += 1; } s.last_ms = o.ms; s.worst_ms = s.worst_ms.max(o.ms); s.total_ms += o.ms; } };
    match job {
        Job::Stop => {}
        Job::World(reg, laws) => match ground.as_mut() { Some(g) => g.renew(reg, laws), None => *ground = Some(Ground::new(reg, laws)) },
        Job::Ask { id, words, draft } => {
            // with no world yet, answer with the draft as it is rather than leave the forming job waiting
            let Some(g) = ground.as_mut() else { let _ = out.send(Command::Ai(Box::new(AiReply::Pack { id, drafts: vec![vec![*draft]], laws: vec![], note: "! The proving ground was not ready: only its looks and properties were checked.\n".into() }))); busy.fetch_sub(1, Ordering::Relaxed); return };
            let o = if id & MINE != 0 {
                if let Some(w) = words.strip_prefix("tweak:") { g.gate_tweak(id, &draft, w) } else { match g.gate_drafts(id, "", &[vec![(*draft).clone()]], &[], None) { Some(o) => o, None => { busy.fetch_sub(1, Ordering::Relaxed); return } } }
            } else {
                let fused = matches!(ws_create::make::origin(&draft), Origin::Player { parents, .. } if !parents.is_empty());
                let o = if fused { g.gate_drafts(id, "", &[vec![(*draft).clone()]], &[], Some(&draft)) } else { g.gate_words(id, &words, Some(&draft)).ok().or_else(|| g.gate_drafts(id, &words, &[vec![(*draft).clone()]], &[], Some(&draft))) };
                let Some(o) = o else { busy.fetch_sub(1, Ordering::Relaxed); return };
                if known.len() >= 32 { known.remove(0); }
                known.push(Known { id, words: words.clone(), paid: (*draft).clone(), score: o.score(), seen: 0, retried: false });
                o
            };
            done(&o);
            let _ = out.send(o.command());
            busy.fetch_sub(1, Ordering::Relaxed);
        }
        Job::Drafts { id, drafts, laws } => {
            let (Some(g), Some(k)) = (ground.as_mut(), known.iter_mut().find(|k| k.id == id)) else { busy.fetch_sub(1, Ordering::Relaxed); return };
            // answers grow draft by draft: only what has not been tried yet is put on trial, with the law that came with it.
            // An answer no longer than the last one is the second attempt: a mended first draft.
            let from = if drafts.len() > k.seen { k.seen } else { 0 };
            let tag = |l: &Law, i: usize| !l.tags.iter().any(|t| t.as_str().starts_with("draft_")) || l.tags.contains(&Sym::new(&format!("draft_{i}")));
            let mended = from == 0 && k.seen > 0;
            k.seen = k.seen.max(drafts.len());
            for (i, d) in drafts.iter().enumerate().skip(from).take(3) {
                let own: Vec<Law> = laws.iter().filter(|l| tag(l, i)).cloned().collect();
                let Some(o) = g.gate_drafts(id, &k.words, std::slice::from_ref(d), &own, Some(&k.paid)) else { continue };
                done(&o);
                let failed: Vec<String> = o.main.rows.iter().filter(|r| r.promise.asked()).filter_map(|r| if let ws_create::promise::Verdict::Broken(why) = &r.first { Some(format!("{}: {why}", r.promise.text)) } else { None }).collect();
                // a richer draft replaces the built-in one only when it keeps at least as much
                if o.main.refused.is_none() && o.score() >= k.score { k.score = o.score(); let _ = out.send(o.command()); }
                if i == 0 && !mended && !failed.is_empty() && !k.retried { k.retried = true; let _ = retry.send(Retry { id, failed }); }
            }
            busy.fetch_sub(1, Ordering::Relaxed);
        }
    }
}
