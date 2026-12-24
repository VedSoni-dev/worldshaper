//! One blocking call to the Claude Messages API. Only ever run on the two AI threads.
use crate::{secret::Secret, AiError};
use std::time::Duration;

pub(crate) const API_VERSION: &str = "2026-10-21";
/// performance.md: responses above 256 KB are refused.
pub(crate) const RESPONSE_MAX: u64 = 256 * 1024;

/// Why a call gave no usable text. Carries no response text and no request data.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Fail { Transport, Timeout, Status { code: u16, retry_after: Option<Duration> }, TooLarge, Shape, Refused, Truncated,
    /** The agent is still starting or has stopped. */ NotReady, /** The agent is not signed in. */ Auth, /** The agent tried to use a tool or asked for a permission. */ Tool }

impl Fail {
    pub fn retryable(&self) -> bool {
        match self { Fail::Transport | Fail::Timeout => true, Fail::Status { code, .. } => matches!(code, 408 | 409 | 429 | 500..=599), _ => false }
    }
    /// The service could not be reached or is not answering: counts towards `AiStatus::Offline`.
    pub fn is_outage(&self) -> bool {
        match self { Fail::Transport | Fail::Timeout | Fail::NotReady | Fail::Auth => true, Fail::Status { code, .. } => matches!(code, 401 | 403 | 408 | 429 | 500..=599), _ => false }
    }
    pub fn class(&self) -> AiError {
        match self {
            Fail::Transport | Fail::NotReady => AiError::Network, Fail::Timeout => AiError::Timeout,
            Fail::Status { code: 401 | 403, .. } | Fail::Auth => AiError::Auth, Fail::Status { code: 429, .. } => AiError::RateLimited,
            Fail::Status { code: 500..=599, .. } => AiError::Server, Fail::Status { .. } => AiError::Rejected,
            Fail::TooLarge | Fail::Shape | Fail::Truncated => AiError::BadReply, Fail::Refused | Fail::Tool => AiError::Refused,
        }
    }
}

/// https everywhere, plain http only for a local test server. Anything else is refused so the key cannot be sent in the clear.
pub(crate) fn valid_base_url(url: &str) -> bool {
    let url = url.trim_end_matches('/');
    if url.len() > 200 || url.bytes().any(|b| !b.is_ascii_graphic()) || url.contains('@') { return false; }
    if let Some(host) = url.strip_prefix("https://") { return !host.is_empty(); }
    let Some(rest) = url.strip_prefix("http://") else { return false };
    let host = rest.split('/').next().unwrap_or("");
    let name = host.strip_prefix("[::1]").map(|_| "[::1]").unwrap_or_else(|| host.split(':').next().unwrap_or(""));
    matches!(name, "127.0.0.1" | "localhost" | "[::1]")
}
/// Ollama is only ever spoken to on this machine.
pub(crate) fn is_local_url(url: &str) -> bool { url.starts_with("http://") && valid_base_url(url) }

/// An agent for plain http on this machine: no proxy, no redirects.
pub(crate) fn local_agent() -> ureq::Agent {
    ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).max_redirects_will_error(false)
        .timeout_connect(Some(Duration::from_millis(500))).proxy(None).user_agent("worldshaper-game").build().into()
}

pub(crate) struct Http { agent: ureq::Agent, url: String }

impl Http {
    pub fn new(base_url: &str) -> Http {
        let local = base_url.starts_with("http://");
        // Redirects are never followed: the key header must not travel to another host.
        let mut cfg = ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).max_redirects_will_error(false)
            .timeout_connect(Some(Duration::from_secs(3))).https_only(!local).user_agent("worldshaper-game");
        if local { cfg = cfg.proxy(None); }
        Http { agent: cfg.build().into(), url: format!("{}/v1/messages", base_url.trim_end_matches('/')) }
    }

    /// Returns the text of the reply. The key travels in one header and is not kept anywhere else.
    pub fn call(&self, key: &Secret, body: &[u8], timeout: Duration) -> Result<String, Fail> {
        let sent = self.agent.post(&self.url)
            .header("x-api-key", key.expose()).header("anthropic-version", API_VERSION).header("content-type", "application/json")
            .config().timeout_global(Some(timeout)).build().send(body);
        let mut resp = sent.map_err(|e| fail_of(&e))?;
        let code = resp.status().as_u16();
        if !(200..300).contains(&code) {
            let retry_after = resp.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|s| s.trim().parse::<u64>().ok()).map(Duration::from_secs);
            return Err(Fail::Status { code, retry_after });
        }
        let raw = resp.body_mut().with_config().limit(RESPONSE_MAX).read_to_string().map_err(|e| fail_of(&e))?;
        text_of(&raw)
    }
}

pub(crate) fn fail_of(e: &ureq::Error) -> Fail {
    match e { ureq::Error::Timeout(_) => Fail::Timeout, ureq::Error::BodyExceedsLimit(_) => Fail::TooLarge, _ => Fail::Transport }
}

/// Reads blocks by type: a reply may begin with thinking blocks. Only a finished turn counts.
pub(crate) fn text_of(raw: &str) -> Result<String, Fail> {
    let v: serde_json::Value = serde_json::from_str(raw).map_err(|_| Fail::Shape)?;
    if v.get("type").and_then(|t| t.as_str()) != Some("message") { return Err(Fail::Shape); }
    match v.get("stop_reason").and_then(|s| s.as_str()) { Some("end_turn") => {} Some("refusal") => return Err(Fail::Refused), Some("max_tokens") => return Err(Fail::Truncated), _ => return Err(Fail::Shape) }
    let mut out = String::new();
    for block in v.get("content").and_then(|c| c.as_array()).ok_or(Fail::Shape)? {
        if block.get("type").and_then(|t| t.as_str()) == Some("text") { out.push_str(block.get("text").and_then(|t| t.as_str()).ok_or(Fail::Shape)?); }
    }
    if out.is_empty() { Err(Fail::Shape) } else { Ok(out) }
}
