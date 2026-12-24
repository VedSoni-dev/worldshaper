//! Optional AI on two background threads. The game never waits for it: every request already has a procedural
//! answer in play, and what comes back is data that the simulation validates like any import.
//! How it works, how to tune it and what it does not do: docs/build/ai.md.
mod cache;
mod http;
mod parse;
mod prompt;
mod secret;
mod worker;
#[cfg(test)]
mod tests;

pub use secret::{KeySource, Secret, KEYCHAIN_ACCOUNT, KEYCHAIN_SERVICE};

use crossbeam_channel::{bounded, unbounded, Receiver, Sender};
use secret::{KeyStore, SharedSecret};
use std::{path::PathBuf, sync::{atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering::Relaxed}, Arc, Mutex, MutexGuard, RwLock}, time::{Duration, Instant}};
use ws_types::*;

pub const DEFAULT_MODEL: &str = "claude-haiku-5-5";
pub const DEFAULT_BASE_URL: &str = "https://api.anthropic.com";
/// Environment: the key, an alternative endpoint (https, or http on this machine for tests), and the requests allowed per day.
pub const KEY_ENV: &str = "GAME_AI_KEY";
pub const BASE_URL_ENV: &str = "GAME_AI_BASE_URL";
pub const DAILY_CAP_ENV: &str = "GAME_AI_DAILY_CAP";
pub const DEFAULT_DAILY_CAP: u32 = 500;
/// performance.md `ai_req_q`: a request that does not fit is refused at once.
pub const QUEUE: usize = 16;
/// fusion.md 7.
pub const CACHE_ENTRIES: usize = 2000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AiStatus { NoKey, Ready, Busy(u8), Offline, Capped }

