//! A world driven on the calling thread, as fast as it will go: no window, no clock.
//! Columns are generated on the worker pool but handed to the sim in the order the sim asked for them,
//! every tick, so the result does not depend on how fast the workers are.
use crate::colgen::ColumnSource;
use crate::platform::now_ns;
use crate::pool::Pool;
use crossbeam_channel::{unbounded, Receiver, Sender};
use rustc_hash::FxHashMap;
use std::sync::Arc;
use ws_gen::Generator;
use ws_sim::{VoxelEvent, World};
use ws_types::*;
use ws_voxel::Column;

#[derive(Clone, Debug)]
pub struct Note { pub tick: u64, pub title: String, pub text: String }

pub struct SyncWorld {
    pub world: World, pub generator: Arc<Generator>, pub registry: Arc<Registry>, pub snap: Snapshot, pub pool: Arc<Pool>,
    source: Arc<ColumnSource>, want: Vec<ColumnPos>, got: FxHashMap<ColumnPos, Column>, tx: Sender<(ColumnPos, Option<Column>)>, rx: Receiver<(ColumnPos, Option<Column>)>,
    vox: Vec<VoxelEvent>, rev: Vec<RenderEvent>, replies: Vec<Command>, cmds: Vec<Command>,
    pub toasts: Vec<Note>, pub bubbles: u64, pub fx: u64, pub sounds: u64, pub forming: u64, pub ai_requests: u64, pub deaths: u64, pub section_events: u64, pub columns: u64, pub columns_gone: u64,
    pub tick_ms: Vec<f32>, pub gen_ms: f64,
}

impl SyncWorld {
    pub fn new(mut settings: WorldSettings, profile: &PlayerProfile, pool: Arc<Pool>) -> SyncWorld {
        settings.sanitize();
        let world = World::new(settings, profile);
        let registry = world.registry().clone();
        let generator = Arc::new(Generator::new(world.settings(), registry.clone()));
        let source = Arc::new(ColumnSource { generator: generator.clone(), store: None, overlay: Default::default() });
        let (tx, rx) = unbounded();
        let mut w = SyncWorld { world, generator, registry, snap: Snapshot::default(), pool, source, want: Vec::with_capacity(512), got: FxHashMap::default(), tx, rx, vox: Vec::new(), rev: Vec::new(), replies: Vec::new(), cmds: Vec::with_capacity(64),
            toasts: Vec::new(), bubbles: 0, fx: 0, sounds: 0, forming: 0, ai_requests: 0, deaths: 0, section_events: 0, columns: 0, columns_gone: 0, tick_ms: Vec::new(), gen_ms: 0.0 };
        w.feed();
        w.world.snapshot(&mut w.snap);
        w
    }

    /// Generate everything the sim asks for and provide it in the sim's own order.
    pub fn feed(&mut self) {
        let t0 = now_ns();
        for _ in 0..64 {
            self.world.wanted(&mut self.want);
            if self.want.is_empty() { break; }
            let mut sent = 0;
            for &pos in &self.want {
                // A full queue only means "later": wait for room. The order results arrive in does not matter.
                while self.pool.queued(1) >= crate::pool::CAPS[1] - 1 { std::thread::sleep(std::time::Duration::from_micros(200)); }
                let (src, reg, tx) = (self.source.clone(), self.registry.clone(), self.tx.clone());
                if self.pool.submit(1, move |_| { let col = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| src.build(pos, &reg))).ok(); let _ = tx.send((pos, col)); }) { sent += 1; }
            }
            for _ in 0..sent { if let Ok((p, c)) = self.rx.recv() { self.got.insert(p, c.unwrap_or_else(|| Column::empty(p))); } }
            for i in 0..self.want.len() { if let Some(c) = self.got.remove(&self.want[i]) { self.world.provide(c); self.columns += 1; } }
            self.got.clear();
            if self.world.ready() { break; }
        }
        self.gen_ms += (now_ns() - t0) as f64 / 1e6;
    }
    /// One tick with these commands. Returns the tick's own duration in ms (generation excluded).
    pub fn tick(&mut self, cmds: &[Command]) -> f32 {
        self.feed();
        self.cmds.clear();
        self.cmds.append(&mut self.replies);
        self.cmds.extend_from_slice(cmds);
        let t0 = now_ns();
        self.world.advance(&self.cmds);
        let ms = (now_ns() - t0) as f32 / 1e6;
        self.tick_ms.push(ms);
        self.world.snapshot(&mut self.snap);
        self.vox.clear(); self.world.voxel_events(&mut self.vox);
        for e in self.vox.drain(..) { match e { VoxelEvent::Section { .. } => self.section_events += 1, VoxelEvent::ColumnGone(_) => self.columns_gone += 1 } }
        self.rev.clear(); self.world.render_events(&mut self.rev);
        let tick = self.snap.tick;
        for e in self.rev.drain(..) {
            match e {
                RenderEvent::Toast { title, text, .. } => if self.toasts.len() < 4096 { self.toasts.push(Note { tick, title, text }) },
                RenderEvent::Bubble { .. } => self.bubbles += 1,
                RenderEvent::Fx { .. } | RenderEvent::Ripple { .. } | RenderEvent::Shake { .. } => self.fx += 1,
                RenderEvent::Sound { .. } => self.sounds += 1,
                RenderEvent::Forming { .. } => self.forming += 1,
                RenderEvent::Died => self.deaths += 1,
                RenderEvent::Registry(r) => self.registry = r,
                // No AI in headless runs: every request is refused at once, so runs are repeatable.
                RenderEvent::Ai(req) => { self.ai_requests += 1; let id = match *req { AiRequest::Enrich { id, .. } | AiRequest::Dialogue { id, .. } | AiRequest::Flavor { id, .. } | AiRequest::WorldFromWords { id, .. } => id }; self.replies.push(Command::Ai(Box::new(AiReply::Failed { id }))); }
                RenderEvent::People(_) | RenderEvent::Saved => {}
            }
        }
        if tick.is_multiple_of(600) { let _ = self.world.take_dirty(); }
        ms
    }
}
