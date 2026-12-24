//! Which programs are on this Mac, and how each provider is started. An app launched from Finder has a bare PATH,
//! so the usual install places are searched as well.
use crate::acp::{clean_env, AcpSpec, CLAUDE_ADAPTER, CODEX_ADAPTER};
use std::path::{Path, PathBuf};
use ws_types::AiProvider;

#[derive(Clone, Debug, Default)]
pub(crate) struct Tools { pub npx: Option<PathBuf>, pub node: Option<PathBuf>, pub claude: Option<PathBuf>, pub codex: Option<PathBuf>, pub ollama: Option<PathBuf> }

#[cfg(windows)]
pub(crate) use crate::platform_windows::{find, search_dirs};
#[cfg(not(windows))]
pub(crate) fn search_dirs(var: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = var("PATH").unwrap_or_default().split(':').filter(|d| d.starts_with('/')).map(PathBuf::from).collect();
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    if let Some(home) = var("HOME").filter(|h| h.starts_with('/')).map(PathBuf::from) {
        dirs.extend([".local/bin", ".volta/bin", ".npm-global/bin", ".bun/bin", ".codex/bin", ".claude/local"].map(|d| home.join(d)));
        // The newest Node that nvm installed.
        let mut nvm: Vec<PathBuf> = std::fs::read_dir(home.join(".nvm/versions/node")).into_iter().flatten().flatten().map(|e| e.path().join("bin")).collect();
        nvm.sort();
        dirs.extend(nvm.pop());
    }
    dirs.extend(["/usr/bin", "/bin", "/Applications/Ollama.app/Contents/Resources"].map(PathBuf::from));
    dirs.dedup();
    dirs
}

#[cfg(not(windows))]
fn is_program(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0).unwrap_or(false)
}
#[cfg(not(windows))]
pub(crate) fn find(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> { dirs.iter().map(|d| d.join(name)).find(|p| is_program(p)) }

pub(crate) fn discover(dirs: &[PathBuf]) -> Tools {
    Tools { npx: find("npx", dirs), node: find("node", dirs), claude: find("claude", dirs), codex: find("codex", dirs), ollama: find("ollama", dirs) }
}

/// A model name that is safe to hand to a program as an argument or option.
pub(crate) fn model_ok(m: &str) -> bool { !m.is_empty() && m.len() <= 64 && m.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b':' | b'@' | b'/')) }

/// The model each agent runs when the player named none, or named one that belongs to another provider.
pub(crate) fn agent_model(provider: AiProvider, wanted: &str) -> String {
    let w = wanted.trim();
    match provider {
        // A small, fast model: this spends the player's own subscription on names and one-line flavour.
        AiProvider::Claude => if model_ok(w) && (w.starts_with("claude") || matches!(w, "haiku" | "sonnet" | "opus" | "fable")) { w.to_owned() } else { "haiku".to_owned() },
        _ => String::new(),
    }
}

/// How to start the ACP adapter for `provider`: npx with an exact version, the player's own CLI, a clean environment.
pub(crate) fn agent_spec(provider: AiProvider, tools: &Tools, wanted_model: &str, var: &dyn Fn(&str) -> Option<String>) -> Option<AcpSpec> {
    let npx = tools.npx.clone()?;
    let node = tools.node.clone()?;
    let (package, cli) = match provider { AiProvider::Claude => (CLAUDE_ADAPTER, tools.claude.clone()?), AiProvider::ChatGpt => (CODEX_ADAPTER, tools.codex.clone()?), _ => return None };
    let dirs: Vec<PathBuf> = [&npx, &node, &cli].iter().filter_map(|p| p.parent().map(Path::to_path_buf)).collect();
    let mut env = clean_env(&dirs, var);
    let cli = cli.to_string_lossy().into_owned();
    match provider {
        // The CLI the player signed in with, so its saved sign-in is found.
        AiProvider::Claude => env.extend([("CLAUDE_CODE_EXECUTABLE".to_owned(), cli), ("CLAUDE_AGENT_ACP_PROTOCOL".to_owned(), "v1".to_owned())]),
        // Read-only sandbox, and never open a browser to sign in on the player's behalf.
        _ => env.extend([("CODEX_PATH".to_owned(), cli), ("INITIAL_AGENT_MODE".to_owned(), "read-only".to_owned()), ("NO_BROWSER".to_owned(), "1".to_owned())]),
    }
    Some(AcpSpec { provider, program: npx, args: vec!["--yes".into(), "--prefer-offline".into(), package.into()], env, model: agent_model(provider, wanted_model) })
}

