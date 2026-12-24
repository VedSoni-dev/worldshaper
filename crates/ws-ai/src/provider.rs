//! Which programs are on this Mac, how each provider is started, and where requests go. An app launched from Finder has
//! a bare PATH, so the usual install places are searched as well.
use crate::{acp::{self, clean_env, Acp, AcpSpec, CLAUDE_ADAPTER, CODEX_ADAPTER}, api_model, http::Fail, lock, ollama::best_qwen, server::Server, DetectedAgent, KeySource, Route, Shared};
use std::{path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{atomic::{AtomicI32, Ordering::Relaxed}, Arc}, time::{Duration, Instant}};
use ws_types::AiProvider;

#[derive(Clone, Debug, Default)]
pub(crate) struct Tools { pub npx: Option<PathBuf>, pub node: Option<PathBuf>, pub claude: Option<PathBuf>, pub codex: Option<PathBuf>, pub ollama: Option<PathBuf>, /** Every place programs are looked for. */ pub dirs: Vec<PathBuf> }

#[cfg(windows)]
pub(crate) use crate::platform_windows::{find, search_dirs};
#[cfg(not(windows))]
pub(crate) fn search_dirs(var: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = var("PATH").unwrap_or_default().split(':').filter(|d| d.starts_with('/')).map(PathBuf::from).collect();
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    if let Some(home) = var("HOME").filter(|h| h.starts_with('/')).map(PathBuf::from) {
        dirs.extend([".local/bin", ".volta/bin", ".npm-global/bin", ".bun/bin", ".cargo/bin", "go/bin", ".deno/bin", "Library/pnpm", ".opencode/bin", ".codex/bin", ".claude/local"].map(|d| home.join(d)));
        // The newest Node that nvm installed, where its global npm packages live.
        let mut nvm: Vec<PathBuf> = std::fs::read_dir(home.join(".nvm/versions/node")).into_iter().flatten().flatten().map(|e| e.path().join("bin")).collect();
        nvm.sort();
        dirs.extend(nvm.pop());
    }
    dirs.extend(["/usr/bin", "/bin", "/Applications/Ollama.app/Contents/Resources"].map(PathBuf::from));
    let mut seen = Vec::new();
    dirs.retain(|d| if seen.contains(d) { false } else { seen.push(d.clone()); true });
    dirs
}

#[cfg(windows)]
fn is_program(p: &Path) -> bool { std::fs::metadata(p).map(|m| m.is_file()).unwrap_or(false) }
#[cfg(not(windows))]
fn is_program(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0).unwrap_or(false)
}
#[cfg(not(windows))]
pub(crate) fn find(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> { dirs.iter().map(|d| d.join(name)).find(|p| is_program(p)) }

pub(crate) fn discover(dirs: &[PathBuf]) -> Tools {
    Tools { npx: find("npx", dirs), node: find("node", dirs), claude: find("claude", dirs), codex: find("codex", dirs), ollama: find("ollama", dirs), dirs: dirs.to_vec() }
}

/// A model name that is safe to hand to a program as an argument or option.
pub(crate) fn model_ok(m: &str) -> bool { !m.is_empty() && m.len() <= 96 && m.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b':' | b'@' | b'/')) }

/// The model each agent runs when the player named none, or named one that belongs to another provider.
pub(crate) fn agent_model(provider: AiProvider, wanted: &str) -> String {
    let w = wanted.trim();
    let claude = model_ok(w) && (w.starts_with("claude") || matches!(w, "haiku" | "sonnet" | "opus" | "fable"));
    match provider {
        // A small, fast model: this spends the player's own subscription on names and one-line flavour.
        AiProvider::Claude => if claude { w.to_owned() } else { "haiku".to_owned() },
        // Only the Claude adapter is known to take a model this way; other agents keep their own choice.
        AiProvider::Agent if claude => w.to_owned(),
        _ => String::new(),
    }
}

