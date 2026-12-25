//! The two AI threads: looking for providers, cache lookup, one call with retries, strict parsing, reply.
use crate::{cache, http::Fail, lock, pack::{self, PackRequest}, parse, prompt::{self, Kind, Prepared, Style}, provider, story::{self, Ask}, AiError, Job, ProviderTest, Route, Shared};
use std::sync::Arc;
use crossbeam_channel::{select, Receiver, RecvTimeoutError};
use std::{panic::{catch_unwind, AssertUnwindSafe}, sync::atomic::Ordering::Relaxed, time::{Duration, Instant, SystemTime}};
use ws_types::{AiProvider, AiReply, AiRequest, Creation, EntityId, Law};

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

pub(crate) fn run(shared: &Shared, first: bool, jobs: &Receiver<Job>, wake: &Receiver<()>, stop: &Receiver<()>) {
    lower_priority();
    if first { shared.load_stored_key(); look(shared); }
    loop {
        select! {
            recv(wake) -> w => { if w.is_err() { return; } look(shared); }
            recv(jobs) -> job => match job {
                Err(_) => return,
                Ok(Job::Test) => { let done = catch_unwind(AssertUnwindSafe(|| test(shared, stop))).unwrap_or(ProviderTest::Idle); *lock(&shared.test) = done; }
                Ok(Job::Pack(r)) => { shared.sync_store(); let _ = catch_unwind(AssertUnwindSafe(|| pack(shared, stop, &r, None))); shared.in_flight.fetch_sub(1, Relaxed); }
                Ok(Job::Repair { id, failed }) => {
                    let kept = lock(&shared.packs).iter().find(|k| k.request.id == id).map(|k| (k.request.clone(), k.first_text.clone()));
                    match kept { Some((r, text)) => { let _ = catch_unwind(AssertUnwindSafe(|| pack(shared, stop, &r, Some((&text, &failed))))); } None => { let _ = shared.replies.send(AiReply::Failed { id }); } }
                    shared.in_flight.fetch_sub(1, Relaxed);
                }
                Ok(Job::Ask(req)) => {
                    shared.sync_store();
                    let id = parse::request_id(&req.req);
                    // Model output is hostile input. The parser is written not to panic; if it ever does, the thread survives.
                    let reply = catch_unwind(AssertUnwindSafe(|| answer(shared, stop, &req, true))).ok().flatten();
                    match reply { Some(r) => { shared.answered.fetch_add(1, Relaxed); let _ = shared.replies.send(r); } None => { shared.failed.fetch_add(1, Relaxed); let _ = shared.replies.send(AiReply::Failed { id }); } }
                    shared.in_flight.fetch_sub(1, Relaxed);
                }
            }
        }
        if shared.needs_refresh.load(Relaxed) && !shared.closing.load(Relaxed) { look(shared); }
    }
}