// ---------- choosing and starting ----------

use crate::{acp::{self, Acp}, api_model, http::Fail, lock, ollama::best_qwen, KeySource, Route, Shared};
use std::{process::{Child, Command, Stdio}, sync::atomic::{AtomicI32, Ordering::Relaxed}, time::{Duration, Instant}};

/// What the player's computer is called in the provider rows.
const MACHINE: &str = if cfg!(windows) { "PC" } else { "Mac" };
const PROBE: Duration = Duration::from_millis(600);
const OLLAMA_START: Duration = Duration::from_secs(20);
const RETRY_AFTER_FAILED_START: Duration = Duration::from_secs(60);

fn tools_of(s: &Shared) -> Tools { s.tools.clone().unwrap_or_else(|| discover(&search_dirs(&|k| s.var(k)))) }

fn key_row(s: &Shared) -> (bool, String) {
    match (s.key(), s.source()) {
        (Some(k), KeySource::Env) => (true, format!("Key {} from GAME_AI_KEY", k.hint())), (Some(k), _) => (true, format!("Key {} from {}", k.hint(), if cfg!(windows) { "Credential Manager" } else { "the Keychain" })),
        (None, _) => (false, "No key yet".to_owned()),
    }
}
fn agent_row(s: &Shared, tools: &Tools, p: AiProvider) -> (bool, String) {
    let (label, cli, missing) = if p == AiProvider::Claude { ("Claude", &tools.claude, "Install Claude Code and sign in to use Claude") } else { ("ChatGPT", &tools.codex, "Install Codex to use ChatGPT") };
    if s.agent_spec.is_some() { return (true, format!("Uses your {label} sign-in and subscription")); }
    if cli.is_none() { return (false, missing.to_owned()); }
    if tools.npx.is_none() || tools.node.is_none() { return (false, format!("Install Node.js to use {label}")); }
    (true, format!("Uses your {label} sign-in and subscription"))
}
fn auto_row(route: &Route) -> (bool, String) {
    (true, match route { Route::Local { model } => format!("Using {model} on this {}", MACHINE), Route::ApiKey { .. } => "Using your API key".to_owned(), _ => "Nothing is set up, so the game imagines by itself".to_owned() })
}
fn rows(auto: (bool, String), local: (bool, String), claude: (bool, String), chatgpt: (bool, String), key: (bool, String)) -> Vec<(AiProvider, bool, String)> {
    vec![(AiProvider::Auto, auto.0, auto.1), (AiProvider::Local, local.0, local.1), (AiProvider::Claude, claude.0, claude.1), (AiProvider::ChatGpt, chatgpt.0, chatgpt.1),
        (AiProvider::ApiKey, key.0, key.1), (AiProvider::Off, true, "The game imagines by itself".to_owned())]
}

/// What can be said before anything has been asked of the network: which programs exist and whether there is a key.
pub(crate) fn first_look(s: &Shared) -> Vec<(AiProvider, bool, String)> {
    let tools = tools_of(s);
    let local = if tools.ollama.is_some() { (true, "Looking for Ollama\u{2026}".to_owned()) } else { (false, format!("Install Ollama to imagine on this {MACHINE}")) };
    rows(auto_row(&s.route()), local, agent_row(s, &tools, AiProvider::Claude), agent_row(s, &tools, AiProvider::ChatGpt), key_row(s))
}

/// SIGTERM, two seconds of patience, then SIGKILL. Always reaps.
pub(crate) fn stop_child(child: &mut Option<Child>, pid: &AtomicI32) {
    let Some(mut c) = child.take() else { return };
    pid.store(0, Relaxed);
    acp::kill_group(c.id() as i32, acp::SIGTERM);
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(2) { if matches!(c.try_wait(), Ok(Some(_))) { return; } std::thread::sleep(Duration::from_millis(20)); }
    acp::kill_group(c.id() as i32, acp::SIGKILL);
    let _ = c.kill();
    let _ = c.wait();
}