/// Why the most recent request failed, for the options screen's status line. Never contains request or response text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum AiError { None = 0, Network, Timeout, /** The service refused the key. */ Auth, RateLimited, Server, /** The service refused the request itself. */ Rejected, /** The answer did not pass validation. */ BadReply, Refused, /** The key works for this run but could not be saved to the Keychain. */ KeyNotSaved }
impl AiError {
    fn from_u8(v: u8) -> AiError { [AiError::None, AiError::Network, AiError::Timeout, AiError::Auth, AiError::RateLimited, AiError::Server, AiError::Rejected, AiError::BadReply, AiError::Refused, AiError::KeyNotSaved].get(v as usize).copied().unwrap_or(AiError::None) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct AiStats { /** Requests sent to the service today (UTC), retries included. */ pub sent_today: u32, pub daily_cap: u32, /** Since start. */ pub answered: u32, pub from_cache: u32, pub failed: u32 }

pub(crate) struct Config {
    pub model: String, pub cache_dir: PathBuf, pub base_url: String, pub key: Option<Secret>, pub store: Box<dyn KeyStore>,
    pub daily_cap: u32, pub cache_entries: usize, pub attempts: u32, pub backoff_ms: u64, /** First pause after an outage; doubles up to two minutes. */ pub cooloff_ms: u64,
    /** Test override of the per-kind timeouts. */ pub timeout_ms: Option<u64>,
}

impl Config {
    /// `var` is the environment, passed in so tests never touch the real one.
    pub fn from_env(model: &str, cache_dir: PathBuf, var: &dyn Fn(&str) -> Option<String>) -> Config {
        let model = model.trim();
        let model_ok = !model.is_empty() && model.len() <= 64 && model.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b':' | b'@'));
        let base_url = match var(BASE_URL_ENV) {
            Some(u) if http::valid_base_url(u.trim()) => u.trim().trim_end_matches('/').to_owned(),
            Some(_) => { log::warn!("{BASE_URL_ENV} ignored: it must be https, or http on this machine"); DEFAULT_BASE_URL.to_owned() }
            None => DEFAULT_BASE_URL.to_owned(),
        };
        Config {
            model: if model_ok { model.to_owned() } else { DEFAULT_MODEL.to_owned() }, cache_dir, base_url,
            key: var(KEY_ENV).and_then(|k| Secret::parse(&k).ok()), store: secret::system_store(),
            daily_cap: var(DAILY_CAP_ENV).and_then(|v| v.trim().parse().ok()).unwrap_or(DEFAULT_DAILY_CAP),
            cache_entries: CACHE_ENTRIES, attempts: 3, backoff_ms: 400, cooloff_ms: 5000, timeout_ms: None,
        }
    }
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

pub(crate) struct Shared {
    pub model: String, pub attempts: u32, pub backoff_ms: u64, pub cooloff_ms: u64, pub timeout_ms: Option<u64>,
    pub http: http::Http,
    key: RwLock<Option<SharedSecret>>, key_source: AtomicU8,
    /// The Keychain is only touched on the AI threads (or at shutdown): `store_dirty` asks for the stored key to be made equal to the one in memory.
    pub store: Mutex<Box<dyn KeyStore>>, pub store_dirty: AtomicBool,
    pub in_flight: AtomicU32, pub offline: AtomicBool, pub outages: AtomicU32, pub open_until: Mutex<Option<Instant>>, last_error: AtomicU8,
    pub cache: Mutex<cache::Cache>, pub usage: Mutex<cache::Usage>, day: AtomicU64, sent: AtomicU32, daily_cap: AtomicU32,
    pub answered: AtomicU32, pub from_cache: AtomicU32, pub failed: AtomicU32,
    pub replies: Sender<AiReply>,
}

impl Shared {
    pub fn key(&self) -> Option<SharedSecret> { self.key.read().unwrap_or_else(|e| e.into_inner()).clone() }
    fn put_key(&self, key: Option<Secret>, source: KeySource) {
        *self.key.write().unwrap_or_else(|e| e.into_inner()) = key.map(Arc::new);
        self.key_source.store(source as u8, Relaxed);
    }
    pub fn source(&self) -> KeySource { match self.key_source.load(Relaxed) { 1 => KeySource::Env, 2 => KeySource::Keychain, _ => KeySource::None } }
    pub fn set_error(&self, e: AiError) { self.last_error.store(e as u8, Relaxed); }
    /// Counts one outgoing request against today's cap.
    pub fn spend(&self) -> bool {
        let mut u = lock(&self.usage);
        let ok = u.spend(self.daily_cap.load(Relaxed));
        self.day.store(u.now().day, Relaxed); self.sent.store(u.now().count, Relaxed);
        ok
    }
    fn sent_today(&self) -> u32 { if self.day.load(Relaxed) == cache::today() { self.sent.load(Relaxed) } else { 0 } }
    pub fn online(&self) { self.offline.store(false, Relaxed); self.outages.store(0, Relaxed); *lock(&self.open_until) = None; }
    /// Called once at start by the first AI thread when the environment gave no key.
    pub fn load_stored_key(&self) {
        if self.key().is_some() || self.store_dirty.load(Relaxed) { return; }
        let found = lock(&self.store).load();
        // A key typed in while the Keychain was being read wins.
        if let Some(k) = found && self.key().is_none() && !self.store_dirty.load(Relaxed) { self.put_key(Some(k), KeySource::Keychain); }
    }
    /// Makes the Keychain match memory. Idempotent, so a set followed by a clear always ends cleared.
    pub fn sync_store(&self) {
        let mut store = lock(&self.store);
        if !self.store_dirty.swap(false, Relaxed) { return; }
        let ok = match self.key() { Some(k) => store.save(&k), None => store.delete() };
        if !ok && self.key().is_some() { self.set_error(AiError::KeyNotSaved); log::warn!("ai: the key could not be saved to the Keychain; it will be forgotten on quit"); }
    }
}

pub struct Ai { shared: Arc<Shared>, jobs: Sender<AiRequest>, replies: Receiver<AiReply>, wake: Sender<()>, _stop: Sender<()> }

impl Ai {
    /// Reads GAME_AI_KEY, then (on an AI thread) the Keychain. Never logs or stores the key. An empty `model` means the default.
    pub fn start(model: &str, cache_dir: PathBuf) -> Ai { Ai::start_with(Config::from_env(model, cache_dir, &|k| std::env::var(k).ok())) }

