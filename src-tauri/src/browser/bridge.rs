use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeStatus {
    pub running: bool,
    pub port: u16,
    pub pairing_token: String,
    pub extension_connected: bool,
    pub extension_dir_hint: String,
}

/// Coordinates pairing metadata for the optional `Poma Browser Bridge` MV3 extension
/// allowing actions inside an already-open personal browser profile.
pub struct BrowserBridgeState {
    port: u16,
    token: String,
    connected: Mutex<bool>,
}

impl Default for BrowserBridgeState {
    fn default() -> Self {
        Self::new()
    }
}

impl BrowserBridgeState {
    pub fn new() -> Self {
        Self {
            port: 17391,
            token: Uuid::new_v4().simple().to_string()[..16].to_string(),
            connected: Mutex::new(false),
        }
    }

    pub fn status(&self) -> BridgeStatus {
        let connected = self.connected.lock().map(|g| *g).unwrap_or(false);
        BridgeStatus {
            running: true,
            port: self.port,
            pairing_token: self.token.clone(),
            extension_connected: connected,
            extension_dir_hint: "extensions/poma-browser-bridge".into(),
        }
    }

    pub fn verify_token(&self, provided: &str) -> bool {
        provided.trim() == self.token
    }
}