/// `ollama serve` as a child we own, listening where the game looks for it. Only ever for an explicit `Local`.
fn start_ollama(s: &Shared, bin: &Path) -> bool {
    #[cfg(unix)]
    use std::os::unix::process::CommandExt;
    if lock(&s.retry_ollama_at).is_some_and(|t| Instant::now() < t) || s.closing.load(Relaxed) { return false; }
    let mut child = lock(&s.ollama_child);
    if child.is_some() { return true; }
    let dirs: Vec<PathBuf> = bin.parent().map(Path::to_path_buf).into_iter().collect();
    let host = s.ollama.base.trim_start_matches("http://").to_owned();
    let mut cmd = Command::new(bin);
    cmd.arg("serve").env_clear().envs(acp::clean_env(&dirs, &|k| s.var(k))).env("OLLAMA_HOST", host).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(unix)]
    cmd.process_group(0);
    #[cfg(windows)]
    crate::platform_windows::detach(&mut cmd);
    let spawned = cmd.spawn();
    #[cfg(windows)]
    if let Ok(c) = &spawned { crate::platform_windows::adopt(c); }
    match spawned { Ok(c) => { s.ollama_pid.store(c.id() as i32, Relaxed); *child = Some(c); true } Err(_) => false }
}

fn stop_agent(s: &Shared) {
    s.agent_ready.store(false, Relaxed);
    let old = lock(&s.agent).take();
    s.agent_pid.store(0, Relaxed);
    drop(old);
}

/// Makes sure the agent for `provider` is running with a session open. The error is the sentence the options screen shows.
fn ensure_agent(s: &Shared, provider: AiProvider, tools: &Tools, wanted: &str) -> Result<(), String> {
    let label = if provider == AiProvider::Claude { "Claude" } else { "ChatGPT" };
    let model = agent_model(provider, wanted);
    let mut agent = lock(&s.agent);
    if agent.as_ref().is_some_and(|a| !a.dead() && a.is(provider, &model)) { s.agent_ready.store(true, Relaxed); return Ok(()); }
    s.agent_ready.store(false, Relaxed);
    *agent = None;
    s.agent_pid.store(0, Relaxed);
    // After a failed start the same reason stands for a minute, instead of starting the program over and over.
    if let Some((until, why)) = &*lock(&s.retry_agent_at) && Instant::now() < *until { return Err(why.clone()); }
    let spec = match &s.agent_spec { Some(fixed) => Some(acp::AcpSpec { provider, model, ..fixed.clone() }), None => agent_spec(provider, tools, wanted, &|k| s.var(k)) };
    let Some(spec) = spec else { return Err(format!("{label} is not installed")) };
    let cwd = { let mut dir = lock(&s.agent_cwd); if dir.is_none() { *dir = acp::empty_cwd(); } dir.clone() };
    let Some(cwd) = cwd else { return Err(format!("{label} did not start")) };
    s.warming.store(true, Relaxed);
    match Acp::start(spec, &cwd, acp::START_TIMEOUT) {
        Ok(a) if !s.closing.load(Relaxed) => { s.agent_pid.store(a.pid(), Relaxed); *agent = Some(a); s.agent_ready.store(true, Relaxed); Ok(()) }
        Ok(_) => Err(format!("{label} did not start")),
        Err(f) => {
            let why = match f { Fail::Auth => format!("{label} is not signed in. Sign in with its command in Terminal first"), Fail::Timeout => format!("{label} took too long to start"), _ => format!("{label} did not start") };
            *lock(&s.retry_agent_at) = Some((Instant::now() + RETRY_AFTER_FAILED_START, why.clone()));
            Err(why)
        }
    }
}