    pub(crate) fn start_with(cfg: Config) -> Ai {
        let (jobs, job_rx) = bounded::<AiRequest>(QUEUE);
        let (reply_tx, replies) = unbounded();
        let (wake, wake_rx) = bounded::<()>(1);
        let (stop, stop_rx) = bounded::<()>(0);
        let usage = cache::Usage::load(cfg.cache_dir.clone());
        let source = if cfg.key.is_some() { KeySource::Env } else { KeySource::None };
        let shared = Arc::new(Shared {
            http: http::Http::new(&cfg.base_url), model: cfg.model, attempts: cfg.attempts.max(1), backoff_ms: cfg.backoff_ms, cooloff_ms: cfg.cooloff_ms, timeout_ms: cfg.timeout_ms,
            key: RwLock::new(cfg.key.map(Arc::new)), key_source: AtomicU8::new(source as u8), store: Mutex::new(cfg.store), store_dirty: AtomicBool::new(false),
            in_flight: AtomicU32::new(0), offline: AtomicBool::new(false), outages: AtomicU32::new(0), open_until: Mutex::new(None), last_error: AtomicU8::new(0),
            cache: Mutex::new(cache::Cache::new(cfg.cache_dir.join("entries"), cfg.cache_entries)),
            day: AtomicU64::new(usage.now().day), sent: AtomicU32::new(usage.now().count), daily_cap: AtomicU32::new(cfg.daily_cap), usage: Mutex::new(usage),
            answered: AtomicU32::new(0), from_cache: AtomicU32::new(0), failed: AtomicU32::new(0), replies: reply_tx,
        });
        for n in 0..2 {
            let (shared, job_rx, wake_rx, stop_rx) = (shared.clone(), job_rx.clone(), wake_rx.clone(), stop_rx.clone());
            let spawned = std::thread::Builder::new().name(format!("ws-ai-{n}")).spawn(move || worker::run(&shared, n == 0, &job_rx, &wake_rx, &stop_rx));
            if spawned.is_err() { log::warn!("ai: could not start a worker thread"); }
        }
        Ai { shared, jobs, replies, wake, _stop: stop }
    }

    /// Never blocks. Refused requests answer with `AiReply::Failed`: no key, queue full, or nothing to ask.
    pub fn request(&self, r: AiRequest) {
        let id = parse::request_id(&r);
        if self.shared.key().is_none() { self.refuse(id); return; }
        self.shared.in_flight.fetch_add(1, Relaxed);
        if self.jobs.try_send(r).is_err() { self.shared.in_flight.fetch_sub(1, Relaxed); self.refuse(id); }
    }
    fn refuse(&self, id: u32) { self.shared.failed.fetch_add(1, Relaxed); let _ = self.shared.replies.send(AiReply::Failed { id }); }

    pub fn poll(&self) -> Option<AiReply> { self.replies.try_recv().ok() }

    /// Cheap enough to call every frame.
    pub fn status(&self) -> AiStatus {
        let s = &self.shared;
        if s.key().is_none() { return AiStatus::NoKey; }
        if s.sent_today() >= s.daily_cap.load(Relaxed) { return AiStatus::Capped; }
        if s.offline.load(Relaxed) { return AiStatus::Offline; }
        match s.in_flight.load(Relaxed) { 0 => AiStatus::Ready, n => AiStatus::Busy(n.min(255) as u8) }
    }

    /// Uses the key from now on and saves it to the Keychain in the background. `Err` only when the text cannot be a key;
    /// the message never repeats what was typed. A failed save shows up as `last_error() == KeyNotSaved`.
    pub fn set_key(&self, key: &str) -> Result<(), String> {
        let key = Secret::parse(key).map_err(str::to_owned)?;
        self.shared.put_key(Some(key), KeySource::Keychain);
        self.shared.set_error(AiError::None);
        self.shared.online();
        self.store_later();
        Ok(())
    }
    /// Forgets the key in memory at once and removes it from the Keychain in the background.
    pub fn clear_key(&self) { self.shared.put_key(None, KeySource::None); self.store_later(); }
    fn store_later(&self) { self.shared.store_dirty.store(true, Relaxed); let _ = self.wake.try_send(()); }

    pub fn key_source(&self) -> KeySource { self.shared.source() }
    /// "…" and the last four characters of the key in use, for the options screen. None without a key.
    pub fn key_hint(&self) -> Option<String> { self.shared.key().map(|k| k.hint()) }
    pub fn last_error(&self) -> AiError { AiError::from_u8(self.shared.last_error.load(Relaxed)) }
    pub fn model(&self) -> &str { &self.shared.model }
    /// 0 stops all sending; cached answers are still served.
    pub fn set_daily_cap(&self, cap: u32) { self.shared.daily_cap.store(cap, Relaxed); }
    pub fn stats(&self) -> AiStats {
        let s = &self.shared;
        AiStats { sent_today: s.sent_today(), daily_cap: s.daily_cap.load(Relaxed), answered: s.answered.load(Relaxed), from_cache: s.from_cache.load(Relaxed), failed: s.failed.load(Relaxed) }
    }
    /// How long a Dialogue line may take before the caller should keep its own line (villagers.md 11).
    pub const DIALOGUE_BUDGET: Duration = Duration::from_millis(1200);
}

impl Drop for Ai {
    /// A key change that no thread has written yet is written here, so quitting right after typing a key keeps it.
    fn drop(&mut self) { self.shared.sync_store(); }
}
