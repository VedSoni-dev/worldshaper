//! Any OpenAI-compatible chat endpoint: LM Studio, llama.cpp, vLLM, a hosted one. The address is typed by the player.
//! Plain http is only spoken to this machine; everything else is https.
use crate::{http::{fail_of, valid_base_url, Fail, RESPONSE_MAX}, prompt::{self, Prepared}, secret::Secret};
use serde_json::{json, Value};
use std::{sync::atomic::{AtomicU8, Ordering::Relaxed}, time::Duration};

pub(crate) struct Server {
    agent: ureq::Agent, chat_url: String, models_url: String, /** Host only, for messages. */ pub host: String, /** On this machine: free, private, probably a small model. */ pub local: bool,
    /// How the reply is constrained: 0 = JSON schema, 1 = "any JSON object", 2 = nothing but the prompt. A server that refuses one level is remembered at the next.
    level: AtomicU8,
}

impl Server {
    /// None unless the address is https, or http on this machine.
    pub fn new(target: &str) -> Option<Server> {
        let url = target.trim().trim_end_matches('/');
        if !valid_base_url(url) || url.contains('?') || url.contains('#') { return None; }
        let local = url.starts_with("http://");
        let after = &url[url.find("://")? + 3..];
        let (host, path) = match after.find('/') { Some(i) => (&after[..i], &after[i..]), None => (after, "") };
        // "http://localhost:1234" means its /v1; a full path to chat/completions is taken as it is.
        let base = if let Some(b) = url.strip_suffix("/chat/completions") { b.to_owned() } else if path.is_empty() { format!("{url}/v1") } else { url.to_owned() };
        let mut cfg = ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).max_redirects_will_error(false)
            .timeout_connect(Some(Duration::from_secs(3))).https_only(!local).user_agent("worldshaper-game");
        if local { cfg = cfg.proxy(None); }
        Some(Server { agent: cfg.build().into(), chat_url: format!("{base}/chat/completions"), models_url: format!("{base}/models"), host: host.to_owned(), local, level: AtomicU8::new(0) })
    }

    /// Ids of the models the server offers.
    pub fn models(&self, key: Option<&Secret>, timeout: Duration) -> Result<Vec<String>, Fail> {
        let mut req = self.agent.get(&self.models_url);
        if let Some(k) = key { req = req.header("authorization", format!("Bearer {}", k.expose())); }
        let mut resp = req.config().timeout_global(Some(timeout)).build().call().map_err(|e| fail_of(&e))?;
        let code = resp.status().as_u16();
        if !(200..300).contains(&code) { return Err(Fail::Status { code, retry_after: None }); }
        let v: Value = serde_json::from_str(&resp.body_mut().with_config().limit(RESPONSE_MAX).read_to_string().map_err(|e| fail_of(&e))?).map_err(|_| Fail::Shape)?;
        let list = v.get("data").and_then(|d| d.as_array()).ok_or(Fail::Shape)?;
        Ok(list.iter().take(500).filter_map(|m| m.get("id").and_then(|i| i.as_str())).filter(|i| crate::provider::model_ok(i)).map(str::to_owned).collect())
    }

    fn body(&self, model: &str, p: &Prepared, level: u8) -> Value {
        let system = prompt::system_for(p);
        match level {
            0 => json!({ "model": model, "stream": false, "max_tokens": p.kind.max_tokens(),
                "response_format": { "type": "json_schema", "json_schema": { "name": "reply", "strict": true, "schema": prompt::schema_for(p) } },
                "messages": [{ "role": "system", "content": system }, { "role": "user", "content": p.user }] }),
            1 => json!({ "model": model, "stream": false, "max_tokens": p.kind.max_tokens(), "response_format": { "type": "json_object" },
                "messages": [{ "role": "system", "content": format!("{system}\n\nThe JSON object must match this JSON Schema:\n{}", prompt::schema_for(p)) }, { "role": "user", "content": p.user }] }),
            // The plainest request there is: one user message that carries everything.
            _ => json!({ "model": model, "stream": false, "messages": [{ "role": "user", "content": prompt::agent_text(p) }] }),
        }
    }

    /// One answer. A server that does not know a way of constraining the reply (400, 422, 501) is asked again the next plainer way.
    pub fn call(&self, key: Option<&Secret>, model: &str, p: &Prepared, timeout: Duration) -> Result<String, Fail> {
        loop {
            let level = self.level.load(Relaxed).min(2);
            let bytes = serde_json::to_vec(&self.body(model, p, level)).map_err(|_| Fail::Shape)?;
            let mut req = self.agent.post(&self.chat_url).header("content-type", "application/json");
            if let Some(k) = key { req = req.header("authorization", format!("Bearer {}", k.expose())); }
            let mut resp = req.config().timeout_global(Some(timeout)).build().send(&bytes[..]).map_err(|e| fail_of(&e))?;
            let code = resp.status().as_u16();
            if matches!(code, 400 | 422 | 501) && level < 2 { self.level.store(level + 1, Relaxed); continue; }
            if !(200..300).contains(&code) {
                let retry_after = resp.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|s| s.trim().parse::<u64>().ok()).map(Duration::from_secs);
                return Err(Fail::Status { code, retry_after });
            }
            let raw = resp.body_mut().with_config().limit(RESPONSE_MAX).read_to_string().map_err(|e| fail_of(&e))?;
            let text = text_of(&raw);
            if text.is_err() { dump("unreadable response body", &self.host, &raw); }
            return text;
        }
    }

    /// An answer under a strict schema did not pass the game's reader: some servers (vLLM behind a gateway) garble
    /// long constrained replies, so from now on ask for any JSON object with the schema written into the prompt.
    pub fn loosen(&self) { let _ = self.level.compare_exchange(0, 1, Relaxed, Relaxed); }

    #[cfg(test)]
    pub fn level(&self) -> u8 { self.level.load(Relaxed) }
}

/// Dev only: with WS_AI_DUMP=1 the raw text of a reply the game rejected goes to stderr, so a `BadReply` can be diagnosed.
/// Only the reply text and the host are printed: never the key, the request or any header.
pub(crate) fn dump(what: &str, host: &str, text: &str) {
    if !std::env::var("WS_AI_DUMP").is_ok_and(|v| !matches!(v.trim(), "" | "0")) { return; }
    eprintln!("WS_AI_DUMP [{host}] {what} ({} bytes):\n{text}\nWS_AI_DUMP end", text.len());
}

pub(crate) fn text_of(raw: &str) -> Result<String, Fail> {
    let v: Value = serde_json::from_str(raw).map_err(|_| Fail::Shape)?;
    let choice = v.get("choices").and_then(|c| c.get(0)).ok_or(Fail::Shape)?;
    match choice.get("finish_reason").and_then(|f| f.as_str()) { Some("length") => return Err(Fail::Truncated), Some("content_filter") => return Err(Fail::Refused), _ => {} }
    let msg = choice.get("message").ok_or(Fail::Shape)?;
    if msg.get("refusal").is_some_and(|r| r.is_string()) { return Err(Fail::Refused); }
    // A string, or a list of parts.
    let text = match msg.get("content") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(parts)) => parts.iter().filter_map(|p| p.get("text").and_then(|t| t.as_str())).collect(),
        _ => return Err(Fail::Shape),
    };
    if text.trim().is_empty() { Err(Fail::Shape) } else { Ok(text) }
}
