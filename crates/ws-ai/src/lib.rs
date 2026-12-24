//! Optional AI on two background threads. The game never waits for it: every request already has a procedural
//! answer in play, and what comes back is data that the simulation validates like any import.
//! Providers: a local Qwen through Ollama, the player's own Claude or ChatGPT agent over ACP, or an API key.
//! How it works, how to tune it and what it does not do: docs/build/ai.md.
mod acp;
mod cache;
mod http;
mod ollama;
mod pack;
mod parse;
#[cfg(windows)]
mod platform_windows;
mod prompt;
mod provider;
mod secret;
mod server;
mod story;
mod worker;
#[cfg(test)]
mod tests;

pub use pack::{draft_tag, PackLimits, PackRequest};
pub use story::{FlavorRequest, FlavorVoice, TalkRequest};
pub use secret::{KeySource, Secret, KEYCHAIN_ACCOUNT, KEYCHAIN_SERVER_ACCOUNT, KEYCHAIN_SERVICE};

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
/// The optional key for an OpenAI-compatible server (`AiProvider::Server`), instead of the Keychain.
pub const SERVER_KEY_ENV: &str = "GAME_AI_SERVER_KEY";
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

/// An ACP agent found on this Mac, for the list in Settings. Put `command` into `AppSettings::ai_target` to use it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DetectedAgent { pub name: String, /** Absolute program path and its options, exactly as `ai_target` takes it. */ pub command: String, /** False when something it needs is missing; `note` says what. */ pub ready: bool, pub note: String, /** True only for agents that were run for real with this game. */ pub verified: bool }

/// One request the AI was asked, for the AI page in Settings: what kind, who answered, how long, and what it gave the game.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AiActivity { /** "Villager line", "New thing", "History", "World", "Mod pack" */ pub kind: &'static str, /** model or program that answered */ pub source: String, pub ok: bool, pub cached: bool, pub millis: u32, /** the useful part of the answer, or why there was none */ pub line: String, /** seconds since the AI started */ pub at: u32 }
pub(crate) const ACTIVITY_KEEP: usize = 24;

/// The result of `Ai::test_provider`, for the Settings screen.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum ProviderTest { #[default] Idle, Running, Done { ok: bool, millis: u32, /** A line the provider wrote, "" on failure. */ sample: String, /** One plain sentence: what answered and how fast, or what to do about it. */ note: String } }

/// Where requests go right now. `id` is the command or address, so that answers from one are never served as another's.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Route { Off, ApiKey { model: String }, Local { model: String }, Agent { provider: AiProvider, model: String, id: String }, Server { model: String, small: bool, capped: bool, id: String } }

pub(crate) enum Job { Ask(Box<story::Ask>), Pack(Arc<PackRequest>), Repair { id: u32, failed: Vec<String> }, Test }

pub(crate) struct Config {
    pub provider: AiProvider, /** As given; each provider uses it only if it is one of its own models. */ pub model: String, /** `AppSettings::ai_target`. */ pub target: String, pub server_key: Option<Secret>,
    pub cache_dir: PathBuf, pub base_url: String, pub ollama_url: String, pub key: Option<Secret>, pub store: Box<dyn KeyStore>,
    pub daily_cap: u32, pub cache_entries: usize, pub attempts: u32, pub backoff_ms: u64, /** First pause after an outage; doubles up to two minutes. */ pub cooloff_ms: u64,
    /** Test override of the per-kind timeouts. */ pub timeout_ms: Option<u64>, /** How long an agent may take to start. */ pub agent_start: Duration,
    /** Test overrides: the programs found, and the agent to start. */ pub tools: Option<provider::Tools>, pub agent: Option<acp::AcpSpec>,
    pub ram: u64, /** PATH, HOME and the few other variables a child process is given. */ pub env: Vec<(String, String)>,
}