/// How to start the ACP adapter for Claude or ChatGPT: npx with an exact version, the player's own CLI, a clean environment.
pub(crate) fn agent_spec(provider: AiProvider, tools: &Tools, wanted_model: &str, var: &dyn Fn(&str) -> Option<String>) -> Option<AcpSpec> {
    let npx = tools.npx.clone()?;
    let node = tools.node.clone()?;
    let (package, cli, name) = match provider { AiProvider::Claude => (CLAUDE_ADAPTER, tools.claude.clone()?, "Claude"), AiProvider::ChatGpt => (CODEX_ADAPTER, tools.codex.clone()?, "ChatGPT"), _ => return None };
    let dirs: Vec<PathBuf> = [&npx, &node, &cli].iter().filter_map(|p| p.parent().map(Path::to_path_buf)).collect();
    let mut env = clean_env(&dirs, var);
    let cli = cli.to_string_lossy().into_owned();
    match provider {
        // The CLI the player signed in with, so its saved sign-in is found.
        AiProvider::Claude => env.extend([("CLAUDE_CODE_EXECUTABLE".to_owned(), cli), ("CLAUDE_AGENT_ACP_PROTOCOL".to_owned(), "v1".to_owned())]),
        // Read-only sandbox, and never open a browser to sign in on the player's behalf.
        _ => env.extend([("CODEX_PATH".to_owned(), cli), ("INITIAL_AGENT_MODE".to_owned(), "read-only".to_owned()), ("NO_BROWSER".to_owned(), "1".to_owned())]),
    }
    let model = agent_model(provider, wanted_model);
    Some(AcpSpec { provider, name: name.into(), program: npx, args: vec!["--yes".into(), "--prefer-offline".into(), package.into()], env, id: format!("{provider:?}|{model}"), model })
}

// ---------- a command the player typed or picked ----------

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct CommandLine { pub env: Vec<(String, String)>, pub argv: Vec<String> }

/// Splits a command the way a shell would split plain words and quotes, and does nothing else a shell does:
/// no variables, no pipes, no globbing, no substitution. Leading `NAME=value` words set the agent's environment.
pub(crate) fn split_command(s: &str) -> Result<CommandLine, String> {
    let s = s.trim();
    if s.is_empty() { return Err("Pick a detected agent or type its command, for example: gemini --acp".into()); }
    if s.len() > 1000 || s.chars().any(|c| c.is_control()) { return Err("That is not a command the game can run".into()); }
    let (mut words, mut word, mut open, mut quote) = (Vec::new(), String::new(), false, None::<char>);
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some('"'), '\\') => word.push(chars.next().ok_or("That command ends in the middle of a quote")?),
            (Some(_), c) => word.push(c),
            (None, '\'' | '"') => { quote = Some(c); open = true; }
            (None, '\\') => { word.push(chars.next().ok_or("That command ends with a lone backslash")?); open = true; }
            (None, c) if c.is_whitespace() => if open { words.push(std::mem::take(&mut word)); open = false; },
            (None, '|' | ';' | '&' | '<' | '>' | '`' | '$' | '(' | ')') => return Err("Only a program and its options: the game does not run pipes or shell syntax".into()),
            (None, c) => { word.push(c); open = true; }
        }
    }
    if quote.is_some() { return Err("That command has a quote that never closes".into()); }
    if open { words.push(word); }
    let mut env = Vec::new();
    while let Some((k, v)) = words.first().and_then(|w| w.split_once('=')).filter(|(k, _)| !k.is_empty() && k.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_') && !k.as_bytes()[0].is_ascii_digit()) {
        // Nothing that changes which code the child loads.
        if matches!(k, "PATH" | "HOME" | "NODE_OPTIONS" | "PYTHONPATH" | "PYTHONSTARTUP" | "BASH_ENV" | "ENV") || k.starts_with("DYLD_") || k.starts_with("LD_") { return Err(format!("{k} cannot be set for an agent")); }
        env.push((k.to_owned(), v.to_owned()));
        words.remove(0);
    }
    if words.is_empty() { return Err("That sets variables but names no program".into()); }
    if words.len() > 40 { return Err("That command has too many parts".into()); }
    Ok(CommandLine { env, argv: words })
}

