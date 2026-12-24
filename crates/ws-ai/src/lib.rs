//! Optional AI on two background threads. The game never waits for it: every request already has a procedural
//! answer in play, and what comes back is data that the simulation validates like any import.
//! Providers: a local Qwen through Ollama, the player's own Claude or ChatGPT agent over ACP, or an API key.
//! How it works, how to tune it and what it does not do: docs/build/ai.md.
mod acp;
mod cache;
mod http;
mod ollama;
mod parse;
mod prompt;
mod provider;
mod secret;
mod worker;
#[cfg(test)]
mod tests;

pub use secret::{KeySource, Secret, KEYCHAIN_ACCOUNT, KEYCHAIN_SERVICE};

use crossbeam_channel::{bounded, unbounded, Receiver, Sender};
use secret::{KeyStore, SharedSecret};
use std::{path::PathBuf, process::Child, sync::{atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, AtomicU8, Ordering::Relaxed}, Arc, Mutex, MutexGuard, RwLock}, time::{Duration, Instant}};
use ws_types::*;

pub const DEFAULT_MODEL: &str = "claude-haiku-5-5";
pub const DEFAULT_BASE_URL: &str = "https://api.anthropic.com";
/// Environment: the key, an alternative endpoint (https, or http on this machine for tests), the requests allowed per day,
/// and where Ollama listens (this machine only).
pub const KEY_ENV: &str = "GAME_AI_KEY";
pub const BASE_URL_ENV: &str = "GAME_AI_BASE_URL";
pub const DAILY_CAP_ENV: &str = "GAME_AI_DAILY_CAP";
pub const OLLAMA_URL_ENV: &str = "GAME_AI_OLLAMA_URL";
pub const DEFAULT_DAILY_CAP: u32 = 500;
/// performance.md `ai_req_q`: a request that does not fit is refused at once.
pub const QUEUE: usize = 16;
/// fusion.md 7.
pub const CACHE_ENTRIES: usize = 2000;
/// `available()` asks for a fresh look when what it has is older than this.
const AVAILABLE_FRESH: Duration = Duration::from_secs(10);

/// `NoKey` means no provider is in use (nothing chosen, nothing installed, or no key): the game imagines by itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AiStatus { NoKey, Ready, Busy(u8), Offline, Capped }

