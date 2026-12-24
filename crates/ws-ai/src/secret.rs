//! The API key. It lives in memory and in the macOS Keychain, nowhere else.
use std::sync::Arc;

pub const KEYCHAIN_SERVICE: &str = "worldshaper";
pub const KEYCHAIN_ACCOUNT: &str = "default";
/// The optional key for the player's own OpenAI-compatible server. Never the same item as the Claude key.
pub const KEYCHAIN_SERVER_ACCOUNT: &str = "server";

/// An API key. Deliberately implements neither `Debug`, `Display`, `Clone` nor `Serialize`,
/// so it cannot end up in a log line, an error or a save file by accident.
pub struct Secret(String);

impl Secret {
    /// Checks the shape only. The messages never repeat any part of the input.
    pub(crate) fn parse(raw: &str) -> Result<Secret, &'static str> {
        let s = raw.trim();
        if s.is_empty() { return Err("The key is empty."); }
        if s.len() < 8 { return Err("That is too short to be a key."); }
        if s.len() > 512 { return Err("That is too long to be a key."); }
        if !s.bytes().all(|b| b.is_ascii_graphic()) { return Err("A key has no spaces, line breaks or unusual characters."); }
        Ok(Secret(s.to_owned()))
    }
    pub(crate) fn expose(&self) -> &str { &self.0 }
    /// What the options screen shows after a key is saved: an ellipsis and the last four characters.
    pub(crate) fn hint(&self) -> String {
        if self.0.len() < 16 { return "\u{2026}".into(); }
        format!("\u{2026}{}", &self.0[self.0.len() - 4..])
    }
}
impl Drop for Secret {
    fn drop(&mut self) {
        let mut b = std::mem::take(&mut self.0).into_bytes();
        b.fill(0);
        std::hint::black_box(&b);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeySource { None, Env, Keychain }

/// Where a key is remembered between runs. The real one is the Keychain; tests use memory.
pub(crate) trait KeyStore: Send {
    fn load(&mut self, account: &str) -> Option<Secret>;
    fn save(&mut self, account: &str, key: &Secret) -> bool;
    fn delete(&mut self, account: &str) -> bool;
}

#[cfg(not(any(target_os = "macos", windows)))]
pub(crate) struct NoStore;
#[cfg(not(any(target_os = "macos", windows)))]
impl KeyStore for NoStore {
    fn load(&mut self, _: &str) -> Option<Secret> { None }
    fn save(&mut self, _: &str, _: &Secret) -> bool { false }
    fn delete(&mut self, _: &str) -> bool { true }
}

#[cfg(target_os = "macos")]
pub(crate) struct Keychain;
#[cfg(target_os = "macos")]
impl KeyStore for Keychain {
    fn load(&mut self, account: &str) -> Option<Secret> {
        use security_framework::item::{ItemClass, ItemSearchOptions, Limit, SearchResult};
        // Items that would need a password prompt are skipped: a game never asks for the login password.
        let found = ItemSearchOptions::new().class(ItemClass::generic_password()).service(KEYCHAIN_SERVICE).account(account)
            .load_data(true).limit(Limit::Max(1)).skip_authenticated_items(true).search().ok()?;
        for item in found {
            if let SearchResult::Data(mut bytes) = item {
                let key = std::str::from_utf8(&bytes).ok().and_then(|s| Secret::parse(s).ok());
                bytes.fill(0);
                return key;
            }
        }
        None
    }
    fn save(&mut self, account: &str, key: &Secret) -> bool {
        security_framework::passwords::set_generic_password(KEYCHAIN_SERVICE, account, key.expose().as_bytes()).is_ok()
    }
    fn delete(&mut self, account: &str) -> bool {
        const NOT_FOUND: i32 = -25300;
        match security_framework::passwords::delete_generic_password(KEYCHAIN_SERVICE, account) { Ok(()) => true, Err(e) => e.code() == NOT_FOUND }
    }
}

pub(crate) fn system_store() -> Box<dyn KeyStore> {
    #[cfg(target_os = "macos")]
    { Box::new(Keychain) }
    #[cfg(windows)]
    { Box::new(crate::platform_windows::CredentialStore) }
    #[cfg(not(any(target_os = "macos", windows)))]
    { Box::new(NoStore) }
}

pub(crate) type SharedSecret = Arc<Secret>;