/// Writes a word so that `split_command` reads it back unchanged.
fn quoted(w: &str) -> String {
    if !w.is_empty() && w.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/' | b'=' | b':' | b'@' | b'+' | b',')) { w.to_owned() } else { format!("'{}'", w.replace('\'', "'\\''")) }
}
pub(crate) fn join_command(env: &[(&str, &str)], argv: &[&str]) -> String {
    env.iter().map(|(k, v)| format!("{k}={}", quoted(v))).chain(argv.iter().map(|w| quoted(w))).collect::<Vec<_>>().join(" ")
}

/// A typed command as something to start: the program found without a shell, its options as they are, a clean environment.
pub(crate) fn command_spec(target: &str, tools: &Tools, wanted_model: &str, var: &dyn Fn(&str) -> Option<String>) -> Result<AcpSpec, String> {
    let line = split_command(target)?;
    let first = &line.argv[0];
    let home = var("HOME").filter(|h| h.starts_with('/'));
    let program = if let Some(rest) = first.strip_prefix("~/") { home.map(|h| PathBuf::from(h).join(rest)).filter(|p| is_program(p)) }
        else if first.contains('/') { Some(PathBuf::from(first)).filter(|p| p.is_absolute() && is_program(p)) }
        else { find(first, &tools.dirs) };
    let short = Path::new(first).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| first.clone());
    let Some(program) = program else { return Err(format!("{short} was not found on this {MACHINE}")) };
    // Scripts that start with `#!/usr/bin/env node` need Node on their path, wherever it was installed.
    let mut dirs: Vec<PathBuf> = [Some(&program), tools.node.as_ref(), tools.npx.as_ref()].into_iter().flatten().filter_map(|p| p.parent().map(Path::to_path_buf)).collect();
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    let mut env = clean_env(&dirs, var);
    env.extend(line.env);
    let model = agent_model(AiProvider::Agent, wanted_model);
    let name = KNOWN.iter().find(|k| k.bin == short).map(|k| k.name.to_owned()).unwrap_or(short);
    Ok(AcpSpec { provider: AiProvider::Agent, name, program, args: line.argv[1..].to_vec(), env, id: format!("Agent|{model}|{}", target.trim()), model })
}

// ---------- known agents ----------

/// Where a launch command comes from. Nothing here was guessed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Proof { /** Run for real from this game. */ Tested, /** Flags from the public ACP registry and the command name from the published package. */ Registry, /** Flags from the registry; the command name is the one in its release archive. */ RegistryFlags }

struct Known { bin: &'static str, name: &'static str, args: &'static [&'static str], env: &'static [(&'static str, &'static str)], proof: Proof }
const fn known(bin: &'static str, name: &'static str, args: &'static [&'static str], proof: Proof) -> Known { Known { bin, name, args, env: &[], proof } }

