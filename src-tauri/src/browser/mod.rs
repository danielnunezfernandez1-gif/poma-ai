pub mod bridge;
pub mod cdp;
pub mod extensions;
pub mod profiles;

use bridge::BrowserBridgeState;
use cdp::CdpManager;
use std::sync::Arc;

pub struct BrowserService {
    pub cdp: Arc<CdpManager>,
    pub bridge: Arc<BrowserBridgeState>,
}

impl Default for BrowserService {
    fn default() -> Self {
        Self::new()
    }
}

impl BrowserService {
    pub fn new() -> Self {
        Self {
            cdp: Arc::new(CdpManager::new()),
            bridge: Arc::new(BrowserBridgeState::new()),
        }
    }

    pub fn close_all_sessions(&self) {
        self.cdp.close_all();
    }
}

pub fn is_browser_process_running(browser_kind: &str) -> bool {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let needle = match browser_kind {
        "chrome" => "chrome",
        "edge" => "msedge",
        "brave" => "brave",
        "vivaldi" => "vivaldi",
        "opera" => "opera",
        "firefox" => "firefox",
        _ => return false,
    };
    sys.processes()
        .values()
        .any(|p| p.name().to_string_lossy().to_lowercase().contains(needle))
}