/// Per attempt. A local model and an agent are slower than the API, and an agent is asked once only.
fn limits(shared: &Shared, route: &Route, kind: Kind) -> (Duration, u32) {
    let (scale, attempts) = match route { Route::Local { .. } | Route::Server { small: true, .. } => (2, shared.attempts.min(2)), Route::Agent { .. } => (3, 1), _ => (1, if kind == Kind::Dialogue { shared.attempts.min(2) } else { shared.attempts }) };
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

/// One greeting through whatever is in use, timed, never from the cache.
fn test(shared: &Shared, stop: &Receiver<()>) -> ProviderTest {
    // A provider that was only just picked is given its chance to start first.
    if shared.warming.load(Relaxed) || shared.needs_refresh.load(Relaxed) || shared.route() == Route::Off { look(shared); }
    let route = shared.route();
    let chosen = lock(&shared.chosen).0;
    let reason = |p: AiProvider| lock(&shared.available).iter().find(|r| r.0 == p).map(|r| r.2.clone()).unwrap_or_default();
    let fail = |note: String| ProviderTest::Done { ok: false, millis: 0, sample: String::new(), note };
    let (who, what) = match &route {
        Route::Off => return fail(if matches!(chosen, AiProvider::Off) { "Nothing to test: the game imagines by itself".to_owned() } else { reason(chosen) }),
        Route::ApiKey { model } | Route::Local { model } => (model.clone(), ""), Route::Server { model, .. } => (model.clone(), " on your server"),
        Route::Agent { provider, .. } => (if *provider == AiProvider::Agent { lock(&shared.agent).as_ref().map(|a| a.name.clone()).unwrap_or_else(|| "Your agent".to_owned()) } else { provider.label().to_owned() }, ""),
    };
    let req = AiRequest::Dialogue { id: 0, villager: EntityId::NONE, persona: "Maren, the miller. Dry, kind, a little tired.".into(), context: "A stranger has just walked into the village.".into(), said: "Hello!".into(), draft: "Welcome to Wrenfold. Mind the geese.".into() };
    let t = Instant::now();
    let reply = answer(shared, stop, &Ask::plain(req), false);
    let millis = t.elapsed().as_millis().min(u32::MAX as u128) as u32;
    match reply {
        Some(AiReply::Dialogue { line, .. }) => ProviderTest::Done { ok: true, millis, sample: line, note: format!("{who}{what} answered in {}.{} s", millis / 1000, millis % 1000 / 100) },
        _ => ProviderTest::Done { ok: false, millis, sample: String::new(), note: match shared.last_error.load(Relaxed) {
            1 => "It could not be reached".to_owned(), 2 => "It took too long to answer".to_owned(), 3 => if matches!(route, Route::Agent { .. }) { format!("Sign in to {who} first, then try again") } else { "The key was refused".to_owned() },
            4 => "It is busy: too many requests right now".to_owned(), 5 => "The service had an error. Try again later".to_owned(), 6 => "It refused the request. Check the model name".to_owned(),
            7 => "It answered, but not in a form the game can use".to_owned(), 8 => "It declined to answer".to_owned(),
            _ => if shared.spend_left() { "It did not answer".to_owned() } else { "Today's request limit is used up".to_owned() },
        } },
    }
}

fn answer(shared: &Shared, stop: &Receiver<()>, ask: &Ask, use_cache: bool) -> Option<AiReply> {
    let route = shared.route();
    let p = story::prepare(ask, style_of(&route)?)?;
    let mut reply = None;
    fetch(shared, stop, &route, &p, use_cache, &mut |text| { reply = story::parse(ask, text); reply.is_some() })?;
    reply
}

fn style_of(route: &Route) -> Option<Style> {
    match route { Route::Off => None, Route::Local { .. } | Route::Server { small: true, .. } => Some(Style::Small), _ => Some(Style::Full) }
}

/// Up to three drafts, one request each, every finished draft delivered at once with the ones before it.
/// `again` is the repair turn: the first draft once more, with the checks it failed.
fn pack(shared: &Shared, stop: &Receiver<()>, r: &Arc<PackRequest>, again: Option<(&str, &[String])>) {
    let route = shared.route();
    let Some(style) = style_of(&route) else { let _ = shared.replies.send(AiReply::Failed { id: r.id }); return };
    let who = match &route { Route::Agent { provider, .. } if *provider != AiProvider::Agent => provider.label().to_owned(), Route::Agent { .. } => lock(&shared.agent).as_ref().map(|a| a.name.clone()).unwrap_or_else(|| "your agent".to_owned()), Route::ApiKey { model } | Route::Local { model } | Route::Server { model, .. } => model.clone(), Route::Off => String::new() };
    let wanted = if style == Style::Small || again.is_some() { 1 } else { r.limits.drafts.clamp(1, 3) as usize };
    let (mut drafts, mut laws, mut avoid): (Vec<Vec<Creation>>, Vec<Law>, Vec<String>) = (Vec::new(), Vec::new(), Vec::new());
    let previous = again.and_then(|(text, _)| parse::first_object(text)).and_then(|t| serde_json::from_str::<serde_json::Value>(t).ok());
    for angle in 0..wanted {
        let repair = match (&previous, again) { (Some(v), Some((_, failed))) => Some((v, failed)), _ => None };
        let Some(p) = pack::prepare(r, style, angle, &avoid, repair) else { break };
        let mut built = None;
        let text = fetch(shared, stop, &route, &p, again.is_none(), &mut |text| { built = pack::build(r, style, text, drafts.len()); built.is_some() });
        let (Some(text), Some(b)) = (text, built) else { if shared.closing.load(Relaxed) { break } else { continue } };
        if again.is_none() && drafts.is_empty() {
            // remembered at once: the game may find fault with the first draft while the next is still being written
            let mut kept = lock(&shared.packs);
            kept.retain(|k| k.request.id != r.id);
            if kept.len() >= 4 { kept.remove(0); }
            kept.push(pack::Remembered { request: r.clone(), first_text: text });
        }
        avoid.extend(b.things.first().map(|c| c.name().to_owned()));
        drafts.push(b.things);
        laws.extend(b.law);
        let note = match again { Some(_) => format!("{who} tried again. {}", b.note), None => format!("{who}, draft {} of {wanted}. {}", drafts.len(), b.note) };
        shared.answered.fetch_add(1, Relaxed);
        let _ = shared.replies.send(AiReply::Pack { id: r.id, drafts: drafts.clone(), laws: laws.clone(), note: note.trim().to_owned() });
    }
    if drafts.is_empty() { shared.failed.fetch_add(1, Relaxed); let _ = shared.replies.send(AiReply::Failed { id: r.id }); }
}

/// One validated answer for a prepared request: from the cache, or from the provider in use with its retries.
/// `accept` is the strict reader; only text it accepts is returned or cached.
fn fetch(shared: &Shared, stop: &Receiver<()>, route: &Route, p: &Prepared, use_cache: bool, accept: &mut dyn FnMut(&str) -> bool) -> Option<String> {
    let (t, cache_before) = (Instant::now(), shared.from_cache.load(Relaxed));
    let out = fetch_once(shared, stop, route, p, use_cache, accept);
    note(shared, route, p.kind, out.as_deref(), shared.from_cache.load(Relaxed) != cache_before, t.elapsed());
    out
}

/// Writes one line in the activity list of the AI page.
fn note(shared: &Shared, route: &Route, kind: Kind, text: Option<&str>, cached: bool, took: Duration) {
    let source = match route { Route::Off => return, Route::ApiKey { model } | Route::Local { model } | Route::Agent { model, .. } | Route::Server { model, .. } => if model.is_empty() { "agent".to_owned() } else { model.clone() } };
    let kind = match kind { Kind::Dialogue => "Villager line", Kind::Enrich => "New thing", Kind::Flavor => "History", Kind::World => "World", Kind::Pack => "Mod pack" };
    let line = match text {
        Some(t) => gist(t),
        None => match AiError::from_u8(shared.last_error.load(Relaxed)) { AiError::BadReply => "The answer did not pass the game's checks; the built-in version is used".into(), AiError::Timeout => "Took too long; the built-in version is used".into(),
            AiError::Network => "Could not reach it".into(), AiError::Auth => "It refused the key".into(), AiError::RateLimited => "Too many requests; waiting".into(), AiError::Refused => "The model declined".into(), AiError::Server => "The server had an error".into(),
            _ => "No answer; the built-in version is used".into() },
    };
    let a = crate::AiActivity { kind, source, ok: text.is_some(), cached, millis: took.as_millis().min(u32::MAX as u128) as u32, line, at: shared.born.elapsed().as_secs() as u32 };
    let mut log = lock(&shared.activity); if log.len() >= crate::ACTIVITY_KEEP { log.pop_front(); } log.push_back(a);
}

/// The part of an answer a person wants to read: a name and its lore, the line said, a title and text. Never raw JSON.
fn gist(text: &str) -> String {
    let v = parse::first_object(text).and_then(|t| serde_json::from_str::<serde_json::Value>(t).ok());
    let get = |v: &serde_json::Value, k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_owned);
    let s = match &v {
        Some(v) => {
            let thing = v.get("things").and_then(|t| t.get(0)).or_else(|| v.get("creations").and_then(|t| t.get(0))).unwrap_or(v);
            let parts: Vec<String> = ["name", "say", "line", "title", "text", "lore", "truth"].iter().filter_map(|k| get(thing, k)).filter(|s| !s.trim().is_empty()).take(2).collect();
            if parts.is_empty() { "An answer the game accepted".to_owned() } else { parts.join(" \u{00B7} ") }
        }
        None => text.to_owned(),
    };
    ws_types::text::clean(&s, 160)
}