/// From https://cdn.agentclientprotocol.com/registry/v1/latest/registry.json, read 2026-12-24. Agents whose command is an
/// everyday word (bob, nova, pool, duo, muse, harn) are left out: finding a program of that name proves nothing.
const KNOWN: &[Known] = &[
    known("gemini", "Gemini CLI", &["--acp"], Proof::Registry), known("qwen", "Qwen Code", &["--acp"], Proof::Registry),
    known("copilot", "GitHub Copilot", &["--acp"], Proof::Registry), known("cline", "Cline", &["--acp"], Proof::Registry),
    Known { bin: "auggie", name: "Auggie", args: &["--acp"], env: &[("AUGMENT_DISABLE_AUTO_UPDATE", "1")], proof: Proof::Registry },
    Known { bin: "droid", name: "Factory Droid", args: &["exec", "--output-format", "acp-daemon"], env: &[("DROID_DISABLE_AUTO_UPDATE", "true"), ("FACTORY_DROID_AUTO_UPDATE_ENABLED", "false")], proof: Proof::Registry },
    known("grok", "Grok Build", &["agent", "stdio"], Proof::Registry), known("kilo", "Kilo", &["acp"], Proof::Registry), known("kimi", "Kimi Code", &["acp"], Proof::Registry),
    known("codebuddy", "Codebuddy Code", &["--acp"], Proof::Registry), known("qodercli", "Qoder CLI", &["--acp"], Proof::Registry), known("dimcode", "DimCode", &["acp"], Proof::Registry),
    known("dirac", "Dirac", &["--acp"], Proof::Registry), known("pi-acp", "pi", &[], Proof::Registry), known("glm-acp-agent", "GLM Agent", &[], Proof::Registry),
    known("deepagents-acp", "DeepAgents", &[], Proof::Registry), known("sigit", "siGit Code", &[], Proof::Registry),
    known("claude-agent-acp", "Claude Code", &[], Proof::Registry), known("codex-acp", "Codex", &[], Proof::Registry),
    known("goose", "goose", &["acp"], Proof::RegistryFlags), known("opencode", "OpenCode", &["acp"], Proof::RegistryFlags), known("cursor-agent", "Cursor", &["acp"], Proof::RegistryFlags),
    known("kiro-cli", "Kiro CLI", &["acp"], Proof::RegistryFlags), known("devin", "Devin", &["acp"], Proof::RegistryFlags), known("junie", "Junie", &["--acp=true"], Proof::RegistryFlags),
    known("amp-acp", "Amp", &[], Proof::RegistryFlags), known("vibe-acp", "Mistral Vibe", &[], Proof::RegistryFlags), known("stakpak", "Stakpak", &["acp"], Proof::RegistryFlags),
    Known { bin: "vtcode", name: "VT Code", args: &["acp"], env: &[("VT_ACP_ENABLED", "1"), ("VT_ACP_ZED_ENABLED", "1")], proof: Proof::RegistryFlags },
    known("crow-cli", "crow-cli", &["acp"], Proof::RegistryFlags), known("autohand", "Autohand Code", &["--acp"], Proof::RegistryFlags), known("kimchi", "Kimchi", &["--mode", "acp"], Proof::RegistryFlags),
    known("antigravity", "Google Antigravity", &["acp", "--process-per-session"], Proof::RegistryFlags), known("cortex", "Cortex Code", &["acp", "serve"], Proof::RegistryFlags),
    known("corust-agent-acp", "Corust Agent", &[], Proof::RegistryFlags), known("fast-agent-acp", "fast-agent", &["-x"], Proof::RegistryFlags),
];

fn proof_note(p: Proof) -> &'static str {
    match p { Proof::Tested => "Tested with this game", Proof::Registry => "Launch options from the ACP registry; not yet run with this game", Proof::RegistryFlags => "Launch options from the ACP registry, command name assumed; not yet run with this game" }
}

/// Every ACP agent found on this Mac, with the command to put in `ai_target`. Only looks at the disk; nothing is started.
pub(crate) fn detect(tools: &Tools) -> Vec<DetectedAgent> {
    let mut out = Vec::new();
    let node = tools.npx.is_some() && tools.node.is_some();
    // The two CLIs that need an adapter in front of them, run by npx at a pinned version.
    for (cli, name, package, env, proof) in [(&tools.claude, "Claude Code", CLAUDE_ADAPTER, "CLAUDE_CODE_EXECUTABLE", Proof::Tested), (&tools.codex, "Codex", CODEX_ADAPTER, "CODEX_PATH", Proof::Registry)] {
        let Some(cli) = cli else { continue };
        let npx = tools.npx.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| "npx".to_owned());
        let command = join_command(&[(env, &cli.to_string_lossy())], &[&npx, "--yes", "--prefer-offline", package]);
        let note = if node { format!("{}. Uses your {name} sign-in", proof_note(proof)) } else { format!("Install Node.js to use {name}") };
        out.push(DetectedAgent { name: name.to_owned(), command, ready: node, note, verified: proof == Proof::Tested });
    }
    for k in KNOWN {
        let Some(path) = find(k.bin, &tools.dirs) else { continue };
        let path = path.to_string_lossy().into_owned();
        let argv: Vec<&str> = std::iter::once(path.as_str()).chain(k.args.iter().copied()).collect();
        out.push(DetectedAgent { name: k.name.to_owned(), command: join_command(k.env, &argv), ready: true, note: proof_note(k.proof).to_owned(), verified: k.proof == Proof::Tested });
    }
    out
}

