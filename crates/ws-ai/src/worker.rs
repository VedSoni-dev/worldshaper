//! The two AI threads: cache lookup, one HTTP call with retries, strict parsing, reply.
use crate::{cache, http::Fail, lock, parse, prompt::{self, Kind}, AiError, Shared};
use crossbeam_channel::{select, Receiver, RecvTimeoutError};
use std::{panic::{catch_unwind, AssertUnwindSafe}, sync::atomic::Ordering::Relaxed, time::{Duration, Instant, SystemTime}};
use ws_types::{AiReply, AiRequest};

const COOLOFF_MAX: Duration = Duration::from_secs(120);
const AUTH_COOLOFF: Duration = Duration::from_secs(600);
const RETRY_AFTER_MAX: Duration = Duration::from_secs(5);

#[cfg(target_os = "macos")]
fn lower_priority() {
    // SAFETY: sets the scheduling class of the calling thread only; no pointers are involved.
    unsafe { libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_UTILITY, 0); }
}
#[cfg(not(target_os = "macos"))]
fn lower_priority() {}

pub(crate) fn run(shared: &Shared, first: bool, jobs: &Receiver<AiRequest>, wake: &Receiver<()>, stop: &Receiver<()>) {
    lower_priority();
    if first { shared.load_stored_key(); }
    loop {
        select! {
            recv(wake) -> w => { if w.is_err() { return; } shared.sync_store(); }
            recv(jobs) -> job => {
                let Ok(req) = job else { return };
                shared.sync_store();
                let id = parse::request_id(&req);
                // Model output is hostile input. The parser is written not to panic; if it ever does, the thread survives.
                let reply = catch_unwind(AssertUnwindSafe(|| answer(shared, stop, &req))).ok().flatten();
                match reply { Some(r) => { shared.answered.fetch_add(1, Relaxed); let _ = shared.replies.send(r); } None => { shared.failed.fetch_add(1, Relaxed); let _ = shared.replies.send(AiReply::Failed { id }); } }
                shared.in_flight.fetch_sub(1, Relaxed);
            }
        }
    }
}

fn answer(shared: &Shared, stop: &Receiver<()>, req: &AiRequest) -> Option<AiReply> {
    let p = prompt::prepare(req)?;
    let key = cache::key(&shared.model, &p);
    let cached = lock(&shared.cache).get(&key, p.kind);
    if let Some(text) = cached {
        // A cached answer goes through the same parser, so an edited cache file gains nothing.
        if let Some(r) = parse::parse(req, &text) { shared.from_cache.fetch_add(1, Relaxed); return Some(r); }
        lock(&shared.cache).remove(&key);
    }
    let body = prompt::body(&shared.model, &p);
    let timeout = Duration::from_millis(shared.timeout_ms.unwrap_or(p.kind.timeout_ms()));
    let attempts = if p.kind == Kind::Dialogue { shared.attempts.min(2) } else { shared.attempts };
    let started = Instant::now();
    for n in 0..attempts {
        let secret = shared.key()?;
        if lock(&shared.open_until).is_some_and(|t| Instant::now() < t) { return None; }
        if !shared.spend() { return None; }
        let fail = match shared.http.call(&secret, &body, timeout) {
            Ok(text) => {
                shared.online();
                let reply = parse::parse(req, &text);
                match &reply { Some(_) => { shared.set_error(AiError::None); lock(&shared.cache).put(&key, p.kind, &text); } None => shared.set_error(AiError::BadReply) }
                return reply;
            }
            Err(f) => f,
        };
        let wait = backoff(shared.backoff_ms, n, &fail);
        if !fail.retryable() || n + 1 == attempts || started.elapsed() + wait + timeout > timeout * 3 { failed(shared, &fail); return None; }
        // Sleeps until the next try, or returns at once when the game is shutting down.
        if stop.recv_timeout(wait) != Err(RecvTimeoutError::Timeout) { return None; }
    }
    None
}

fn backoff(base_ms: u64, attempt: u32, fail: &Fail) -> Duration {
    let base = base_ms.saturating_mul(3u64.saturating_pow(attempt));
    let jitter = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.subsec_nanos() as u64).unwrap_or(0) % (base / 4 + 1);
    let asked = match fail { Fail::Status { retry_after: Some(d), .. } => (*d).min(RETRY_AFTER_MAX), _ => Duration::ZERO };
    Duration::from_millis(base + jitter).max(asked)
}

fn failed(shared: &Shared, fail: &Fail) {
    shared.set_error(fail.class());
    log::warn!("ai: request failed ({:?})", fail.class());
    if !fail.is_outage() { return; }
    // While the service is unreachable, requests fail at once instead of each waiting out a timeout.
    shared.offline.store(true, Relaxed);
    let n = shared.outages.fetch_add(1, Relaxed).min(5);
    let pause = match fail {
        Fail::Status { code: 401 | 403, .. } => AUTH_COOLOFF.min(Duration::from_millis(shared.cooloff_ms.saturating_mul(120))),
        Fail::Status { retry_after: Some(d), .. } => (*d).min(COOLOFF_MAX),
        _ => Duration::from_millis(shared.cooloff_ms.saturating_mul(1 << n)).min(COOLOFF_MAX),
    };
    *lock(&shared.open_until) = Some(Instant::now() + pause);
}
