use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::DEFAULT_PORT;

fn default_theme_mode() -> String {
    "light".to_string()
}

/// A persistently paired device in the LiteLink ecosystem (no re-pairing needed).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairedDevice {
    pub device_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_name: Option<String>,
    pub model: String,
    pub platform: String, // "android" | "ios" | "desktop"
    pub token: String,
    pub paired_unix: u64,
    pub last_seen_unix: u64,
    #[serde(default)]
    pub muted_apps: Vec<String>,
}

impl PairedDevice {
    /// Returns the user-assigned nickname if set, otherwise the device's reported name.
    pub fn display_name(&self) -> &str {
        self.custom_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.name)
    }
}

/// Persisted configuration for LiteLink desktop.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub device_id: String,
    pub device_name: String,
    pub port: u16,
    pub auto_sync_clipboard: bool,
    pub show_toast_notifications: bool,
    pub watch_outbox_folder: bool,
    #[serde(default)]
    pub close_to_tray: bool,
    pub start_with_windows: bool,
    #[serde(default = "default_theme_mode")]
    pub theme_mode: String, // "dark" | "light"
    #[serde(default = "generate_token")]
    pub qr_pair_token: String,
    #[serde(default)]
    pub qr_pair_token_created_unix: u64,
    #[serde(default)]
    pub onboarding_completed: bool,
    pub download_dir: String,
    pub outbox_dir: String,
    #[serde(default)]
    pub paired_devices: Vec<PairedDevice>,
}

impl AppConfig {
    pub fn generate(device_name: String, download_dir: String, outbox_dir: String) -> Self {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Self {
            device_id: generate_device_id(),
            device_name,
            port: DEFAULT_PORT,
            auto_sync_clipboard: true,
            show_toast_notifications: true,
            watch_outbox_folder: true,
            close_to_tray: false,
            start_with_windows: false,
            theme_mode: default_theme_mode(),
            qr_pair_token: generate_token(),
            qr_pair_token_created_unix: now,
            onboarding_completed: false,
            download_dir,
            outbox_dir,
            paired_devices: Vec::new(),
        }
    }
}

/// Generate a 6-digit numeric pairing verification code.
pub fn generate_pin() -> String {
    let mut rng = rand::thread_rng();
    format!("{:06}", rng.gen_range(0..1_000_000))
}

/// Generate a cryptographically random 192-bit hex token.
pub fn generate_token() -> String {
    let mut bytes = [0u8; 24];
    rand::thread_rng().fill(&mut bytes);
    hex::encode(bytes)
}

/// Generate a stable random device identifier.
pub fn generate_device_id() -> String {
    let mut bytes = [0u8; 8];
    rand::thread_rng().fill(&mut bytes);
    format!("pc-{}", hex::encode(bytes))
}