// ---------- the Ollama server we start ----------

/// What the player's computer is called in the provider rows.
const MACHINE: &str = if cfg!(windows) { "PC" } else { "Mac" };
const PROBE: Duration = Duration::from_millis(600);
const SERVER_PROBE: Duration = Duration::from_secs(4);
const OLLAMA_START: Duration = Duration::from_secs(20);
const RETRY_AFTER_FAILED_START: Duration = Duration::from_secs(60);
const CHILD_FILE: &str = "ollama-child.json";

/// When a process started, in microseconds since 1970. With its pid this names one process for good: a reused pid has another start time.
pub(crate) fn started_at(pid: i32) -> Option<u64> {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: the buffer is a zeroed proc_bsdinfo of exactly the size passed; the kernel fills it or returns <= 0.
        let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
        let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
        let got = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&mut info as *mut libc::proc_bsdinfo).cast(), size) };
        if got == size { return Some(info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec); }
    }
    let _ = pid;
    None
}
#[cfg(unix)]
fn alive(pid: i32) -> bool { pid > 1 && unsafe { libc::kill(pid, 0) == 0 } }
/// Windows keeps no record of a server it started (its job object ends it with the game), so this is never asked about a live one.
#[cfg(windows)]
fn alive(_pid: i32) -> bool { false }

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ChildRecord { pid: i32, started: u64, /** The game that started it. */ owner: i32 }

/// A game that was killed hard leaves its `ollama serve` running. The next start finds the record and stops exactly that process:
/// same pid and same start time, and only when the game that started it is gone.
pub(crate) fn reap_stale_ollama(s: &Shared) {
    let path = s.dir.join(CHILD_FILE);
    if std::fs::metadata(&path).map(|m| m.len() > 256).unwrap_or(true) { return; }
    let Some(rec) = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<ChildRecord>(&b).ok()) else { let _ = std::fs::remove_file(&path); return };
    // Another game that is still running started it: a process older than the server, under the recorded pid.
    if started_at(rec.owner).is_some_and(|t| t <= rec.started) && rec.owner != std::process::id() as i32 { return; }
    if rec.pid > 1 && started_at(rec.pid) == Some(rec.started) {
        log::warn!("ai: stopping an Ollama server left behind by an earlier run");
        acp::kill_group(rec.pid, acp::SIGTERM);
        let t = Instant::now();
        while alive(rec.pid) && t.elapsed() < Duration::from_secs(2) { std::thread::sleep(Duration::from_millis(20)); }
        if alive(rec.pid) && started_at(rec.pid) == Some(rec.started) { acp::kill_group(rec.pid, acp::SIGKILL); }
    }
    let _ = std::fs::remove_file(&path);
}
/// SIGTERM, two seconds of patience, then SIGKILL. Always reaps.
pub(crate) fn stop_child(child: &mut Option<Child>, pid: &AtomicI32, dir: &Path) {
    let Some(mut c) = child.take() else { return };
    pid.store(0, Relaxed);
    acp::kill_group(c.id() as i32, acp::SIGTERM);
    let t = Instant::now();
    let mut gone = false;
    while !gone && t.elapsed() < Duration::from_secs(2) { gone = matches!(c.try_wait(), Ok(Some(_))); if !gone { std::thread::sleep(Duration::from_millis(20)); } }
    if !gone { acp::kill_group(c.id() as i32, acp::SIGKILL); let _ = c.kill(); let _ = c.wait(); }
    let _ = std::fs::remove_file(dir.join(CHILD_FILE));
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
    cmd.arg("serve").env_clear().envs(clean_env(&dirs, &|k| s.var(k))).env("OLLAMA_HOST", host).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(unix)]
    cmd.process_group(0);
    #[cfg(windows)]
    crate::platform_windows::detach(&mut cmd);
    let Ok(c) = cmd.spawn() else { return false };
    #[cfg(windows)]
    crate::platform_windows::adopt(&c);
    let pid = c.id() as i32;
    // Written before anything else can go wrong, so even a crash in the next instant leaves a trace of what to stop.
    if let Some(started) = started_at(pid) && std::fs::create_dir_all(&s.dir).is_ok() && let Ok(b) = serde_json::to_vec(&ChildRecord { pid, started, owner: std::process::id() as i32 }) { let _ = std::fs::write(s.dir.join(CHILD_FILE), b); }
    s.ollama_pid.store(pid, Relaxed);
    *child = Some(c);
    true
}

