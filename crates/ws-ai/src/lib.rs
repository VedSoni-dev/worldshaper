//! Optional AI on background threads. Results are data and are validated by the sim like any import.
use ws_types::*;
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum AiStatus { NoKey, Ready, Busy(u8), Offline, Capped }
pub struct Ai {}
impl Ai {
    /// Reads GAME_AI_KEY or the Keychain. Never logs or stores the key.
    pub fn start(_model: &str, _cache_dir: std::path::PathBuf) -> Ai { Ai {} }
    /// Never blocks. Refused requests answer with AiReply::Failed.
    pub fn request(&self, _r: AiRequest) {}
    pub fn poll(&self) -> Option<AiReply> { None }
    pub fn status(&self) -> AiStatus { AiStatus::NoKey }
    pub fn set_key(&self, _key: &str) -> Result<(), String> { Err("not yet".into()) }
    pub fn clear_key(&self) {}
}
