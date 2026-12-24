//! A client for the Agent Client Protocol: JSON-RPC 2.0, one JSON object per line, over the stdio of a child process we start.
//! The child is the player's own agent (Claude Code, Codex, Gemini CLI, anything that speaks ACP), so prompts here contain player and
//! imported text and the agent is treated as hostile to the machine: it is offered no file or terminal capability, its own tools and
//! MCP servers are switched off as far as it allows, every permission request is refused, and a tool call it starts anyway ends the agent.
use crate::http::Fail;
use crossbeam_channel::{bounded, Receiver, RecvTimeoutError};
use serde_json::{json, Value};
use std::{io::{BufRead, BufReader, Read, Write}, path::{Path, PathBuf}, process::{Child, ChildStdin, Command, Stdio}, time::{Duration, Instant}};
use ws_types::AiProvider;

/// Exact versions, each published at least two weeks before it was pinned here (2026-12-24). Never `latest`.
pub(crate) const CLAUDE_ADAPTER: &str = "@agentclientprotocol/claude-agent-acp@0.116.0";
pub(crate) const CODEX_ADAPTER: &str = "@agentclientprotocol/codex-acp@2.13.0";
/// A fresh session after this many prompts, so one conversation never grows long or carries old player text far.
pub(crate) const PROMPTS_PER_SESSION: u32 = 20;
const LINE_MAX: u64 = 1 << 20;
const ANSWER_MAX: usize = 64 * 1024;
/// The first start may download the agent, and some agents are slow to wake.
pub(crate) const START_TIMEOUT: Duration = Duration::from_secs(180);
const SESSION_TIMEOUT: Duration = Duration::from_secs(60);

/// How to start an agent. Tests point this at a fake agent script.
#[derive(Clone, Debug)]
pub(crate) struct AcpSpec {
    pub provider: AiProvider, /** What the player calls it, until the agent says its own name. */ pub name: String,
    pub program: PathBuf, pub args: Vec<String>, /** The whole environment of the child. */ pub env: Vec<(String, String)>, pub model: String,
    /** Provider, model and command: a running agent is kept only while this stays the same. */ pub id: String,
}

/// The whole environment an agent gets: where to find its programs and the player's sign-in, and nothing else.
/// In particular GAME_AI_KEY and every other key in the game's environment stay behind.
#[cfg(not(windows))]
pub(crate) fn clean_env(path_dirs: &[PathBuf], var: &dyn Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    let mut dirs: Vec<String> = Vec::new();
    for d in path_dirs.iter().filter_map(|d| d.to_str()).chain(["/usr/bin", "/bin", "/usr/sbin", "/sbin"]) { if !dirs.iter().any(|x| x == d) { dirs.push(d.to_owned()); } }
    let mut env = vec![("PATH".to_owned(), dirs.join(":"))];
    for k in ENV_KEYS.iter().skip(1) { if let Some(v) = var(k) { env.push(((*k).to_owned(), v)); } }
    env
}
/// What the game remembers of its own environment for its children; PATH first.
#[cfg(not(windows))]
pub(crate) const ENV_KEYS: &[&str] = &["PATH", "HOME", "USER", "LOGNAME", "TMPDIR", "LANG", "LC_ALL", "SHELL"];
#[cfg(unix)]
pub(crate) use libc::{SIGKILL, SIGTERM};
// Windows: the same names from platform_windows.rs (job objects, Windows folders and environment). docs/build/windows.md
#[cfg(windows)]
pub(crate) use crate::platform_windows::{clean_env, empty_cwd, ENV_KEYS, SIGKILL, SIGTERM};

pub(crate) struct Acp {
    child: Child, stdin: ChildStdin, rx: Receiver<Value>, next_id: u64, session: Option<String>, used: u32, cwd: PathBuf, spec: AcpSpec, dead: bool,
    /// False once the agent has shown that it cannot take a second prompt in one session; then every prompt gets its own.
    reuse: bool, /** The name the agent gave itself. */ pub name: String,
}

/// A signal for the child and everything it started. The child leads its own process group.
pub(crate) fn kill_group(pid: i32, signal: i32) {
    if pid <= 1 { return; }
    // SAFETY: plain syscall on a process group id we created; a stale id fails with ESRCH and is ignored.
    #[cfg(unix)]
    unsafe { libc::killpg(pid, signal); }
    #[cfg(windows)]
    crate::platform_windows::kill_group(pid, signal);
}