// ---------- choosing and starting ----------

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
/// The typed command, judged without starting it.
fn command_row(s: &Shared, tools: &Tools, target: &str) -> (bool, String) {
    if s.agent_spec.is_some() && !target.trim().is_empty() { return (true, "Runs your agent with no tools and no files".to_owned()); }
    match command_spec(target, tools, "", &|k| s.var(k)) { Ok(spec) => (true, format!("Runs {} with no tools and no files", spec.name)), Err(why) => (false, why) }
}
fn server_row(target: &str) -> (bool, String) {
    if target.trim().is_empty() { return (false, "Type the address of a server, for example http://localhost:1234/v1".to_owned()); }
    match Server::new(target) { Some(sv) => (true, format!("Will ask {}", sv.host)), None => (false, format!("A server address starts with https://, or with http://localhost for one on this {MACHINE}")) }
}
fn auto_row(route: &Route) -> (bool, String) {
    (true, match route { Route::Local { model } => format!("Using {model} on this {MACHINE}"), Route::ApiKey { .. } => "Using your API key".to_owned(), _ => "Nothing is set up, so the game imagines by itself".to_owned() })
}
struct Rows { auto: (bool, String), local: (bool, String), claude: (bool, String), chatgpt: (bool, String), agent: (bool, String), server: (bool, String), key: (bool, String) }
impl Rows {
    fn list(self) -> Vec<(AiProvider, bool, String)> {
        let off = (true, "The game imagines by itself".to_owned());
        // In the order of `AiProvider::ALL`.
        AiProvider::ALL.iter().map(|p| { let r = match p { AiProvider::Auto => &self.auto, AiProvider::Local => &self.local, AiProvider::Claude => &self.claude, AiProvider::ChatGpt => &self.chatgpt, AiProvider::Agent => &self.agent, AiProvider::Server => &self.server, AiProvider::ApiKey => &self.key, AiProvider::Off => &off }; (*p, r.0, r.1.clone()) }).collect()
    }
}

/// What can be said before anything has been asked of the network: which programs exist and whether there is a key.
pub(crate) fn first_look(s: &Shared) -> Vec<(AiProvider, bool, String)> {
    let tools = tools_of(s);
    let target = lock(&s.chosen).2.clone();
    let local = if tools.ollama.is_some() { (true, "Looking for Ollama\u{2026}".to_owned()) } else { (false, format!("Install Ollama to imagine on this {MACHINE}")) };
    *lock(&s.detected) = detect(&tools);
    Rows { auto: auto_row(&s.route()), local, claude: agent_row(s, &tools, AiProvider::Claude), chatgpt: agent_row(s, &tools, AiProvider::ChatGpt), agent: command_row(s, &tools, &target), server: server_row(&target), key: key_row(s) }.list()
}

fn stop_agent(s: &Shared) {
    s.agent_ready.store(false, Relaxed);
    let old = lock(&s.agent).take();
    s.agent_pid.store(0, Relaxed);
    drop(old);
}