/// Looks at what is installed and running, starts what the chosen provider needs, and decides where requests go.
/// Runs on an AI thread: it may wait for a server or an agent to start.
pub(crate) fn refresh(s: &Shared) {
    let _one = lock(&s.refreshing);
    if s.closing.load(Relaxed) { return; }
    s.needs_refresh.store(false, Relaxed);
    let (chosen, wanted) = lock(&s.chosen).clone();
    let tools = tools_of(s);

    // The local model. Only an explicit `Local` may start the server; `Auto` uses it if it is already there.
    let mut models = s.ollama.models(PROBE).ok();
    let mut note = None;
    if chosen == AiProvider::Local {
        if models.is_none() && let Some(bin) = &tools.ollama {
            s.warming.store(true, Relaxed);
            let t = Instant::now();
            if start_ollama(s, bin) { while models.is_none() && t.elapsed() < OLLAMA_START && !s.closing.load(Relaxed) { std::thread::sleep(Duration::from_millis(150)); models = s.ollama.models(PROBE).ok(); } }
            if models.is_none() { note = Some("Ollama did not start"); stop_child(&mut lock(&s.ollama_child), &s.ollama_pid); *lock(&s.retry_ollama_at) = Some(Instant::now() + RETRY_AFTER_FAILED_START); }
        }
    } else {
        // A server we started for `Local` is stopped when the player picks something else. This is never a server the player started.
        let ours = lock(&s.ollama_child).is_some();
        stop_child(&mut lock(&s.ollama_child), &s.ollama_pid);
        if ours { models = s.ollama.models(PROBE).ok(); lock(&s.warmed).clear(); }
    }
    let running = models.is_some();
    let local_model = models.as_deref().and_then(|m| best_qwen(m, &wanted, s.ram));
    let local = match (tools.ollama.is_some() || running, running, &local_model) {
        (false, ..) => (false, format!("Install Ollama to imagine on this {MACHINE}")),
        (_, false, _) => match note { Some(n) => (false, n.to_owned()), None => (true, "Ollama is installed but not running; the game starts it when you pick this".to_owned()) },
        (_, true, None) => (false, "Ollama has no Qwen model. In Terminal: ollama pull qwen2.5:7b".to_owned()),
        (_, true, Some(m)) => (true, format!("{m} is ready")),
    };

    let has_key = s.key().is_some();
    let (mut claude, mut chatgpt) = (agent_row(s, &tools, AiProvider::Claude), agent_row(s, &tools, AiProvider::ChatGpt));
    let with_key = || if has_key { Route::ApiKey { model: api_model(&wanted) } } else { Route::Off };
    let automatic = match &local_model { Some(m) => Route::Local { model: m.clone() }, None => with_key() };
    let mut route = match chosen {
        AiProvider::Off => Route::Off,
        AiProvider::ApiKey => with_key(),
        AiProvider::Local => local_model.clone().map(|model| Route::Local { model }).unwrap_or(Route::Off),
        AiProvider::Auto => automatic.clone(),
        AiProvider::Claude if claude.0 => Route::Agent { provider: chosen, model: agent_model(chosen, &wanted) },
        AiProvider::ChatGpt if chatgpt.0 => Route::Agent { provider: chosen, model: agent_model(chosen, &wanted) },
        AiProvider::Claude | AiProvider::ChatGpt => Route::Off,
    };
    match &route {
        Route::Agent { provider, .. } => if let Err(why) = ensure_agent(s, *provider, &tools, &wanted) {
            if *provider == AiProvider::Claude { claude = (false, why); } else { chatgpt = (false, why); }
            route = Route::Off;
        },
        _ => stop_agent(s),
    }
    // Load the local model now, so the first thing the player makes is not the one that waits for it.
    if let Route::Local { model } = &route && *lock(&s.warmed) != *model {
        s.warming.store(true, Relaxed);
        if s.ollama.warm(model, Duration::from_secs(90)) { *lock(&s.warmed) = model.clone(); }
    }
    // A change made while this ran (a key typed in, another provider picked) is looked at again rather than overwritten.
    if *lock(&s.chosen) != (chosen, wanted) { s.needs_refresh.store(true, Relaxed); return; }
    if s.key().is_some() != has_key { s.needs_refresh.store(true, Relaxed); }
    *lock(&s.available) = rows(auto_row(&automatic), local, claude, chatgpt, key_row(s));
    *lock(&s.available_at) = Some(Instant::now());
    s.set_route(route);
    s.warming.store(false, Relaxed);
}