/// Why the most recent request failed, for the options screen's status line. Never contains request or response text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum AiError { None = 0, Network, Timeout, /** The service refused the key, or the agent is not signed in. */ Auth, RateLimited, Server, /** The service refused the request itself. */ Rejected, /** The answer did not pass validation. */ BadReply, /** The model declined, or an agent tried to use a tool. */ Refused, /** The key works for this run but could not be saved to the Keychain. */ KeyNotSaved }
impl AiError {
    fn from_u8(v: u8) -> AiError { [AiError::None, AiError::Network, AiError::Timeout, AiError::Auth, AiError::RateLimited, AiError::Server, AiError::Rejected, AiError::BadReply, AiError::Refused, AiError::KeyNotSaved].get(v as usize).copied().unwrap_or(AiError::None) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct AiStats { /** Requests sent to a paid service today (UTC), retries included. The local model is not counted. */ pub sent_today: u32, pub daily_cap: u32, /** Since start. */ pub answered: u32, pub from_cache: u32, pub failed: u32 }

/// Where requests go right now.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Route { Off, ApiKey { model: String }, Local { model: String }, Agent { provider: AiProvider, model: String } }

pub(crate) struct Config {
    pub provider: AiProvider, /** As given; each provider uses it only if it is one of its own models. */ pub model: String,
    pub cache_dir: PathBuf, pub base_url: String, pub ollama_url: String, pub key: Option<Secret>, pub store: Box<dyn KeyStore>,
    pub daily_cap: u32, pub cache_entries: usize, pub attempts: u32, pub backoff_ms: u64, /** First pause after an outage; doubles up to two minutes. */ pub cooloff_ms: u64,
    /** Test override of the per-kind timeouts. */ pub timeout_ms: Option<u64>,
    /** Test overrides: the programs found, and the agent to start. */ pub tools: Option<provider::Tools>, pub agent: Option<acp::AcpSpec>,
    pub ram: u64, /** PATH, HOME and the few other variables a child process is given. */ pub env: Vec<(String, String)>,
}

impl Config {
    /// `var` is the environment, passed in so tests never touch the real one.
    pub fn from_env(provider: AiProvider, model: &str, cache_dir: PathBuf, var: &dyn Fn(&str) -> Option<String>) -> Config {
        let base_url = match var(BASE_URL_ENV) {
            Some(u) if http::valid_base_url(u.trim()) => u.trim().trim_end_matches('/').to_owned(),
            Some(_) => { log::warn!("{BASE_URL_ENV} ignored: it must be https, or http on this machine"); DEFAULT_BASE_URL.to_owned() }
            None => DEFAULT_BASE_URL.to_owned(),
        };
        let ollama_url = match var(OLLAMA_URL_ENV) {
            Some(u) if http::is_local_url(u.trim()) => u.trim().trim_end_matches('/').to_owned(),
            Some(_) => { log::warn!("{OLLAMA_URL_ENV} ignored: it must be http on this machine"); ollama::DEFAULT_URL.to_owned() }
            None => ollama::DEFAULT_URL.to_owned(),
        };
        Config {
            provider, model: model.trim().to_owned(), cache_dir, base_url, ollama_url,
            key: var(KEY_ENV).and_then(|k| Secret::parse(&k).ok()), store: secret::system_store(),
            daily_cap: var(DAILY_CAP_ENV).and_then(|v| v.trim().parse().ok()).unwrap_or(DEFAULT_DAILY_CAP),
            cache_entries: CACHE_ENTRIES, attempts: 3, backoff_ms: 400, cooloff_ms: 5000, timeout_ms: None, tools: None, agent: None, ram: ollama::ram_bytes(),
            env: ["PATH", "HOME", "USER", "LOGNAME", "TMPDIR", "LANG", "LC_ALL", "SHELL"].iter().filter_map(|k| Some((k.to_string(), var(k)?))).collect(),
        }
    }
}

/// The Claude model for the API-key provider: the one asked for if it is a Claude model, else the default.
pub(crate) fn api_model(wanted: &str) -> String {
    if provider::model_ok(wanted) && wanted.starts_with("claude") && !wanted.contains('/') { wanted.to_owned() } else { DEFAULT_MODEL.to_owned() }
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

pub(crate) struct Shared {
    pub attempts: u32, pub backoff_ms: u64, pub cooloff_ms: u64, pub timeout_ms: Option<u64>,
    pub http: http::Http, pub ollama: ollama::Ollama,
    key: RwLock<Option<SharedSecret>>, key_source: AtomicU8,
    /// The Keychain is only touched on the AI threads (or at shutdown): `store_dirty` asks for the stored key to be made equal to the one in memory.
    pub store: Mutex<Box<dyn KeyStore>>, pub store_dirty: AtomicBool,
    pub chosen: Mutex<(AiProvider, String)>, route: RwLock<Route>,
    pub available: Mutex<Vec<(AiProvider, bool, String)>>, pub available_at: Mutex<Option<Instant>>,
    /// Children we own. The pids are kept apart so that shutdown can signal them without waiting for a lock.
    pub ollama_child: Mutex<Option<Child>>, pub ollama_pid: AtomicI32, pub agent: Mutex<Option<acp::Acp>>, pub agent_pid: AtomicI32, pub agent_ready: AtomicBool, pub agent_cwd: Mutex<Option<PathBuf>>,
    pub retry_agent_at: Mutex<Option<(Instant, String)>>, pub retry_ollama_at: Mutex<Option<Instant>>, pub warmed: Mutex<String>,
    pub warming: AtomicBool, pub needs_refresh: AtomicBool, pub closing: AtomicBool, pub refreshing: Mutex<()>,
    pub tools: Option<provider::Tools>, pub agent_spec: Option<acp::AcpSpec>, pub ram: u64, pub env: Vec<(String, String)>,
    pub in_flight: AtomicU32, pub offline: AtomicBool, pub outages: AtomicU32, pub open_until: Mutex<Option<Instant>>, last_error: AtomicU8,
    pub cache: Mutex<cache::Cache>, pub usage: Mutex<cache::Usage>, day: AtomicU64, sent: AtomicU32, daily_cap: AtomicU32,
    pub answered: AtomicU32, pub from_cache: AtomicU32, pub failed: AtomicU32,
    pub replies: Sender<AiReply>, wake: Sender<()>,
}

impl Shared {
    pub fn key(&self) -> Option<SharedSecret> { self.key.read().unwrap_or_else(|e| e.into_inner()).clone() }
    fn put_key(&self, key: Option<Secret>, source: KeySource) {
        *self.key.write().unwrap_or_else(|e| e.into_inner()) = key.map(Arc::new);
        self.key_source.store(source as u8, Relaxed);
    }
    pub fn source(&self) -> KeySource { match self.key_source.load(Relaxed) { 1 => KeySource::Env, 2 => KeySource::Keychain, _ => KeySource::None } }
    pub fn route(&self) -> Route { self.route.read().unwrap_or_else(|e| e.into_inner()).clone() }
    pub fn set_route(&self, r: Route) { *self.route.write().unwrap_or_else(|e| e.into_inner()) = r; }
    pub fn var(&self, k: &str) -> Option<String> { self.env.iter().find(|e| e.0 == k).map(|e| e.1.clone()) }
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
    /// The part of choosing a route that needs no probing, so a key or provider change takes effect before the call returns.
    fn quick_route(&self) {
        let (chosen, wanted) = lock(&self.chosen).clone();
        let now = self.route();
        let with_key = || if self.key().is_some() { Route::ApiKey { model: api_model(&wanted) } } else { Route::Off };
        let next = match chosen {
            AiProvider::Off => Route::Off,
            AiProvider::ApiKey => with_key(),
            // A local model that is already in use stays; otherwise the key, until the next look says more.
            AiProvider::Auto => if matches!(now, Route::Local { .. }) { now } else { with_key() },
            AiProvider::Local => if matches!(now, Route::Local { .. }) { now } else { Route::Off },
            AiProvider::Claude | AiProvider::ChatGpt => if matches!(&now, Route::Agent { provider, .. } if *provider == chosen) { now } else { Route::Off },
        };
        self.set_route(next);
    }
    pub fn refresh_soon(&self) { let _ = self.wake.try_send(()); }
    /// Called once at start by the first AI thread when the environment gave no key.
    pub fn load_stored_key(&self) {
        if self.key().is_some() || self.store_dirty.load(Relaxed) { return; }
        let found = lock(&self.store).load();
        // A key typed in while the Keychain was being read wins.
        if let Some(k) = found && self.key().is_none() && !self.store_dirty.load(Relaxed) { self.put_key(Some(k), KeySource::Keychain); self.quick_route(); }
    }
    /// Makes the Keychain match memory. Idempotent, so a set followed by a clear always ends cleared.
    pub fn sync_store(&self) {
        let mut store = lock(&self.store);
        if !self.store_dirty.swap(false, Relaxed) { return; }
        let ok = match self.key() { Some(k) => store.save(&k), None => store.delete() };
        if !ok && self.key().is_some() { self.set_error(AiError::KeyNotSaved); log::warn!("ai: the key could not be saved to the Keychain; it will be forgotten on quit"); }
    }
}

pub struct Ai { shared: Arc<Shared>, jobs: Sender<AiRequest>, replies: Receiver<AiReply>, _stop: Sender<()> }

impl Ai {
    /// The automatic choice: a local model if Ollama is running, else GAME_AI_KEY or the Keychain key, else nothing.
    /// Never logs or stores the key. An empty `model` means each provider's default.
    pub fn start(model: &str, cache_dir: PathBuf) -> Ai { Ai::start_with(AiProvider::Auto, model, cache_dir) }

    /// `provider` and `model` are `AppSettings::ai_provider` and `ai_model`. Returns at once; programs are looked for and started on the AI threads.
    pub fn start_with(provider: AiProvider, model: &str, cache_dir: PathBuf) -> Ai { Ai::start_cfg(Config::from_env(provider, model, cache_dir, &|k| std::env::var(k).ok())) }

    pub(crate) fn start_cfg(cfg: Config) -> Ai {
        let (jobs, job_rx) = bounded::<AiRequest>(QUEUE);
        let (reply_tx, replies) = unbounded();
        let (wake, wake_rx) = bounded::<()>(1);
        let (stop, stop_rx) = bounded::<()>(0);
        let usage = cache::Usage::load(cfg.cache_dir.clone());
        let source = if cfg.key.is_some() { KeySource::Env } else { KeySource::None };
        let shared = Arc::new(Shared {
            http: http::Http::new(&cfg.base_url), ollama: ollama::Ollama::new(&cfg.ollama_url), attempts: cfg.attempts.max(1), backoff_ms: cfg.backoff_ms, cooloff_ms: cfg.cooloff_ms, timeout_ms: cfg.timeout_ms,
            key: RwLock::new(cfg.key.map(Arc::new)), key_source: AtomicU8::new(source as u8), store: Mutex::new(cfg.store), store_dirty: AtomicBool::new(false),
            chosen: Mutex::new((cfg.provider, cfg.model)), route: RwLock::new(Route::Off), available: Mutex::new(Vec::new()), available_at: Mutex::new(None),
            ollama_child: Mutex::new(None), ollama_pid: AtomicI32::new(0), agent: Mutex::new(None), agent_pid: AtomicI32::new(0), agent_ready: AtomicBool::new(false), agent_cwd: Mutex::new(None),
            retry_agent_at: Mutex::new(None), retry_ollama_at: Mutex::new(None), warmed: Mutex::new(String::new()),
            warming: AtomicBool::new(!matches!(cfg.provider, AiProvider::Off | AiProvider::ApiKey)), needs_refresh: AtomicBool::new(false), closing: AtomicBool::new(false), refreshing: Mutex::new(()),
            tools: cfg.tools, agent_spec: cfg.agent, ram: cfg.ram, env: cfg.env,
            in_flight: AtomicU32::new(0), offline: AtomicBool::new(false), outages: AtomicU32::new(0), open_until: Mutex::new(None), last_error: AtomicU8::new(0),
            cache: Mutex::new(cache::Cache::new(cfg.cache_dir.join("entries"), cfg.cache_entries)),
            day: AtomicU64::new(usage.now().day), sent: AtomicU32::new(usage.now().count), daily_cap: AtomicU32::new(cfg.daily_cap), usage: Mutex::new(usage),
            answered: AtomicU32::new(0), from_cache: AtomicU32::new(0), failed: AtomicU32::new(0), replies: reply_tx, wake,
        });
        shared.quick_route();
        *lock(&shared.available) = provider::first_look(&shared);
        for n in 0..2 {
            let (shared, job_rx, wake_rx, stop_rx) = (shared.clone(), job_rx.clone(), wake_rx.clone(), stop_rx.clone());
            let spawned = std::thread::Builder::new().name(format!("ws-ai-{n}")).spawn(move || worker::run(&shared, n == 0, &job_rx, &wake_rx, &stop_rx));
            if spawned.is_err() { log::warn!("ai: could not start a worker thread"); }
        }
        Ai { shared, jobs, replies, _stop: stop }
    }

    /// Never blocks. Refused requests answer with `AiReply::Failed`: no provider in use, queue full, or nothing to ask.
    pub fn request(&self, r: AiRequest) {
        let id = parse::request_id(&r);
        if self.shared.route() == Route::Off { self.refuse(id); return; }
        self.shared.in_flight.fetch_add(1, Relaxed);
        if self.jobs.try_send(r).is_err() { self.shared.in_flight.fetch_sub(1, Relaxed); self.refuse(id); }
    }
    fn refuse(&self, id: u32) { self.shared.failed.fetch_add(1, Relaxed); let _ = self.shared.replies.send(AiReply::Failed { id }); }

    pub fn poll(&self) -> Option<AiReply> { self.replies.try_recv().ok() }

    /// Cheap enough to call every frame.
    pub fn status(&self) -> AiStatus {
        let s = &self.shared;
        let busy = s.in_flight.load(Relaxed).min(255) as u8;
        let route = s.route();
        if route == Route::Off { return if s.warming.load(Relaxed) { AiStatus::Busy(busy.max(1)) } else { AiStatus::NoKey }; }
        if !matches!(route, Route::Local { .. }) && s.sent_today() >= s.daily_cap.load(Relaxed) { return AiStatus::Capped; }
        if s.offline.load(Relaxed) { return AiStatus::Offline; }
        if busy == 0 { AiStatus::Ready } else { AiStatus::Busy(busy) }
    }

    /// Changes who imagines, from the options screen. Returns at once; a local server or an agent is started on the AI threads,
    /// and `status()` reads `Busy` until it is ready.
    pub fn set_provider(&self, provider: AiProvider, model: &str) {
        let s = &self.shared;
        *lock(&s.chosen) = (provider, model.trim().to_owned());
        *lock(&s.retry_agent_at) = None; *lock(&s.retry_ollama_at) = None;
        s.quick_route();
        s.warming.store(!matches!(provider, AiProvider::Off | AiProvider::ApiKey), Relaxed);
        s.set_error(AiError::None);
        s.online();
        s.refresh_soon();
    }
    /// The provider answering requests right now. `Auto` never comes back: it reads as what it chose, `Off` when that is nothing.
    pub fn provider_in_use(&self) -> AiProvider {
        match self.shared.route() { Route::Off => AiProvider::Off, Route::ApiKey { .. } => AiProvider::ApiKey, Route::Local { .. } => AiProvider::Local, Route::Agent { provider, .. } => provider }
    }
    /// The model answering requests right now, "" when none.
    pub fn model_in_use(&self) -> String { match self.shared.route() { Route::Off => String::new(), Route::ApiKey { model } | Route::Local { model } | Route::Agent { model, .. } => model } }
    /// Every provider, whether picking it would work, and one plain sentence saying why or why not.
    /// Never blocks: it returns what the AI threads last found and asks them to look again when that is old.
    pub fn available(&self) -> Vec<(AiProvider, bool, String)> {
        let s = &self.shared;
        if lock(&s.available_at).is_none_or(|t| t.elapsed() > AVAILABLE_FRESH) { s.refresh_soon(); }
        lock(&s.available).clone()
    }

    /// Uses the key from now on and saves it to the Keychain in the background. `Err` only when the text cannot be a key;
    /// the message never repeats what was typed. A failed save shows up as `last_error() == KeyNotSaved`.
    pub fn set_key(&self, key: &str) -> Result<(), String> {
        let key = Secret::parse(key).map_err(str::to_owned)?;
        self.shared.put_key(Some(key), KeySource::Keychain);
        self.shared.quick_route();
        self.shared.set_error(AiError::None);
        self.shared.online();
        self.store_later();
        Ok(())
    }
    /// Forgets the key in memory at once and removes it from the Keychain in the background.
    pub fn clear_key(&self) { self.shared.put_key(None, KeySource::None); self.shared.quick_route(); self.store_later(); }
    fn store_later(&self) { self.shared.store_dirty.store(true, Relaxed); self.shared.refresh_soon(); }

    pub fn key_source(&self) -> KeySource { self.shared.source() }
    /// "…" and the last four characters of the key in use, for the options screen. None without a key.
    pub fn key_hint(&self) -> Option<String> { self.shared.key().map(|k| k.hint()) }
    pub fn last_error(&self) -> AiError { AiError::from_u8(self.shared.last_error.load(Relaxed)) }
    /// Requests a day to paid services (API key, Claude, ChatGPT). 0 stops all sending; cached answers are still served.
    pub fn set_daily_cap(&self, cap: u32) { self.shared.daily_cap.store(cap, Relaxed); }
    pub fn stats(&self) -> AiStats {
        let s = &self.shared;
        AiStats { sent_today: s.sent_today(), daily_cap: s.daily_cap.load(Relaxed), answered: s.answered.load(Relaxed), from_cache: s.from_cache.load(Relaxed), failed: s.failed.load(Relaxed) }
    }
    /// How long a Dialogue line may take before the caller should keep its own line (villagers.md 11).
    pub const DIALOGUE_BUDGET: Duration = Duration::from_millis(1200);
}

impl Drop for Ai {
    /// Children we started do not outlive the game, and a key change that no thread has written yet is written here.
    fn drop(&mut self) {
        let s = &self.shared;
        s.closing.store(true, Relaxed);
        s.sync_store();
        acp::kill_group(s.agent_pid.swap(0, Relaxed), libc::SIGKILL);
        match s.ollama_child.try_lock() { Ok(mut child) => provider::stop_child(&mut child, &s.ollama_pid), Err(_) => acp::kill_group(s.ollama_pid.swap(0, Relaxed), libc::SIGTERM) }
        if let Ok(mut cwd) = s.agent_cwd.try_lock() && let Some(dir) = cwd.take() { let _ = std::fs::remove_dir(dir); }
    }
}