/// Makes sure the agent for `provider` is running with a session open. The error is the sentence the options screen shows.
fn ensure_agent(s: &Shared, provider: AiProvider, tools: &Tools, wanted: &str, target: &str) -> Result<String, String> {
    let spec = match (&s.agent_spec, provider) {
        // Tests: the fake agent, under whatever provider is being tried.
        (Some(fixed), _) => { let model = agent_model(provider, wanted); Ok(AcpSpec { provider, id: format!("{provider:?}|{model}|{}", target.trim()), model, ..fixed.clone() }) }
        (None, AiProvider::Agent) => command_spec(target, tools, wanted, &|k| s.var(k)),
        (None, _) => agent_spec(provider, tools, wanted, &|k| s.var(k)).ok_or_else(|| "It is not installed".to_owned()),
    }?;
    let mut agent = lock(&s.agent);
    if let Some(a) = agent.as_ref() && !a.dead() && a.is(&spec.id) { s.agent_ready.store(true, Relaxed); return Ok(a.name.clone()); }
    s.agent_ready.store(false, Relaxed);
    *agent = None;
    s.agent_pid.store(0, Relaxed);
    // After a failed start the same reason stands for a minute, instead of starting the program over and over.
    if let Some((until, id, why)) = &*lock(&s.retry_agent_at) && Instant::now() < *until && *id == spec.id { return Err(why.clone()); }
    let cwd = { let mut dir = lock(&s.agent_cwd); if dir.is_none() { *dir = acp::empty_cwd(); } dir.clone() };
    let Some(cwd) = cwd else { return Err(format!("{} did not start", spec.name)) };
    s.warming.store(true, Relaxed);
    let id = spec.id.clone();
    match Acp::start(spec, &cwd, s.agent_start) {
        Ok(a) if !s.closing.load(Relaxed) => { let name = a.name.clone(); s.agent_pid.store(a.pid(), Relaxed); *agent = Some(a); s.agent_ready.store(true, Relaxed); Ok(name) }
        Ok(a) => Err(format!("{} did not start", a.name)),
        Err((f, name)) => {
            let why = match f {
                Fail::Auth => format!("Sign in to {name} first, then try again"), Fail::Timeout => format!("{name} took too long to start"),
                Fail::Shape => format!("{name} does not speak ACP the way the game does"), _ => format!("{name} did not start. Check that the command speaks ACP"),
            };
            *lock(&s.retry_agent_at) = Some((Instant::now() + RETRY_AFTER_FAILED_START, id, why.clone()));
            Err(why)
        }
    }
}

/// Finds out what the chosen server offers. Only ever called for a server the player picked.
fn connect_server(s: &Shared, target: &str, wanted: &str) -> Result<(Arc<Server>, String, String), String> {
    let server = match lock(&s.server).as_ref() { Some((t, sv)) if t == target.trim() => sv.clone(), _ => Arc::new(Server::new(target).ok_or_else(|| server_row(target).1)?) };
    let key = s.server_key();
    let wanted = Some(wanted.trim()).filter(|w| model_ok(w)).map(str::to_owned);
    let (model, note) = match server.models(key.as_deref(), SERVER_PROBE) {
        Ok(list) => { let m = wanted.or_else(|| list.first().cloned()).unwrap_or_else(|| "default".to_owned()); (m.clone(), format!("Connected to {}, using {m}", server.host)) }
        Err(Fail::Status { code: 401 | 403, .. }) => return Err(if key.is_some() { format!("{} refused the key", server.host) } else { format!("{} wants a key", server.host) }),
        // No model list is not the end: many small servers only answer chat.
        Err(Fail::Status { .. }) | Err(Fail::Shape) => { let m = wanted.unwrap_or_else(|| "default".to_owned()); (m.clone(), format!("Connected to {}, using {m}", server.host)) }
        Err(_) => return Err(format!("Nothing answers at {}", server.host)),
    };
    *lock(&s.server) = Some((target.trim().to_owned(), server.clone()));
    Ok((server, model, note))
}

