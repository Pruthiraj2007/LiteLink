pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REPO_URL: &str = "https://github.com/Pruthiraj-Lenka/LiteLink";
pub const ISSUES_URL: &str = "https://github.com/Pruthiraj-Lenka/LiteLink/issues";
pub const LICENSE_NAME: &str = "MIT License";

pub struct ChangelogEntry {
    pub version: &'static str,
    pub date: &'static str,
    pub highlights: &'static [&'static str],
}

pub const CHANGELOG: &[ChangelogEntry] = &[
    ChangelogEntry {
        version: "1.0.6",
        date: "2026-12",
        highlights: &[
            "InkMD-inspired modular Desktop UI with top status bar, slim nav rail, and tabbed Settings.",
            "Eliminated Linux Wayland/GTK UI freezes: cached LAN IP, capped GTK tray pump, and proper app_id.",
            "Added 4-step interactive Welcome Wizard with live theme picker and firewall auto-detection.",
            "Upgraded Hero QR code with guaranteed pure-white 4-module quiet zone and crisp integer scaling.",
            "Added animated startup splash screen, global drag-and-drop overlay, and dedicated About page.",
        ],
    },
    ChangelogEntry {
        version: "1.0.5",
        date: "2026-11",
        highlights: &[
            "Native Linux desktop support with Wayland clipboard sync and systemd autostart.",
            "Improved SHA-256 verified GitHub Releases updater with status-only checking.",
        ],
    },
    ChangelogEntry {
        version: "1.0.4",
        date: "2026-10",
        highlights: &[
            "Added live battery wattage, charging speed, and temperature telemetry from Android.",
            "Expanded studio themes to 7 palettes: Midnight, Daylight, AMOLED, Ocean, Nord, Emerald, Sunset.",
        ],
    },
    ChangelogEntry {
        version: "1.0.3",
        date: "2026-09",
        highlights: &[
            "Added Phone Media Remote controls (Play/Pause, Skip, Volume, Mute).",
            "Added Outbox folder auto-watcher and indeterminate progress bars.",
        ],
    },
    ChangelogEntry {
        version: "1.0.2",
        date: "2026-08",
        highlights: &[
            "Added 6-digit PIN pairing fallback with rate limiting and automatic rotation.",
            "Added per-app notification muting and bidirectional dismiss sync.",
        ],
    },
    ChangelogEntry {
        version: "1.0.1",
        date: "2026-07",
        highlights: &[
            "Added single-instance enforcement and close-to-tray background mode.",
            "Added manual IP verification via /api/info.",
        ],
    },
    ChangelogEntry {
        version: "1.0.0",
        date: "2026-06",
        highlights: &[
            "Initial local-first release: zero cloud, 64 KB disk-to-network streaming, QR pairing.",
            "Real-time clipboard sync, UDP Wi-Fi discovery, and native notification mirroring.",
        ],
    },
];

/// Detected active Linux firewall state (checked without sudo).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FirewallStatus {
    NoneOrInactive,
    UfwActive,
    FirewalldActive,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    WindowsTip,
}

impl FirewallStatus {
    pub fn allow_command(&self, tcp_port: u16, udp_port: u16) -> Option<String> {
        match self {
            Self::UfwActive => Some(format!(
                "sudo ufw allow {tcp_port}/tcp && sudo ufw allow {udp_port}/udp"
            )),
            Self::FirewalldActive => Some(format!(
                "sudo firewall-cmd --permanent --add-port={tcp_port}/tcp --add-port={udp_port}/udp && sudo firewall-cmd --reload"
            )),
            Self::NoneOrInactive | Self::WindowsTip => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::UfwActive => "UFW",
            Self::FirewalldActive => "firewalld",
            Self::WindowsTip => "Windows Defender Firewall",
            Self::NoneOrInactive => "None detected",
        }
    }
}

/// Detect an active local firewall without prompting for sudo.
/// Safe to call once on startup or on a background thread.
pub fn detect_firewall() -> FirewallStatus {
    #[cfg(target_os = "linux")]
    {
        if is_systemd_service_active("ufw") {
            return FirewallStatus::UfwActive;
        }
        if is_systemd_service_active("firewalld") {
            return FirewallStatus::FirewalldActive;
        }
        FirewallStatus::NoneOrInactive
    }
    #[cfg(target_os = "windows")]
    {
        FirewallStatus::WindowsTip
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        FirewallStatus::NoneOrInactive
    }
}

#[cfg(target_os = "linux")]
fn is_systemd_service_active(unit: &str) -> bool {
    std::process::Command::new("systemctl")
        .args(["is-active", "--quiet", unit])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}
