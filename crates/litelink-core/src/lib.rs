pub mod config;
pub mod protocol;
pub mod security;

pub const DEFAULT_PORT: u16 = 47890;
pub const DISCOVERY_PORT: u16 = 47891;
pub const PROTOCOL_VERSION: u32 = 1;
pub const MAX_CLIPBOARD_BYTES: usize = 512 * 1024; // 512 KB cap to prevent RAM spikes
pub const MAX_HISTORY_ITEMS: usize = 25;
pub const STREAM_BUFFER_BYTES: usize = 64 * 1024; // 64 KB constant buffer for file streaming

/// Returns the best local LAN IPv4 address for pairing QR codes.
pub fn detect_lan_ip() -> String {
    local_ip_address::local_ip()
        .map(|ip| ip.to_string())
        .unwrap_or_else(|_| "127.0.0.1".to_string())
}

/// Format a byte count into a compact human-readable string (e.g. "4.2 MB").
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit_idx = 0;
    while size >= 1024.0 && unit_idx < UNITS.len() - 1 {
        size /= 1024.0;
        unit_idx += 1;
    }
    if unit_idx == 0 {
        format!("{} B", bytes)
    } else {
        format!("{:.1} {}", size, UNITS[unit_idx])
    }
}
