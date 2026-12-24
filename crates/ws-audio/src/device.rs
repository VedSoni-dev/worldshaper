//! Owns the output stream on its own thread, so `Audio` stays `Send` and a lost device is reopened quietly.
use crate::engine::{Engine, SharedStats};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::{Receiver, RecvTimeoutError};
use std::cell::UnsafeCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub struct Shared { engine: UnsafeCell<Box<Engine>>, busy: AtomicBool, broken: AtomicBool, pub stats: SharedStats }
// Safety: `engine` is only touched while `busy` is held (see `with`), by the callback or by the device thread, never both.
unsafe impl Sync for Shared {}
unsafe impl Send for Shared {}
impl Shared {
    pub fn new(engine: Box<Engine>) -> Arc<Shared> { Arc::new(Shared { engine: UnsafeCell::new(engine), busy: AtomicBool::new(false), broken: AtomicBool::new(false), stats: SharedStats::default() }) }
    /// Runs `f` on the engine unless the other side has it. Never waits.
    fn with<R>(&self, f: impl FnOnce(&mut Engine) -> R) -> Option<R> {
        if self.busy.swap(true, Ordering::Acquire) { return None; }
        // Safety: the flag gives exclusive access until it is cleared below.
        let r = f(unsafe { &mut *self.engine.get() });
        self.busy.store(false, Ordering::Release);
        Some(r)
    }
}

fn open(shared: &Arc<Shared>) -> Option<cpal::Stream> {
    let device = cpal::default_host().default_output_device()?;
    let cfg = device.default_output_config().ok()?;
    let rate = cfg.sample_rate() as f32;
    let channels = cfg.channels() as usize;
    if channels == 0 || !(8_000.0..=384_000.0).contains(&rate) { return None; }
    // the old stream is gone, so the callback is not running: safe to rebuild rate-dependent state here
    shared.with(|e| e.set_rate(rate))?;
    let (sh, sh2) = (shared.clone(), shared.clone());
    let mut load = 0f32;
    let stream = device.build_output_stream(
        cfg.config(),
        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
            let t0 = Instant::now();
            let frames = (data.len() / channels).max(1) as f32;
            let prev = load;
            if sh.with(|e| { e.governor(prev, frames as usize); e.process_device(data, channels, &sh.stats) }).is_none() { data.fill(0.0); return; }
            load += (t0.elapsed().as_secs_f32() / (frames / rate) - load) * 0.05;
            sh.stats.load.store(load.to_bits(), Ordering::Relaxed);
            sh.stats.frames.store(frames as u32, Ordering::Relaxed);
        },
        move |err: cpal::Error| {
            if !matches!(err.kind(), cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied) { sh2.broken.store(true, Ordering::Relaxed); }
        },
        None,
    ).ok()?;
    stream.play().ok()?;
    shared.stats.rate.store(rate as u32, Ordering::Relaxed);
    Some(stream)
}

/// Runs until `stop` is dropped or signalled.
pub fn run(shared: Arc<Shared>, stop: Receiver<()>) {
    let mut stream: Option<cpal::Stream> = None;
    let mut next_try = Instant::now();
    let mut warned = false;
    loop {
        if shared.broken.swap(false, Ordering::Relaxed) { stream = None; log::warn!("audio device lost, reopening"); next_try = Instant::now() + Duration::from_millis(300); }
        if stream.is_none() {
            shared.stats.running.store(false, Ordering::Relaxed);
            shared.with(|e| e.discard_pending());
            if Instant::now() >= next_try {
                stream = open(&shared);
                next_try = Instant::now() + Duration::from_secs(2);
                match &stream {
                    Some(_) => { shared.stats.running.store(true, Ordering::Relaxed); log::info!("audio running at {} Hz", shared.stats.rate.load(Ordering::Relaxed)); warned = false; }
                    None if !warned => { warned = true; log::warn!("no audio output device, running silently"); }
                    None => {}
                }
            }
        }
        match stop.recv_timeout(Duration::from_millis(if stream.is_some() { 400 } else { 100 })) {
            Err(RecvTimeoutError::Timeout) => {}
            _ => break,
        }
    }
    drop(stream);
    shared.stats.running.store(false, Ordering::Relaxed);
}
