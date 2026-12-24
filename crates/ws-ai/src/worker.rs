//! The two AI threads: looking for providers, cache lookup, one call with retries, strict parsing, reply.
use crate::{cache, http::Fail, lock, parse, prompt::{self, Kind, Style}, provider, AiError, Route, Shared};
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
#[cfg(windows)]
use crate::platform_windows::lower_priority;
#[cfg(not(any(target_os = "macos", windows)))]
fn lower_priority() {}

fn look(shared: &Shared) {
    shared.sync_store();
    // Hostile or broken children must not take the thread down with them.
    let _ = catch_unwind(AssertUnwindSafe(|| provider::refresh(shared)));
}

pub(crate) fn run(shared: &Shared, first: bool, jobs: &Receiver<AiRequest>, wake: &Receiver<()>, stop: &Receiver<()>) {
    lower_priority();
    if first { shared.load_stored_key(); look(shared); }
    loop {
        select! {
            recv(wake) -> w => { if w.is_err() { return; } look(shared); }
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
        if shared.needs_refresh.load(Relaxed) && !shared.closing.load(Relaxed) { look(shared); }
    }
}

/// Per attempt. A local model and an agent are slower than the API, and an agent is asked once only.
fn limits(shared: &Shared, route: &Route, kind: Kind) -> (Duration, u32) {
    let (scale, attempts) = match route { Route::Local { .. } => (2, shared.attempts.min(2)), Route::Agent { .. } => (3, 1), _ => (1, if kind == Kind::Dialogue { shared.attempts.min(2) } else { shared.attempts }) };
    (Duration::from_millis(shared.timeout_ms.unwrap_or(kind.timeout_ms() * scale)), attempts)
}

fn ask_agent(shared: &Shared, text: &str, timeout: Duration) -> Result<String, Fail> {
    if !shared.agent_ready.load(Relaxed) { return Err(Fail::NotReady); }
    let mut slot = lock(&shared.agent);
    let Some(agent) = slot.as_mut() else { return Err(Fail::NotReady) };
    let out = agent.prompt(text, timeout);
    // An agent that was killed (timeout, tool use, crash) is started again before the next request.
    if agent.dead() { *slot = None; shared.agent_pid.store(0, Relaxed); shared.agent_ready.store(false, Relaxed); shared.needs_refresh.store(true, Relaxed); }
    out
}

fn answer(shared: &Shared, stop: &Receiver<()>, req: &AiRequest) -> Option<AiReply> {
    let route = shared.route();
    let (style, source) = match &route {
        Route::Off => return None,
        Route::ApiKey { model } => (Style::Full, format!("api:{model}")), Route::Local { model } => (Style::Small, format!("ollama:{model}")),
        Route::Agent { provider, model } => (Style::Full, format!("agent:{provider:?}:{model}")),
    };
    let p = prompt::prepare(req, style)?;
    let key = cache::key(&source, &p);
    let cached = lock(&shared.cache).get(&key, p.kind);
    if let Some(text) = cached {
        // A cached answer goes through the same parser, so an edited cache file gains nothing.
        if let Some(r) = parse::parse(req, &text) { shared.from_cache.fetch_add(1, Relaxed); return Some(r); }
        lock(&shared.cache).remove(&key);
    }
    let (timeout, attempts) = limits(shared, &route, p.kind);
    let started = Instant::now();
    for n in 0..attempts {
        if lock(&shared.open_until).is_some_and(|t| Instant::now() < t) { return None; }
        let called = match &route {
            Route::Off => return None,
            Route::ApiKey { model } => { let secret = shared.key()?; if !shared.spend() { return None; } shared.http.call(&secret, &prompt::body(model, &p), timeout) }
            // Nothing leaves the Mac and nothing is billed: the daily cap does not apply.
            Route::Local { model } => shared.ollama.chat(model, &p, timeout),
            Route::Agent { .. } => { if !shared.spend() { return None; } ask_agent(shared, &prompt::agent_text(&p), timeout) }
        };
        let fail = match called {
            Ok(text) => {
                shared.online();
                let reply = parse::parse(req, &text);
                match &reply { Some(_) => { shared.set_error(AiError::None); lock(&shared.cache).put(&key, p.kind, &text); } None => shared.set_error(AiError::BadReply) }
                return reply;
            }
            Err(f) => f,
        };
        let wait = backoff(shared.backoff_ms, n, &fail);
        if !fail.retryable() || n + 1 == attempts || started.elapsed() + wait + timeout > timeout * 3 { failed(shared, &route, &fail); return None; }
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

fn failed(shared: &Shared, route: &Route, fail: &Fail) {
    shared.set_error(fail.class());
    log::warn!("ai: request failed ({:?})", fail.class());
    if !fail.is_outage() { return; }
    // While the service is unreachable, requests fail at once instead of each waiting out a timeout.
    shared.offline.store(true, Relaxed);
    let n = shared.outages.fetch_add(1, Relaxed).min(5);
    let pause = match fail {
        Fail::Status { code: 401 | 403, .. } | Fail::Auth => AUTH_COOLOFF.min(Duration::from_millis(shared.cooloff_ms.saturating_mul(120))),
        Fail::Status { retry_after: Some(d), .. } => (*d).min(COOLOFF_MAX),
        _ => Duration::from_millis(shared.cooloff_ms.saturating_mul(1 << n)).min(COOLOFF_MAX),
    };
    *lock(&shared.open_until) = Some(Instant::now() + pause);
    // A local server that went away or an agent that died: look again, so `Auto` can fall back and an agent is restarted.
    if !matches!(route, Route::ApiKey { .. }) { shared.needs_refresh.store(true, Relaxed); }
}
