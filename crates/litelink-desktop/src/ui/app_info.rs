pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REPO_URL: &str = "https://github.com/Pruthiraj2007/LiteLink";
pub const ISSUES_URL: &str = "https://github.com/Pruthiraj2007/LiteLink/issues";
pub const LICENSE_NAME: &str = "MIT License";

pub struct ChangelogEntry {
    pub version: &'static str,
    pub date: &'static str,
    pub highlights: &'static [&'static str],
}

pub const CHANGELOG: &[ChangelogEntry] = &[
    ChangelogEntry {
        version: "1.0.14",
        date: "2027-01",
        highlights: &[
            "Added paired device renaming with persistent local nicknames and 1-tap Reset on Desktop & Android.",
            "Added bidirectional file transfer cancellation across Desktop (status strip, Home, Files) and Android (Home, Files, Notification Shade), cleaning up partial files immediately.",
            "Added minimal Android Notification Center Hub (PC name + PC battery indicator, always-visible Push Clip / Send File / Ring PC buttons, and automatic PC Media Controls card).",
            "Added 5 selectable PC battery indicator designs in Android Settings → Appearance (Airy Bar, Circular Ring, Fuel Cells, Battery Icon, Fill-Sweep Pill) synced live to Home and notifications.",
        ],
    },
    ChangelogEntry {
        version: "1.0.13",
        date: "2026-12",
        highlights: &[
            "Fixed Windows firewall detector false-positive from stale binary paths and fixed About repo links (Pruthiraj2007/LiteLink).",
            "Hardened PC-phone reconnects: evicted duplicate stale WebSocket sessions, moved Android UDP discovery listener into LiteLinkService for background IP updates, and widened Wi-Fi scan TCP timeout to 500ms.",
            "Added Paired/Online badges on Desktop Nearby Wi-Fi list, clearer PIN request label, wider Manual IP input, and matching dashed Files dropzone.",
        ],
    },
    ChangelogEntry {
        version: "1.0.12",
        date: "2026-12",
        highlights: &[
            "Fixed indeterminate LinearProgressIndicator overload for Material 3 Compose and shipped the live-verified Android pixel polish across all platforms.",
        ],
    },
    ChangelogEntry {
        version: "1.0.11",
        date: "2026-12",
        highlights: &[
            "Live-verified Android pixel polish: full PC names without truncation, distinct speaker − / + volume icons, smooth pill progress bars, Paired badge on Nearby PCs, and crisp swatch rings.",
        ],
    },
    ChangelogEntry {
        version: "1.0.10",
        date: "2026-12",
        highlights: &[
            "Fixed Desktop rail height, nav icon centering, equal-height Bento rows, single-row 6-button Media Remote, stacked Notifications card, rounded pill progress bars & small buttons, dashed dropzone, and Light-mode input contrast.",
            "Unified all Android screens with Soft-Depth AiryCard edges and pill buttons, removed duplicate phone battery line from PC Hero card, and protected headers/badges against text clipping.",
            "Added active MediaController control fallback, live AudioFeedback status from phone to PC, and a Settings > Sync helper for Android 16 Background Audio Hardening.",
        ],
    },
    ChangelogEntry {
        version: "1.0.9",
        date: "2026-12",
        highlights: &[
            "Adopted Soft-Depth / Airy Bento UI across Desktop and Android with exact DESIGN.md Light & Dark tokens, 104px airy nav rail, rounded-full pill controls, ambient Light shadows, and quick Sun/Moon theme toggle.",
            "Live PC media sync: Desktop now broadcasts active track title, artist, source app, and play/pause state (native Windows SMTC & Linux playerctl) straight to Android's player card.",
            "Improved Android remote volume control reliability with main-thread dispatch, OEM step-scale handling (15 vs 100/150 steps), adjust/set fallback, mute-state detection, and live diagnostics.",
        ],
    },
    ChangelogEntry {
        version: "1.0.8",
        date: "2026-12",
        highlights: &[
            "Non-blocking Windows & Linux firewall detection with 1-click Fix Firewall (Admin / pkexec) button.",
            "Detects Public Wi-Fi profiles on Windows and offers switching home Wi-Fi to Private.",
            "Installer firewall profile choice (Private, Any, or None) in LiteLink.iss and install.ps1.",
        ],
    },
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

/// Detected local firewall state (checked asynchronously without blocking the UI thread).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FirewallStatus {
    Checking,
    #[cfg_attr(target_os = "windows", allow(dead_code))]
    NoneOrInactive,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    UfwActive,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    FirewalldActive,
    WindowsOk {
        profile: String,
        network_name: String,
    },
    WindowsNeedsFix {
        profile: String,
        network_name: String,
        interface_alias: String,
        is_public: bool,
        has_tcp_rule: bool,
        has_udp_rule: bool,
    },
}