fn fetch_once(shared: &Shared, stop: &Receiver<()>, route: &Route, p: &Prepared, use_cache: bool, accept: &mut dyn FnMut(&str) -> bool) -> Option<String> {
    let source = match route {
        Route::Off => return None,
        Route::ApiKey { model } => format!("api:{model}"), Route::Local { model } => format!("ollama:{model}"),
        Route::Agent { provider, model, id } => format!("agent:{provider:?}:{model}:{id}"),
        Route::Server { model, id, .. } => format!("server:{id}:{model}"),
    };
    let key = cache::key(&source, p);
    let cached = if use_cache { lock(&shared.cache).get(&key, p.kind) } else { None };
    if let Some(text) = cached {
        // A cached answer goes through the same reader, so an edited cache file gains nothing.
        if accept(&text) { shared.from_cache.fetch_add(1, Relaxed); return Some(text); }
        lock(&shared.cache).remove(&key);
    }
    let (timeout, attempts) = limits(shared, route, p.kind);
    let started = Instant::now();
    for n in 0..attempts {
        if lock(&shared.open_until).is_some_and(|t| Instant::now() < t) { return None; }
        let called = match route {
            Route::Off => return None,
            Route::ApiKey { model } => { let secret = shared.key()?; if !shared.spend() { return None; } shared.http.call(&secret, &prompt::body(model, p), timeout) }
            // Nothing leaves the Mac and nothing is billed: the daily cap does not apply.
            Route::Local { model } => shared.ollama.chat(model, p, timeout),
            Route::Agent { .. } => { if !shared.spend() { return None; } ask_agent(shared, &prompt::agent_text(p), timeout) }
            Route::Server { model, capped, .. } => {
                let server = lock(&shared.server).as_ref().map(|s| s.1.clone())?;
                if *capped && !shared.spend() { return None; }
                server.call(shared.server_key().as_deref(), model, p, timeout)
            }
        };
        let fail = match called {
            Ok(text) => {
                shared.online();
                if !accept(&text) {
                    shared.set_error(AiError::BadReply);
                    if let Some(sv) = lock(&shared.server).as_ref().filter(|_| matches!(route, Route::Server { .. })) { crate::server::dump("reply failed the game's checks", &sv.1.host, &text); }
                    // A server's model is whatever the player picked; one that slips on a long reply often gets it right when asked again.
                    if matches!(route, Route::Server { .. }) && n + 1 < attempts && started.elapsed() + timeout <= timeout * 3 {
                        if let Some(sv) = lock(&shared.server).as_ref().map(|s| s.1.clone()) { sv.loosen(); }
                        continue;
                    }
                    return None;
                }
                shared.set_error(AiError::None);
                lock(&shared.cache).put(&key, p.kind, &text);
                return Some(text);
            }
            Err(f) => f,
        };
        let wait = backoff(shared.backoff_ms, n, &fail);
        if !fail.retryable() || n + 1 == attempts || started.elapsed() + wait + timeout > timeout * 3 { failed(shared, route, &fail); return None; }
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
