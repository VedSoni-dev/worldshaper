//! A local model through Ollama's HTTP API on this machine. Nothing leaves the Mac.
use crate::{http::{fail_of, local_agent, Fail, RESPONSE_MAX}, prompt::{self, Kind, Prepared}};
use serde_json::{json, Value};
use std::time::Duration;

pub(crate) const DEFAULT_URL: &str = "http://127.0.0.1:11434";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Model { pub name: String, /** bytes on disk, close to what it needs in memory */ pub size: u64 }

pub(crate) struct Ollama { agent: ureq::Agent, pub base: String }

impl Ollama {
    pub fn new(base: &str) -> Ollama { Ollama { agent: local_agent(), base: base.trim_end_matches('/').to_owned() } }

    fn get(&self, path: &str, timeout: Duration) -> Result<Value, Fail> {
        let mut resp = self.agent.get(format!("{}{path}", self.base)).config().timeout_global(Some(timeout)).build().call().map_err(|e| fail_of(&e))?;
        let code = resp.status().as_u16();
        if !(200..300).contains(&code) { return Err(Fail::Status { code, retry_after: None }); }
        let raw = resp.body_mut().with_config().limit(RESPONSE_MAX).read_to_string().map_err(|e| fail_of(&e))?;
        serde_json::from_str(&raw).map_err(|_| Fail::Shape)
    }

    /// Installed models. An error means Ollama is not running.
    pub fn models(&self, timeout: Duration) -> Result<Vec<Model>, Fail> {
        let v = self.get("/api/tags", timeout)?;
        let list = v.get("models").and_then(|m| m.as_array()).ok_or(Fail::Shape)?;
        Ok(list.iter().take(500).filter_map(|m| {
            let name = m.get("name").and_then(|n| n.as_str()).filter(|n| !n.is_empty() && n.len() <= 96 && n.bytes().all(|b| b.is_ascii_graphic()))?;
            Some(Model { name: name.to_owned(), size: m.get("size").and_then(|s| s.as_u64()).unwrap_or(0) })
        }).collect())
    }

    /// Bytes of memory held by loaded models, for the measurements in docs/build/ai.md.
    #[cfg(test)]
    pub fn loaded_bytes(&self) -> Option<u64> {
        let v = self.get("/api/ps", Duration::from_secs(2)).ok()?;
        Some(v.get("models")?.as_array()?.iter().filter_map(|m| m.get("size").and_then(|s| s.as_u64())).sum())
    }

    /// Loads the model into memory so the first real request does not pay for it.
    pub fn warm(&self, model: &str, timeout: Duration) -> bool {
        let Ok(bytes) = serde_json::to_vec(&json!({ "model": model, "keep_alive": "10m" })) else { return false };
        self.agent.post(format!("{}/api/generate", self.base)).header("content-type", "application/json").config().timeout_global(Some(timeout)).build().send(&bytes[..]).is_ok_and(|r| r.status().is_success())
    }

    /// One answer, constrained to the reply schema by Ollama's grammar.
    pub fn chat(&self, model: &str, p: &Prepared, timeout: Duration) -> Result<String, Fail> {
        let body = json!({
            "model": model, "stream": false, "format": prompt::schema_for(p), "keep_alive": "10m",
            "options": { "num_predict": if p.kind == Kind::Dialogue { 160 } else { 500 }, "num_ctx": 4096, "temperature": 0.5 },
            "messages": [{ "role": "system", "content": prompt::system_for(p) }, { "role": "user", "content": p.user }],
        });
        let bytes = serde_json::to_vec(&body).map_err(|_| Fail::Shape)?;
        let sent = self.agent.post(format!("{}/api/chat", self.base)).header("content-type", "application/json").config().timeout_global(Some(timeout)).build().send(&bytes[..]);
        let mut resp = sent.map_err(|e| fail_of(&e))?;
        let code = resp.status().as_u16();
        if !(200..300).contains(&code) { return Err(Fail::Status { code, retry_after: None }); }
        let raw = resp.body_mut().with_config().limit(RESPONSE_MAX).read_to_string().map_err(|e| fail_of(&e))?;
        let v: Value = serde_json::from_str(&raw).map_err(|_| Fail::Shape)?;
        if v.get("done_reason").and_then(|d| d.as_str()) == Some("length") { return Err(Fail::Truncated); }
        let text = v.get("message").and_then(|m| m.get("content")).and_then(|c| c.as_str()).ok_or(Fail::Shape)?;
        if text.trim().is_empty() { Err(Fail::Shape) } else { Ok(text.to_owned()) }
    }
}

/// Parameter count in millions from a tag such as "qwen2.5:7b" or "qwen3:0.6b"; 0 when the tag does not say.
fn params_m(name: &str) -> u64 {
    let tag = name.split(':').nth(1).unwrap_or("");
    let digits: String = tag.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let unit = tag[digits.len()..].chars().next().map(|c| c.to_ascii_lowercase());
    match (digits.parse::<f64>(), unit) { (Ok(n), Some('b')) => (n * 1000.0) as u64, (Ok(n), Some('m')) => n as u64, _ => 0 }
}

/// The model to use: the one asked for if it is installed, otherwise the largest general Qwen that fits in half of memory.
pub(crate) fn best_qwen(models: &[Model], wanted: &str, ram: u64) -> Option<String> {
    let wanted = wanted.trim();
    if !wanted.is_empty() && let Some(m) = models.iter().find(|m| m.name == wanted || m.name == format!("{wanted}:latest")) { return Some(m.name.clone()); }
    let fits = |m: &&Model| m.size <= ram / 2;
    let qwen = |m: &&Model| m.name.to_ascii_lowercase().starts_with("qwen") && !m.name.to_ascii_lowercase().contains("embed");
    // General models before the coder and vision variants, then the biggest.
    let rank = |m: &Model| { let n = m.name.to_ascii_lowercase(); (!(n.contains("coder") || n.contains("vl") || n.contains("guard")), m.size.max(params_m(&m.name)), m.name.clone()) };
    models.iter().filter(qwen).filter(fits).max_by_key(|m| rank(m)).map(|m| m.name.clone())
}

pub(crate) fn ram_bytes() -> u64 {
    #[cfg(target_os = "macos")]
    {
        let (mut v, mut len) = (0u64, std::mem::size_of::<u64>());
        // SAFETY: the name is a NUL-terminated literal and the out buffer is a u64 with its exact length passed.
        let rc = unsafe { libc::sysctlbyname(c"hw.memsize".as_ptr(), (&mut v as *mut u64).cast(), &mut len, std::ptr::null_mut(), 0) };
        if rc == 0 && v > 0 { return v; }
    }
    #[cfg(windows)]
    { crate::platform_windows::ram_bytes() }
    #[cfg(not(windows))]
    { 8 << 30 }
}