/// Result pushed back to the UI thread from a background firewall check or fix.
#[derive(Clone, Debug)]
pub struct FirewallUpdate {
    pub status: FirewallStatus,
    pub message: Option<(String, bool)>,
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
            Self::Checking
            | Self::NoneOrInactive
            | Self::WindowsOk { .. }
            | Self::WindowsNeedsFix { .. } => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Checking => "Checking…",
            Self::UfwActive => "UFW",
            Self::FirewalldActive => "firewalld",
            Self::WindowsOk { .. } | Self::WindowsNeedsFix { .. } => "Windows Defender Firewall",
            Self::NoneOrInactive => "None detected",
        }
    }
}

/// Detect the active local firewall without prompting for elevation.
/// Must be called on a background thread (never on the egui UI thread).
pub fn detect_firewall(tcp_port: u16, udp_port: u16) -> FirewallStatus {
    #[cfg(target_os = "linux")]
    {
        let _ = (tcp_port, udp_port);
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
        detect_windows_firewall(tcp_port, udp_port)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (tcp_port, udp_port);
        FirewallStatus::NoneOrInactive
    }
}

/// Apply firewall allow rules on a background thread (triggers a single standard
/// UAC prompt on Windows or polkit `pkexec` prompt on Linux), then re-checks status.
pub fn apply_firewall_fix(
    current: &FirewallStatus,
    tcp_port: u16,
    udp_port: u16,
    switch_to_private: bool,
) -> FirewallUpdate {
    #[cfg(target_os = "windows")]
    {
        let (iface, is_public) = match current {
            FirewallStatus::WindowsNeedsFix {
                interface_alias,
                is_public,
                ..
            } => (interface_alias.clone(), *is_public),
            _ => (String::new(), false),
        };
        let res = apply_windows_firewall_fix(
            tcp_port,
            udp_port,
            switch_to_private && is_public,
            &iface,
        );
        let status = detect_windows_firewall(tcp_port, udp_port);
        let message = match res {
            Ok(msg) => Some((msg, true)),
            Err(err) => Some((err, false)),
        };
        FirewallUpdate { status, message }
    }
    #[cfg(target_os = "linux")]
    {
        let _ = switch_to_private;
        let res = apply_linux_firewall_fix(current, tcp_port, udp_port);
        let status = detect_firewall(tcp_port, udp_port);
        let message = match res {
            Ok(msg) => Some((msg, true)),
            Err(err) => Some((err, false)),
        };
        FirewallUpdate { status, message }
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (current, tcp_port, udp_port, switch_to_private);
        FirewallUpdate {
            status: FirewallStatus::NoneOrInactive,
            message: Some((
                "Automatic firewall setup is not supported on this OS.".to_string(),
                false,
            )),
        }
    }
}

/// Parse the `PROFILE|IFACE|NETNAME|TCP_OK|UDP_OK` output from the Windows probe script.
pub fn parse_windows_firewall_probe(raw: &str) -> FirewallStatus {
    let line = raw
        .lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty() && l.matches('|').count() >= 4)
        .unwrap_or("");
    let parts: Vec<&str> = line.split('|').collect();
    if parts.len() < 5 {
        return FirewallStatus::WindowsNeedsFix {
            profile: "Unknown".to_string(),
            network_name: String::new(),
            interface_alias: String::new(),
            is_public: false,
            has_tcp_rule: false,
            has_udp_rule: false,
        };
    }

    let profile = if parts[0].trim().is_empty() {
        "Unknown".to_string()
    } else {
        parts[0].trim().to_string()
    };
    let interface_alias = parts[1].trim().to_string();
    let network_name = parts[2].trim().to_string();
    let has_tcp_rule = parts[3].trim().eq_ignore_ascii_case("true");
    let has_udp_rule = parts[4].trim().eq_ignore_ascii_case("true");
    let is_public = profile.eq_ignore_ascii_case("Public");

    if has_tcp_rule && has_udp_rule {
        FirewallStatus::WindowsOk {
            profile,
            network_name,
        }
    } else {
        FirewallStatus::WindowsNeedsFix {
            profile,
            network_name,
            interface_alias,
            is_public,
            has_tcp_rule,
            has_udp_rule,
        }
    }
}

