pub mod config;
pub mod protocol;
pub mod security;

pub const DEFAULT_PORT: u16 = 47890;
pub const DISCOVERY_PORT: u16 = 47891;
pub const PROTOCOL_VERSION: u32 = 1;
pub const MAX_CLIPBOARD_BYTES: usize = 512 * 1024; // 512 KB cap to prevent RAM spikes
pub const MAX_HISTORY_ITEMS: usize = 25;
pub const STREAM_BUFFER_BYTES: usize = 64 * 1024; // 64 KB constant buffer for file streaming

/// Returns true if the interface name looks like a virtual, container, WSL, or VPN adapter.
fn is_filtered_interface(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    const BLOCKED: &[&str] = &[
        "docker",
        "br-",
        "veth",
        "wsl",
        "hyper-v",
        "vethernet",
        "virbr",
        "vbox",
        "vmware",
        "vmnet",
        "tun",
        "tap",
        "wg",
        "tailscale",
        "zerotier",
        "utun",
        "ppp",
        "nordlynx",
        "proton",
        "cloudflare",
        "warp",
        "hamachi",
    ];
    if lower == "lo" || lower.starts_with("lo:") || lower.contains("loopback") {
        return true;
    }
    BLOCKED.iter().any(|pat| lower.contains(pat))
}

fn is_cgnat(ip: std::net::Ipv4Addr) -> bool {
    let o = ip.octets();
    o[0] == 100 && (64..=127).contains(&o[1])
}

/// Returns the best local LAN IPv4 address for pairing QR codes,
/// filtering out loopback, link-local, CGNAT, Docker, WSL, and VPN interfaces.
pub fn detect_lan_ip() -> String {
    let default_ip = local_ip_address::local_ip().ok().and_then(|ip| match ip {
        std::net::IpAddr::V4(v4) if !v4.is_loopback() && !v4.is_link_local() && !v4.is_unspecified() => {
            Some(v4)
        }
        _ => None,
    });

    if let Ok(ifaces) = local_ip_address::list_afinet_netifas() {
        let mut best: Option<(i32, std::net::Ipv4Addr)> = None;
        for (name, ip) in ifaces {
            let std::net::IpAddr::V4(v4) = ip else {
                continue;
            };
            if v4.is_loopback() || v4.is_link_local() || v4.is_unspecified() || v4.is_multicast() {
                continue;
            }
            if is_filtered_interface(&name) || is_cgnat(v4) {
                continue;
            }
            let o = v4.octets();
            let mut score: i32 = match (o[0], o[1]) {
                (192, 168) => 300,
                (10, _) => 200,
                (172, 16..=31) => 100,
                _ => 50,
            };
            let lower = name.to_ascii_lowercase();
            if lower.contains("wi-fi")
                || lower.contains("wifi")
                || lower.contains("wlan")
                || lower.starts_with("wlp")
                || lower.contains("ethernet")
                || lower.starts_with("eth")
                || lower.starts_with("enp")
                || lower.starts_with("ens")
                || lower.starts_with("en")
            {
                score += 50;
            }
            if default_ip == Some(v4) {
                score += 25;
            }
            if best.is_none_or(|(best_score, _)| score > best_score) {
                best = Some((score, v4));
            }
        }
        if let Some((_, ip)) = best {
            return ip.to_string();
        }
    }

    if let Some(v4) = default_ip {
        if !is_cgnat(v4) {
            return v4.to_string();
        }
    }

    eprintln!("[litelink] WARNING: Could not detect a LAN IPv4 address; falling back to 127.0.0.1");
    "127.0.0.1".to_string()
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