impl Config {
    /// `var` is the environment, passed in so tests never touch the real one.
    pub fn from_env(provider: AiProvider, model: &str, target: &str, cache_dir: PathBuf, var: &dyn Fn(&str) -> Option<String>) -> Config {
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
            provider, model: model.trim().to_owned(), target: target.trim().to_owned(), server_key: var(SERVER_KEY_ENV).and_then(|k| Secret::parse(&k).ok()), cache_dir, base_url, ollama_url,
            key: var(KEY_ENV).and_then(|k| Secret::parse(&k).ok()), store: secret::system_store(),
            daily_cap: var(DAILY_CAP_ENV).and_then(|v| v.trim().parse().ok()).unwrap_or(DEFAULT_DAILY_CAP),
            cache_entries: CACHE_ENTRIES, attempts: 3, backoff_ms: 400, cooloff_ms: 5000, timeout_ms: None, agent_start: acp::START_TIMEOUT, tools: None, agent: None, ram: ollama::ram_bytes(),
            env: acp::ENV_KEYS.iter().filter_map(|k| Some((k.to_string(), var(k)?))).collect(),
        }
    }
}

/// The Claude model for the API-key provider: the one asked for if it is a Claude model, else the default.
pub(crate) fn api_model(wanted: &str) -> String {
    if provider::model_ok(wanted) && wanted.starts_with("claude") && !wanted.contains('/') { wanted.to_owned() } else { DEFAULT_MODEL.to_owned() }
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

pub(crate) struct Shared {
    pub attempts: u32, pub backoff_ms: u64, pub cooloff_ms: u64, pub timeout_ms: Option<u64>, pub agent_start: Duration,
    pub http: http::Http, pub ollama: ollama::Ollama,
    key: RwLock<Option<SharedSecret>>, key_source: AtomicU8, server_key: RwLock<Option<SharedSecret>>, pub server_key_dirty: AtomicBool, pub server_key_loaded: AtomicBool,
    /// The Keychain is only touched on the AI threads (or at shutdown): `store_dirty` asks for the stored key to be made equal to the one in memory.
    pub store: Mutex<Box<dyn KeyStore>>, pub store_dirty: AtomicBool,
    pub chosen: Mutex<(AiProvider, String, String)>, route: RwLock<Route>, pub dir: PathBuf,
    pub detected: Mutex<Vec<DetectedAgent>>, pub server: Mutex<Option<(String, Arc<server::Server>)>>, pub reaped: AtomicBool, pub test: Mutex<ProviderTest>, pub packs: Mutex<Vec<pack::Remembered>>,
    pub available: Mutex<Vec<(AiProvider, bool, String)>>, pub available_at: Mutex<Option<Instant>>,
    /// Children we own. The pids are kept apart so that shutdown can signal them without waiting for a lock.
    pub ollama_child: Mutex<Option<Child>>, pub ollama_pid: AtomicI32, pub agent: Mutex<Option<acp::Acp>>, pub agent_pid: AtomicI32, pub agent_ready: AtomicBool, pub agent_cwd: Mutex<Option<PathBuf>>,
    pub retry_agent_at: Mutex<Option<(Instant, String, String)>>, pub retry_ollama_at: Mutex<Option<Instant>>, pub warmed: Mutex<String>,
    pub warming: AtomicBool, pub needs_refresh: AtomicBool, pub closing: AtomicBool, pub refreshing: Mutex<()>,
    pub tools: Option<provider::Tools>, pub agent_spec: Option<acp::AcpSpec>, pub ram: u64, pub env: Vec<(String, String)>,
    pub in_flight: AtomicU32, pub offline: AtomicBool, pub outages: AtomicU32, pub open_until: Mutex<Option<Instant>>, pub last_error: AtomicU8,
    pub cache: Mutex<cache::Cache>, pub usage: Mutex<cache::Usage>, day: AtomicU64, sent: AtomicU32, daily_cap: AtomicU32,
    pub answered: AtomicU32, pub from_cache: AtomicU32, pub failed: AtomicU32,
    pub replies: Sender<AiReply>, wake: Sender<()>,
    pub activity: Mutex<std::collections::VecDeque<AiActivity>>, pub born: Instant,
}

impl Shared {
    pub fn key(&self) -> Option<SharedSecret> { self.key.read().unwrap_or_else(|e| e.into_inner()).clone() }
    fn put_key(&self, key: Option<Secret>, source: KeySource) {
        *self.key.write().unwrap_or_else(|e| e.into_inner()) = key.map(Arc::new);
        self.key_source.store(source as u8, Relaxed);
    }
    pub fn server_key(&self) -> Option<SharedSecret> { self.server_key.read().unwrap_or_else(|e| e.into_inner()).clone() }
    fn put_server_key(&self, key: Option<Secret>) { *self.server_key.write().unwrap_or_else(|e| e.into_inner()) = key.map(Arc::new); }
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
    pub fn spend_left(&self) -> bool { self.sent_today() < self.daily_cap.load(Relaxed) }
    fn sent_today(&self) -> u32 { if self.day.load(Relaxed) == cache::today() { self.sent.load(Relaxed) } else { 0 } }
    pub fn online(&self) { self.offline.store(false, Relaxed); self.outages.store(0, Relaxed); *lock(&self.open_until) = None; }
    /// The part of choosing a route that needs no probing, so a key or provider change takes effect before the call returns.
    fn quick_route(&self) {
        let (chosen, wanted, target) = lock(&self.chosen).clone();
        let now = self.route();
        let with_key = || if self.key().is_some() { Route::ApiKey { model: api_model(&wanted) } } else { Route::Off };
        let next = match chosen {
            AiProvider::Off => Route::Off,
            AiProvider::ApiKey => with_key(),
            // A local model that is already in use stays; otherwise the key, until the next look says more.
            AiProvider::Auto => if matches!(now, Route::Local { .. }) { now } else { with_key() },
            AiProvider::Local => if matches!(now, Route::Local { .. }) { now } else { Route::Off },
            AiProvider::Claude | AiProvider::ChatGpt | AiProvider::Agent => if matches!(&now, Route::Agent { provider, id, .. } if *provider == chosen && *id == target.trim()) { now } else { Route::Off },
            AiProvider::Server => if matches!(&now, Route::Server { id, .. } if *id == target.trim()) { now } else { Route::Off },
        };
        self.set_route(next);
    }
    pub fn refresh_soon(&self) { let _ = self.wake.try_send(()); }
    /// Called once at start by the first AI thread when the environment gave no key.
    pub fn load_stored_key(&self) {
        if self.key().is_some() || self.store_dirty.load(Relaxed) { return; }
        let found = lock(&self.store).load(KEYCHAIN_ACCOUNT);
        // A key typed in while the Keychain was being read wins.
        if let Some(k) = found && self.key().is_none() && !self.store_dirty.load(Relaxed) { self.put_key(Some(k), KeySource::Keychain); self.quick_route(); }
    }
    /// Makes the Keychain match memory. Idempotent, so a set followed by a clear always ends cleared.
    pub fn sync_store(&self) {
        let mut store = lock(&self.store);
        if self.server_key_dirty.swap(false, Relaxed) {
            let ok = match self.server_key() { Some(k) => store.save(KEYCHAIN_SERVER_ACCOUNT, &k), None => store.delete(KEYCHAIN_SERVER_ACCOUNT) };
            if !ok && self.server_key().is_some() { self.set_error(AiError::KeyNotSaved); }
        }
        // The server's key is only read from the Keychain once a server is the chosen provider.
        if lock(&self.chosen).0 == AiProvider::Server && !self.server_key_loaded.swap(true, Relaxed) && self.server_key().is_none() && let Some(k) = store.load(KEYCHAIN_SERVER_ACCOUNT) { self.put_server_key(Some(k)); }
        if !self.store_dirty.swap(false, Relaxed) { return; }
        let ok = match self.key() { Some(k) => store.save(KEYCHAIN_ACCOUNT, &k), None => store.delete(KEYCHAIN_ACCOUNT) };
        if !ok && self.key().is_some() { self.set_error(AiError::KeyNotSaved); log::warn!("ai: the key could not be saved to the Keychain; it will be forgotten on quit"); }
    }
}

pub struct Ai { shared: Arc<Shared>, jobs: Sender<Job>, replies: Receiver<AiReply>, _stop: Sender<()> }

impl Ai {
    /// The automatic choice: a local model if Ollama is running, else GAME_AI_KEY or the Keychain key, else nothing.
    /// Never logs or stores the key. An empty `model` means each provider's default.
    pub fn start(model: &str, cache_dir: PathBuf) -> Ai { Ai::start_with(AiProvider::Auto, model, cache_dir) }

    /// `provider` and `model` are `AppSettings::ai_provider` and `ai_model`. Returns at once; programs are looked for and started on the AI threads.
    pub fn start_with(provider: AiProvider, model: &str, cache_dir: PathBuf) -> Ai { Ai::start_with_target(provider, model, "", cache_dir) }

    /// The same with `AppSettings::ai_target`: the command of an ACP agent (`Agent`) or the address of an OpenAI-compatible server (`Server`).
    /// The target must only ever come from what the player typed or picked, never from a world or creation file.
    pub fn start_with_target(provider: AiProvider, model: &str, target: &str, cache_dir: PathBuf) -> Ai { Ai::start_cfg(Config::from_env(provider, model, target, cache_dir, &|k| std::env::var(k).ok())) }

    pub(crate) fn start_cfg(cfg: Config) -> Ai {
        let (jobs, job_rx) = bounded::<Job>(QUEUE);
        let (reply_tx, replies) = unbounded();
        let (wake, wake_rx) = bounded::<()>(1);
        let (stop, stop_rx) = bounded::<()>(0);
        let usage = cache::Usage::load(cfg.cache_dir.clone());
        let source = if cfg.key.is_some() { KeySource::Env } else { KeySource::None };
        let shared = Arc::new(Shared {
            http: http::Http::new(&cfg.base_url), ollama: ollama::Ollama::new(&cfg.ollama_url), attempts: cfg.attempts.max(1), backoff_ms: cfg.backoff_ms, cooloff_ms: cfg.cooloff_ms, timeout_ms: cfg.timeout_ms, agent_start: cfg.agent_start,
            key: RwLock::new(cfg.key.map(Arc::new)), key_source: AtomicU8::new(source as u8), store: Mutex::new(cfg.store), store_dirty: AtomicBool::new(false),
            server_key_loaded: AtomicBool::new(cfg.server_key.is_some()), server_key: RwLock::new(cfg.server_key.map(Arc::new)), server_key_dirty: AtomicBool::new(false),
            dir: cfg.cache_dir.clone(), detected: Mutex::new(Vec::new()), server: Mutex::new(None), reaped: AtomicBool::new(false), test: Mutex::new(ProviderTest::Idle), packs: Mutex::new(Vec::new()),
            chosen: Mutex::new((cfg.provider, cfg.model, cfg.target)), route: RwLock::new(Route::Off), available: Mutex::new(Vec::new()), available_at: Mutex::new(None),
            ollama_child: Mutex::new(None), ollama_pid: AtomicI32::new(0), agent: Mutex::new(None), agent_pid: AtomicI32::new(0), agent_ready: AtomicBool::new(false), agent_cwd: Mutex::new(None),
            retry_agent_at: Mutex::new(None), retry_ollama_at: Mutex::new(None), warmed: Mutex::new(String::new()),
            warming: AtomicBool::new(!matches!(cfg.provider, AiProvider::Off | AiProvider::ApiKey)), needs_refresh: AtomicBool::new(false), closing: AtomicBool::new(false), refreshing: Mutex::new(()),
            tools: cfg.tools, agent_spec: cfg.agent, ram: cfg.ram, env: cfg.env,
            in_flight: AtomicU32::new(0), offline: AtomicBool::new(false), outages: AtomicU32::new(0), open_until: Mutex::new(None), last_error: AtomicU8::new(0),
            cache: Mutex::new(cache::Cache::new(cfg.cache_dir.join("entries"), cfg.cache_entries)),
            day: AtomicU64::new(usage.now().day), sent: AtomicU32::new(usage.now().count), daily_cap: AtomicU32::new(cfg.daily_cap), usage: Mutex::new(usage),
            answered: AtomicU32::new(0), from_cache: AtomicU32::new(0), failed: AtomicU32::new(0), replies: reply_tx, wake,
            activity: Mutex::new(std::collections::VecDeque::new()), born: Instant::now(),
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
        self.enqueue(id, Job::Ask(Box::new(story::Ask::plain(r))));
    }
    fn enqueue(&self, id: u32, job: Job) {
        if self.shared.route() == Route::Off { self.refuse(id); return; }
        self.shared.in_flight.fetch_add(1, Relaxed);
        if self.jobs.try_send(job).is_err() { self.shared.in_flight.fetch_sub(1, Relaxed); self.refuse(id); }
    }
    /// Dialogue with what the villager remembers and is hiding. Secrets are never revealed unless the draft already says them:
    /// a line that gives one away is refused and the caller's own line stands. Answers with `AiReply::Dialogue` or `Failed`.
    pub fn request_talk(&self, r: TalkRequest) { self.enqueue(r.id, Job::Ask(Box::new(story::Ask::talk(r)))); }
    /// A history entry in a chosen voice: chronicle, omen (never a spoiler) or echo of an old deed. Answers with `AiReply::Flavor` or `Failed`.
    pub fn request_flavor(&self, r: FlavorRequest) { self.enqueue(r.id, Job::Ask(Box::new(story::Ask::flavor(r)))); }
    /// Mods on demand. Answers with one `AiReply::Pack` per finished draft, each carrying all drafts so far (so the first
    /// can be proven while the next is written), or `Failed` if none came. Laws are tagged `draft_tag(i)`.
    /// A small local model returns one draft: the built-in one, named, with behaviours picked from a menu.
    pub fn request_pack(&self, r: PackRequest) { self.enqueue(r.id, Job::Pack(Arc::new(r))); }
    /// The one repair turn: sends the first draft of pack `id` back with the checks it failed in the Proving Ground, in plain words.
    /// Answers with `AiReply::Pack` holding the mended draft, or `Failed` (also when the pack is no longer remembered; the last 4 are).
    pub fn repair_pack(&self, id: u32, failed: Vec<String>) { self.enqueue(id, Job::Repair { id, failed }); }
    /// One line for the Settings screen: what the provider in use is good for, from what was measured (docs/build/ai.md).
    pub fn advice(&self) -> String {
        match self.shared.route() {
            Route::Off => "The game imagines by itself: instant, and it never needs the network.".to_owned(),
            Route::Local { model } | Route::Server { model, small: true, .. } => {
                let tag = model.split(':').nth(1).unwrap_or("");
                let size: f32 = tag.trim_end_matches(|c: char| c.is_ascii_alphabetic()).parse().unwrap_or(0.0);
                if tag.ends_with('m') || (size > 0.0 && size < 4.0) { format!("{model}: quick and private. Good for names and one-line stories in about a second; the game builds the thing. Not for whole mods or secrets.") }
                else { format!("{model}: private and free. Good for names, stories and dialogue; the game still builds the thing.") }
            }
            Route::Server { .. } => "Your server writes names, dialogue, history and whole packs. Quality depends on the model you run there.".to_owned(),
            Route::ApiKey { .. } => "Claude Haiku: best all-round. Writes whole packs, keeps secrets in dialogue, answers in about a second.".to_owned(),
            Route::Agent { provider: AiProvider::Claude, .. } => "Claude: best at whole small mods, with parts and laws that fit together, and it keeps secrets. About 10 seconds each, on your account.".to_owned(),
            Route::Agent { .. } => "Your agent writes names, dialogue, history and whole packs. Slower than an API, and it uses your own account.".to_owned(),
        }
    }

    fn refuse(&self, id: u32) { self.shared.failed.fetch_add(1, Relaxed); let _ = self.shared.replies.send(AiReply::Failed { id }); }

    pub fn poll(&self) -> Option<AiReply> { self.replies.try_recv().ok() }

    /// Cheap enough to call every frame.
    pub fn status(&self) -> AiStatus {
        let s = &self.shared;
        let busy = s.in_flight.load(Relaxed).min(255) as u8;
        let route = s.route();
        if route == Route::Off { return if s.warming.load(Relaxed) { AiStatus::Busy(busy.max(1)) } else { AiStatus::NoKey }; }
        if !matches!(route, Route::Local { .. } | Route::Server { capped: false, .. }) && s.sent_today() >= s.daily_cap.load(Relaxed) { return AiStatus::Capped; }
        if s.offline.load(Relaxed) { return AiStatus::Offline; }
        if busy == 0 { AiStatus::Ready } else { AiStatus::Busy(busy) }
    }

    /// Changes who imagines, from the options screen. Returns at once; a local server or an agent is started on the AI threads,
    /// and `status()` reads `Busy` until it is ready.
    pub fn set_provider(&self, provider: AiProvider, model: &str) { let target = lock(&self.shared.chosen).2.clone(); self.set_provider_target(provider, model, &target); }
    /// The same with `AppSettings::ai_target` (an agent's command or a server's address).
    pub fn set_provider_target(&self, provider: AiProvider, model: &str, target: &str) {
        let s = &self.shared;
        *lock(&s.chosen) = (provider, model.trim().to_owned(), target.trim().to_owned());
        *lock(&s.retry_agent_at) = None; *lock(&s.retry_ollama_at) = None;
        s.quick_route();
        s.warming.store(!matches!(provider, AiProvider::Off | AiProvider::ApiKey), Relaxed);
        s.set_error(AiError::None);
        s.online();
        s.refresh_soon();
    }
    /// ACP agents found on this Mac, each with the command to store in `ai_target`. Never blocks: the list is made on the AI
    /// threads at start and whenever `available()` asks for a fresh look. Only the disk is looked at; nothing is started.
    pub fn detect_agents(&self) -> Vec<DetectedAgent> { lock(&self.shared.detected).clone() }
    /// Runs one tiny request (a villager's greeting) through the provider in use, skipping the cache. Returns at once;
    /// read the outcome with `test_result()`, which goes `Running` and then `Done`.
    pub fn test_provider(&self) {
        *lock(&self.shared.test) = ProviderTest::Running;
        if self.jobs.try_send(Job::Test).is_err() { *lock(&self.shared.test) = ProviderTest::Done { ok: false, millis: 0, sample: String::new(), note: "Busy right now. Try again in a moment".to_owned() }; }
    }
    pub fn test_result(&self) -> ProviderTest { lock(&self.shared.test).clone() }
    /// The optional key for an OpenAI-compatible server, kept in the Keychain apart from the Claude key and only ever sent to that server.
    pub fn set_server_key(&self, key: &str) -> Result<(), String> {
        let key = Secret::parse(key).map_err(str::to_owned)?;
        self.shared.put_server_key(Some(key));
        self.server_key_changed();
        Ok(())
    }
    pub fn clear_server_key(&self) { self.shared.put_server_key(None); self.server_key_changed(); }
    fn server_key_changed(&self) { let s = &self.shared; s.server_key_loaded.store(true, Relaxed); s.server_key_dirty.store(true, Relaxed); s.online(); s.refresh_soon(); }
    pub fn server_key_hint(&self) -> Option<String> { self.shared.server_key().map(|k| k.hint()) }
    /// The provider answering requests right now. `Auto` never comes back: it reads as what it chose, `Off` when that is nothing.
    pub fn provider_in_use(&self) -> AiProvider {
        match self.shared.route() { Route::Off => AiProvider::Off, Route::ApiKey { .. } => AiProvider::ApiKey, Route::Local { .. } => AiProvider::Local, Route::Agent { provider, .. } => provider, Route::Server { .. } => AiProvider::Server }
    }
    /// The model answering requests right now, "" when none.
    pub fn model_in_use(&self) -> String { match self.shared.route() { Route::Off => String::new(), Route::ApiKey { model } | Route::Local { model } | Route::Agent { model, .. } | Route::Server { model, .. } => model } }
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
    /// Requests a day to anything that may cost money (API key, agents, a server that is not on this Mac). 0 stops all sending; cached answers are still served.
    pub fn set_daily_cap(&self, cap: u32) { self.shared.daily_cap.store(cap, Relaxed); }
    pub fn stats(&self) -> AiStats {
        let s = &self.shared;
        AiStats { sent_today: s.sent_today(), daily_cap: s.daily_cap.load(Relaxed), answered: s.answered.load(Relaxed), from_cache: s.from_cache.load(Relaxed), failed: s.failed.load(Relaxed) }
    }
    /// The last requests, newest first.
    /// Seconds since the AI started, the clock of `AiActivity::at`.
    pub fn uptime_secs(&self) -> u32 { self.shared.born.elapsed().as_secs() as u32 }
    pub fn activity(&self) -> Vec<AiActivity> { lock(&self.shared.activity).iter().rev().cloned().collect() }
    /// How long a Dialogue line may take before the caller should keep its own line (villagers.md 11).
    pub const DIALOGUE_BUDGET: Duration = Duration::from_millis(1200);
}

impl Drop for Ai {
    /// Children we started do not outlive the game, and a key change that no thread has written yet is written here.
    fn drop(&mut self) {
        let s = &self.shared;
        s.closing.store(true, Relaxed);
        s.sync_store();
        acp::kill_group(s.agent_pid.swap(0, Relaxed), acp::SIGKILL);
        match s.ollama_child.try_lock() { Ok(mut child) => provider::stop_child(&mut child, &s.ollama_pid, &s.dir), Err(_) => acp::kill_group(s.ollama_pid.swap(0, Relaxed), acp::SIGTERM) }
        if let Ok(mut cwd) = s.agent_cwd.try_lock() && let Some(dir) = cwd.take() { let _ = std::fs::remove_dir(dir); }
    }
}