#[cfg(target_os = "windows")]
fn powershell_no_window(script: &str) -> std::io::Result<std::process::Output> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
}

#[cfg(target_os = "windows")]
fn detect_windows_firewall(tcp_port: u16, udp_port: u16) -> FirewallStatus {
    let exe_path = std::env::current_exe()
        .map(|p| p.to_string_lossy().replace('\'', "''"))
        .unwrap_or_default();
    let script = format!(
        r#"$ErrorActionPreference='SilentlyContinue'
$exe = '{exe_path}'.ToLowerInvariant()
$p = Get-NetConnectionProfile | Where-Object {{ $_.IPv4Connectivity -ne 'Disconnected' }} | Sort-Object @{{ Expression = {{ if ($_.InterfaceAlias -match 'Wi-Fi|WiFi|WLAN') {{ 0 }} else {{ 1 }} }} }} | Select-Object -First 1
$cat = if ($p) {{ "$($p.NetworkCategory)" }} else {{ 'Unknown' }}
$iface = if ($p) {{ ("$($p.InterfaceAlias)" -replace '\|',' ') }} else {{ '' }}
$nname = if ($p) {{ ("$($p.Name)" -replace '\|',' ') }} else {{ '' }}
function Test-LLRule([string]$proto, [int]$port, [string]$activeCat) {{
  $rules = Get-NetFirewallRule -Direction Inbound -Action Allow -Enabled True | Where-Object {{ $_.DisplayName -like "LiteLink*" }}
  foreach ($r in $rules) {{
    $pf = $r | Get-NetFirewallPortFilter
    if ($pf.Protocol -ne $proto) {{ continue }}
    if (-not ($pf.LocalPort -contains "$port" -or $pf.LocalPort -eq 'Any')) {{ continue }}
    $af = $r | Get-NetFirewallApplicationFilter
    $prog = "$($af.Program)".Trim()
    if ($prog -and $prog -ne 'Any') {{
      $expanded = [Environment]::ExpandEnvironmentVariables($prog).ToLowerInvariant()
      if ($exe -and $expanded -ne $exe) {{ continue }}
    }}
    $rp = "$($r.Profile)"
    if ($rp -match 'Any') {{ return $true }}
    if ($activeCat -eq 'Private' -and $rp -match 'Private') {{ return $true }}
    if ($activeCat -eq 'Public' -and $rp -match 'Public') {{ return $true }}
    if ($activeCat -eq 'DomainAuthenticated' -and $rp -match 'Domain') {{ return $true }}
    if ($activeCat -eq 'Unknown' -and $rp -match 'Private' -and $rp -match 'Public') {{ return $true }}
  }}
  return $false
}}
$tcpOk = Test-LLRule 'TCP' {tcp_port} $cat
$udpOk = Test-LLRule 'UDP' {udp_port} $cat
Write-Output "$cat|$iface|$nname|$tcpOk|$udpOk""#
    );

    match powershell_no_window(&script) {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            parse_windows_firewall_probe(&stdout)
        }
        Err(_) => parse_windows_firewall_probe(""),
    }
}