impl Acp {
    /// Starts the agent in `cwd` (an empty directory we made), performs the handshake and opens the first session.
    /// On failure the second value is the agent's name as far as it was learned, for the message the player sees.
    pub fn start(spec: AcpSpec, cwd: &Path, timeout: Duration) -> Result<Acp, (Fail, String)> {
        #[cfg(unix)]
        use std::os::unix::process::CommandExt;
        let name = spec.name.clone();
        let mut cmd = Command::new(&spec.program);
        cmd.args(&spec.args).env_clear().envs(spec.env.iter().map(|(k, v)| (k.as_str(), v.as_str()))).current_dir(cwd)
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(unix)]
        cmd.process_group(0);
        #[cfg(windows)]
        crate::platform_windows::detach(&mut cmd);
        let mut child = cmd.spawn().map_err(|_| (Fail::NotReady, name.clone()))?;
        #[cfg(windows)]
        crate::platform_windows::adopt(&child);
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else { kill_group(child.id() as i32, SIGKILL); return Err((Fail::NotReady, name)) };
        let (tx, rx) = bounded::<Value>(256);
        let reader = std::thread::Builder::new().name("ws-ai-acp".into()).spawn(move || {
            let mut out = BufReader::new(stdout);
            loop {
                let mut line = Vec::new();
                // A line longer than the cap is cut there; what is left of it fails to parse and is skipped, like any other noise on stdout.
                match (&mut out).take(LINE_MAX).read_until(b'\n', &mut line) { Ok(0) | Err(_) => return, Ok(_) => {} }
                let Ok(v) = serde_json::from_slice::<Value>(&line) else { continue };
                if v.is_object() && tx.send(v).is_err() { return; }
            }
        });
        let mut acp = Acp { child, stdin, rx, next_id: 1, session: None, used: 0, cwd: cwd.to_path_buf(), spec, dead: reader.is_err(), reuse: true, name };
        if acp.dead { return Err((Fail::NotReady, acp.name.clone())); }
        // No file system and no terminal: the agent is told the client can do nothing for it.
        let hello = acp.call("initialize", json!({
            "protocolVersion": 1,
            "clientCapabilities": { "fs": { "readTextFile": false, "writeTextFile": false }, "terminal": false },
            "clientInfo": { "name": "worldshaper", "title": "Worldshaper", "version": env!("CARGO_PKG_VERSION") },
        }), timeout, None).map_err(|f| (f, acp.name.clone()))?;
        let told = hello["agentInfo"]["title"].as_str().or(hello["agentInfo"]["name"].as_str()).map(|n| ws_types::text::clean(n, 40)).filter(|n| !n.is_empty());
        if let Some(n) = told { acp.name = n; }
        if hello.get("protocolVersion").and_then(|v| v.as_u64()) != Some(1) { return Err((Fail::Shape, acp.name.clone())); }
        // An agent that wants `authenticate` says so here with an auth error. We never sign in for the player.
        acp.new_session().map_err(|f| (f, acp.name.clone()))?;
        Ok(acp)
    }

    pub fn dead(&self) -> bool { self.dead }
    pub fn is(&self, id: &str) -> bool { self.spec.id == id }
    pub fn pid(&self) -> i32 { self.child.id() as i32 }

    fn kill(&mut self) {
        self.dead = true;
        kill_group(self.child.id() as i32, SIGKILL);
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    fn send(&mut self, v: &Value) -> Result<(), Fail> {
        let mut line = serde_json::to_vec(v).map_err(|_| Fail::Shape)?;
        line.push(b'\n');
        self.stdin.write_all(&line).and_then(|_| self.stdin.flush()).map_err(|_| { self.dead = true; Fail::NotReady })
    }

    fn new_session(&mut self) -> Result<(), Fail> {
        // The Claude adapter passes these to Claude Code: no built-in tools, no settings files (so no hooks, no MCP servers,
        // no project instructions), only MCP servers named here (none), no transcript kept, and our system prompt instead of its own.
        // Other agents ignore `_meta` keys they do not know; ChatGPT's adapter is not sent them.
        let meta = if self.spec.provider == AiProvider::ChatGpt { json!({}) } else {
            let mut options = json!({ "tools": [], "settingSources": [], "strictMcpConfig": true, "persistSession": false });
            if !self.spec.model.is_empty() { options["model"] = json!(self.spec.model); }
            json!({ "disableBuiltInTools": true, "systemPrompt": crate::prompt::AGENT_SESSION_SYSTEM, "claudeCode": { "options": options } })
        };
        let made = self.call("session/new", json!({ "cwd": self.cwd, "mcpServers": [], "_meta": meta }), SESSION_TIMEOUT, None)?;
        let id = made.get("sessionId").and_then(|s| s.as_str()).filter(|s| !s.is_empty() && s.len() <= 200).ok_or(Fail::Shape)?;
        self.session = Some(id.to_owned());
        self.used = 0;
        Ok(())
    }

    fn ask(&mut self, text: &str, timeout: Duration) -> Result<String, Fail> {
        self.used += 1;
        let session = self.session.clone().ok_or(Fail::NotReady)?;
        let mut answer = String::new();
        let done = self.call("session/prompt", json!({ "sessionId": session, "prompt": [{ "type": "text", "text": text }] }), timeout, Some(&mut answer))?;
        match done.get("stopReason").and_then(|s| s.as_str()) {
            Some("end_turn") if !answer.trim().is_empty() => Ok(answer),
            Some("refusal") => Err(Fail::Refused), Some("max_tokens") => Err(Fail::Truncated),
            _ => { self.kill(); Err(Fail::Shape) }
        }
    }

    /// One prompt, one answer. Any failure that leaves the conversation in an unknown state kills the agent; the caller starts a new one.
    pub fn prompt(&mut self, text: &str, timeout: Duration) -> Result<String, Fail> {
        if self.dead { return Err(Fail::NotReady); }
        let fresh = self.session.is_none() || !self.reuse || self.used >= PROMPTS_PER_SESSION;
        if fresh && let Err(f) = self.new_session() { self.kill(); return Err(f); }
        let mut out = self.ask(text, timeout);
        // The agent answered with an error on a session it had used before: some agents take one prompt per session.
        // Try once in a new session, and from then on give every prompt its own.
        if matches!(out, Err(Fail::Transport)) && !self.dead && !fresh {
            self.reuse = false;
            if let Err(f) = self.new_session() { self.kill(); return Err(f); }
            out = self.ask(text, timeout);
        }
        if !matches!(out, Ok(_) | Err(Fail::Refused) | Err(Fail::Truncated)) { self.kill(); }
        out
    }

    /// Sends a request and serves the agent until its response arrives. `answer` collects the agent's message text.
    /// An error response from the agent comes back as `Auth` or `Transport` and leaves it running; everything else that goes wrong kills it.
    fn call(&mut self, method: &str, params: Value, timeout: Duration, mut answer: Option<&mut String>) -> Result<Value, Fail> {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))?;
        let until = Instant::now() + timeout;
        loop {
            let msg = match self.rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(m) => m,
                Err(RecvTimeoutError::Timeout) => { self.kill(); return Err(Fail::Timeout); }
                Err(RecvTimeoutError::Disconnected) => { self.kill(); return Err(Fail::NotReady); }
            };
            let method = msg.get("method").and_then(|m| m.as_str());
            match (method, msg.get("id")) {
                // A response to our request. -32000 is ACP's "authentication required".
                (None, Some(got)) if got.as_u64() == Some(id) => {
                    if let Some(err) = msg.get("error") { return Err(if err.get("code").and_then(|c| c.as_i64()) == Some(-32000) { Fail::Auth } else { Fail::Transport }); }
                    return Ok(msg.get("result").cloned().unwrap_or(Value::Null));
                }
                (None, _) => {}
                // A notification: only the text of the agent's own message matters. A tool call means the agent left its lane.
                (Some("session/update"), None) => {
                    let p = &msg["params"];
                    if p["sessionId"].as_str() != self.session.as_deref() { continue; }
                    match p["update"]["sessionUpdate"].as_str() {
                        Some("agent_message_chunk") => if let (Some(out), Some(t)) = (answer.as_mut(), p["update"]["content"]["text"].as_str()) {
                            if out.len() + t.len() > ANSWER_MAX { self.kill(); return Err(Fail::TooLarge); }
                            out.push_str(t);
                        },
                        Some("tool_call") | Some("tool_call_update") => { self.kill(); return Err(Fail::Tool); }
                        _ => {}
                    }
                }
                (Some(_), None) => {}
                // A request from the agent. Every permission is refused, with the agent's own "reject" choice when it offers one,
                // and the turn goes on without the tool. Nothing else is offered at all.
                (Some("session/request_permission"), Some(rid)) => {
                    let reject = msg["params"]["options"].as_array().and_then(|o| o.iter().find(|x| matches!(x["kind"].as_str(), Some("reject_once" | "reject_always")))).and_then(|x| x["optionId"].as_str());
                    let outcome = match reject { Some(opt) => json!({ "outcome": "selected", "optionId": opt }), None => json!({ "outcome": "cancelled" }) };
                    self.send(&json!({ "jsonrpc": "2.0", "id": rid, "result": { "outcome": outcome } }))?;
                }
                (Some(_), Some(rid)) => { self.send(&json!({ "jsonrpc": "2.0", "id": rid, "error": { "code": -32601, "message": "Method not found" } }))?; }
            }
        }
    }
}

impl Drop for Acp {
    fn drop(&mut self) { self.kill(); }
}

/// A directory only we can read, with nothing in it, used as the agent's working directory.
#[cfg(not(windows))]
pub(crate) fn empty_cwd() -> Option<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("worldshaper-agent-{}-{nanos:08x}", std::process::id()));
    std::fs::DirBuilder::new().mode(0o700).create(&dir).ok()?;
    Some(dir)
}