/// Looks at what is installed and running, starts what the chosen provider needs, and decides where requests go.
/// Runs on an AI thread: it may wait for a server or an agent to start.
pub(crate) fn refresh(s: &Shared) {
    let _one = lock(&s.refreshing);
    if s.closing.load(Relaxed) { return; }
    s.needs_refresh.store(false, Relaxed);
    if !s.reaped.swap(true, Relaxed) { reap_stale_ollama(s); }
    let (chosen, wanted, target) = lock(&s.chosen).clone();
    let tools = tools_of(s);
    *lock(&s.detected) = detect(&tools);

    // The local model. Only an explicit `Local` may start the server; `Auto` uses it if it is already there.
    let mut models = s.ollama.models(PROBE).ok();
    let mut note = None;
    if chosen == AiProvider::Local {
        if models.is_none() && let Some(bin) = &tools.ollama {
            s.warming.store(true, Relaxed);
            let t = Instant::now();
            if start_ollama(s, bin) { while models.is_none() && t.elapsed() < OLLAMA_START && !s.closing.load(Relaxed) { std::thread::sleep(Duration::from_millis(150)); models = s.ollama.models(PROBE).ok(); } }
            if models.is_none() { note = Some("Ollama did not start"); stop_child(&mut lock(&s.ollama_child), &s.ollama_pid, &s.dir); *lock(&s.retry_ollama_at) = Some(Instant::now() + RETRY_AFTER_FAILED_START); }
        }
    } else {
        // A server we started for `Local` is stopped when the player picks something else. This is never a server the player started.
        let ours = lock(&s.ollama_child).is_some();
        stop_child(&mut lock(&s.ollama_child), &s.ollama_pid, &s.dir);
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
    let mut rows = Rows { auto: (true, String::new()), local, claude: agent_row(s, &tools, AiProvider::Claude), chatgpt: agent_row(s, &tools, AiProvider::ChatGpt), agent: command_row(s, &tools, &target), server: server_row(&target), key: key_row(s) };
    let with_key = || if has_key { Route::ApiKey { model: api_model(&wanted) } } else { Route::Off };
    let automatic = match &local_model { Some(m) => Route::Local { model: m.clone() }, None => with_key() };
    rows.auto = auto_row(&automatic);
    let agent_route = |ok: bool| if ok { Route::Agent { provider: chosen, model: agent_model(chosen, &wanted), id: target.trim().to_owned() } } else { Route::Off };
    let mut route = match chosen {
        AiProvider::Off => Route::Off,
        AiProvider::ApiKey => with_key(),
        AiProvider::Local => local_model.clone().map(|model| Route::Local { model }).unwrap_or(Route::Off),
        AiProvider::Auto => automatic,
        AiProvider::Claude => agent_route(rows.claude.0), AiProvider::ChatGpt => agent_route(rows.chatgpt.0), AiProvider::Agent => agent_route(rows.agent.0),
        // Only a chosen server is ever spoken to, even just to ask what it offers.
        AiProvider::Server => match connect_server(s, &target, &wanted) {
            Ok((server, model, note)) => { rows.server = (true, note); Route::Server { small: server.local, capped: !server.local, model, id: target.trim().to_owned() } }
            Err(why) => { rows.server = (false, why); Route::Off }
        },
    };
    match &route {
        Route::Agent { provider, .. } => {
            let row = match provider { AiProvider::Claude => &mut rows.claude, AiProvider::ChatGpt => &mut rows.chatgpt, _ => &mut rows.agent };
            match ensure_agent(s, *provider, &tools, &wanted, &target) {
                Ok(name) => if *provider == AiProvider::Agent { *row = (true, format!("{name} is ready, with no tools and no files")); },
                Err(why) => { *row = (false, why); route = Route::Off; }
            }
        }
        _ => stop_agent(s),
    }
    // Load the local model now, so the first thing the player makes is not the one that waits for it.
    if let Route::Local { model } = &route && *lock(&s.warmed) != *model {
        s.warming.store(true, Relaxed);
        if s.ollama.warm(model, Duration::from_secs(90)) { *lock(&s.warmed) = model.clone(); }
    }
    // A change made while this ran (a key typed in, another provider picked) is looked at again rather than overwritten.
    if *lock(&s.chosen) != (chosen, wanted, target) { s.needs_refresh.store(true, Relaxed); return; }
    if s.key().is_some() != has_key { s.needs_refresh.store(true, Relaxed); }
    *lock(&s.available) = rows.list();
    *lock(&s.available_at) = Some(Instant::now());
    s.set_route(route);
    s.warming.store(false, Relaxed);
}