#[cfg(target_os = "windows")]
fn apply_windows_firewall_fix(
    tcp_port: u16,
    udp_port: u16,
    switch_to_private: bool,
    interface_alias: &str,
) -> Result<String, String> {
    let tcp_name = format!("LiteLink Sync (TCP {tcp_port})");
    let udp_name = format!("LiteLink Discovery (UDP {udp_port})");
    let profile_arg = "private,public";
    let mut cmds = vec![
        format!("netsh advfirewall firewall delete rule name=\"{tcp_name}\" | Out-Null"),
        format!("netsh advfirewall firewall delete rule name=\"{udp_name}\" | Out-Null"),
        format!(
            "netsh advfirewall firewall add rule name=\"{tcp_name}\" dir=in action=allow protocol=TCP localport={tcp_port} profile={profile_arg} | Out-Null"
        ),
        format!(
            "netsh advfirewall firewall add rule name=\"{udp_name}\" dir=in action=allow protocol=UDP localport={udp_port} profile={profile_arg} | Out-Null"
        ),
    ];
    if switch_to_private && !interface_alias.trim().is_empty() {
        let escaped = interface_alias.replace('\'', "''");
        cmds.push(format!(
            "Set-NetConnectionProfile -InterfaceAlias '{escaped}' -NetworkCategory Private -ErrorAction SilentlyContinue"
        ));
    }
    let inner_script = cmds.join("; ");
    let encoded_inner = encode_powershell_utf16le(&inner_script);
    let wrapper = format!(
        "try {{ $p = Start-Process -FilePath 'powershell.exe' -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-EncodedCommand','{encoded_inner}'; if ($p.ExitCode -eq 0) {{ Write-Output 'OK' }} else {{ Write-Output \"EXIT:$($p.ExitCode)\" }} }} catch {{ Write-Output 'CANCELLED' }}"
    );

    let out = powershell_no_window(&wrapper)
        .map_err(|e| format!("Failed to launch UAC prompt: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let trimmed = stdout.trim();
    if trimmed == "OK" {
        if switch_to_private {
            Ok("Firewall rules added and Wi-Fi switched to Private.".to_string())
        } else {
            Ok(format!(
                "Allowed TCP {tcp_port} & UDP {udp_port} in Windows Firewall."
            ))
        }
    } else if trimmed == "CANCELLED" {
        Err("Administrator prompt was cancelled.".to_string())
    } else {
        Err(format!("Firewall update did not complete ({trimmed})."))
    }
}

#[cfg(target_os = "windows")]
fn encode_powershell_utf16le(script: &str) -> String {
    const TABLE: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = if chunk.len() > 1 { chunk[1] as usize } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as usize } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[(n >> 18) & 63] as char);
        out.push(TABLE[(n >> 12) & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n & 63] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(target_os = "linux")]
fn apply_linux_firewall_fix(
    current: &FirewallStatus,
    tcp_port: u16,
    udp_port: u16,
) -> Result<String, String> {
    let sh_cmd = match current {
        FirewallStatus::UfwActive => {
            format!("ufw allow {tcp_port}/tcp && ufw allow {udp_port}/udp")
        }
        FirewallStatus::FirewalldActive => format!(
            "firewall-cmd --permanent --add-port={tcp_port}/tcp --add-port={udp_port}/udp && firewall-cmd --reload"
        ),
        _ => return Ok("No active firewall requires changes.".to_string()),
    };

    let status = std::process::Command::new("pkexec")
        .args(["sh", "-c", &sh_cmd])
        .status()
        .map_err(|e| format!("pkexec unavailable ({e}). Use the copyable command instead."))?;

    if status.success() {
        Ok(format!(
            "Allowed TCP {tcp_port} & UDP {udp_port} in {}.",
            current.name()
        ))
    } else if status.code() == Some(126) || status.code() == Some(127) {
        Err("Authorization cancelled or denied.".to_string())
    } else {
        Err(format!(
            "Firewall command exited with status {status}. Use the copyable command instead."
        ))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_windows_firewall_probe_ok() {
        let s = parse_windows_firewall_probe("Private|Wi-Fi|HomeNet|True|True\r\n");
        assert_eq!(
            s,
            FirewallStatus::WindowsOk {
                profile: "Private".to_string(),
                network_name: "HomeNet".to_string(),
            }
        );
    }

    #[test]
    fn parses_windows_firewall_probe_public_missing_rules() {
        let s = parse_windows_firewall_probe("Public|Wi-Fi|PRAVAT|False|False");
        assert_eq!(
            s,
            FirewallStatus::WindowsNeedsFix {
                profile: "Public".to_string(),
                network_name: "PRAVAT".to_string(),
                interface_alias: "Wi-Fi".to_string(),
                is_public: true,
                has_tcp_rule: false,
                has_udp_rule: false,
            }
        );
    }

    #[test]
    fn parses_windows_firewall_probe_partial_or_empty() {
        let partial = parse_windows_firewall_probe("Private|Wi-Fi|Home|True|False");
        assert!(matches!(
            partial,
            FirewallStatus::WindowsNeedsFix {
                has_tcp_rule: true,
                has_udp_rule: false,
                is_public: false,
                ..
            }
        ));
        let empty = parse_windows_firewall_probe("");
        assert!(matches!(empty, FirewallStatus::WindowsNeedsFix { .. }));
    }
}
