use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;

use litelink_core::protocol::DiscoveryBeacon;
use litelink_core::{DISCOVERY_PORT, PROTOCOL_VERSION};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio::sync::Semaphore;

use crate::state::{unix_now, AppState, DiscoveredDevice};

const MAX_DISCOVERED_ENTRIES: usize = 64;
const MAX_BEACON_FIELD_CHARS: usize = 64;
const DEFAULT_FALLBACK_NETMASK: Ipv4Addr = Ipv4Addr::new(255, 255, 255, 0);

fn platform_metadata() -> (&'static str, &'static str) {
    if cfg!(target_os = "windows") {
        ("Windows PC", "windows")
    } else if cfg!(target_os = "linux") {
        ("Linux PC", "linux")
    } else if cfg!(target_os = "macos") {
        ("Mac", "macos")
    } else {
        ("Desktop PC", std::env::consts::OS)
    }
}

fn effective_device_name(configured: &str) -> String {
    let trimmed = configured.trim();
    if !trimmed.is_empty() && trimmed != "Windows-PC" && trimmed != "Linux-PC" {
        return trimmed.to_string();
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(hostname) = std::fs::read_to_string("/etc/hostname") {
            let h = hostname.trim();
            if !h.is_empty() {
                return h.to_string();
            }
        }
    }
    if !trimmed.is_empty() {
        trimmed.to_string()
    } else if cfg!(target_os = "linux") {
        "Linux-PC".to_string()
    } else {
        "Windows-PC".to_string()
    }
}

fn is_routable_lan_ipv4(ip: Ipv4Addr) -> bool {
    !ip.is_loopback()
        && !ip.is_link_local()
        && !ip.is_unspecified()
        && !ip.is_multicast()
        && !ip.is_broadcast()
}

#[cfg(any(target_os = "linux", test))]
fn prefix_len_to_mask(prefix_len: u8) -> Option<Ipv4Addr> {
    if prefix_len == 0 || prefix_len > 32 {
        return None;
    }
    let bits = if prefix_len == 32 {
        u32::MAX
    } else {
        u32::MAX << (32 - prefix_len)
    };
    Some(Ipv4Addr::from(bits))
}

#[cfg(target_os = "windows")]
fn local_subnet_mask(target_ip: Ipv4Addr) -> Option<Ipv4Addr> {
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MIB_IPADDRROW {
        dw_addr: u32,
        dw_index: u32,
        dw_mask: u32,
        dw_bcast_addr: u32,
        dw_reasm_size: u32,
        unused1: u16,
        w_type: u16,
    }

    #[link(name = "iphlpapi")]
    extern "system" {
        fn GetIpAddrTable(
            p_ip_addr_table: *mut u8,
            pdw_size: *mut u32,
            b_order: i32,
        ) -> u32;
    }

    let mut size: u32 = 0;
    let first = unsafe { GetIpAddrTable(std::ptr::null_mut(), &mut size, 0) };
    const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
    if (first != ERROR_INSUFFICIENT_BUFFER && first != 0) || size == 0 || size > 1024 * 1024 {
        return None;
    }

    let words = (size as usize).div_ceil(4);
    let mut buf = vec![0u32; words];
    let rc = unsafe { GetIpAddrTable(buf.as_mut_ptr() as *mut u8, &mut size, 0) };
    if rc != 0 {
        return None;
    }

    let byte_len = (size as usize).min(buf.len() * 4);
    if byte_len < 4 {
        return None;
    }
    let count = buf[0] as usize;
    let row_size = std::mem::size_of::<MIB_IPADDRROW>();
    let max_rows = (byte_len - 4) / row_size;
    let rows_ptr = unsafe { (buf.as_ptr() as *const u8).add(4) as *const MIB_IPADDRROW };

    for i in 0..count.min(max_rows) {
        let row = unsafe { std::ptr::read_unaligned(rows_ptr.add(i)) };
        let addr = Ipv4Addr::from(row.dw_addr.to_ne_bytes());
        if addr == target_ip {
            let mask = Ipv4Addr::from(row.dw_mask.to_ne_bytes());
            if u32::from(mask) != 0 {
                return Some(mask);
            }
        }
    }
    None
}

#[cfg(any(target_os = "linux", test))]
fn parse_ip_addr_cidr(output: &str, target_ip: Ipv4Addr) -> Option<Ipv4Addr> {
    for line in output.lines() {
        let mut tokens = line.split_whitespace();
        while let Some(tok) = tokens.next() {
            if tok == "inet" {
                if let Some(cidr) = tokens.next() {
                    if let Some((ip_s, prefix_s)) = cidr.split_once('/') {
                        if let (Ok(ip), Ok(prefix)) =
                            (ip_s.parse::<Ipv4Addr>(), prefix_s.parse::<u8>())
                        {
                            if ip == target_ip {
                                return prefix_len_to_mask(prefix);
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn local_subnet_mask(target_ip: Ipv4Addr) -> Option<Ipv4Addr> {
    let out = std::process::Command::new("ip")
        .args(["-o", "-4", "addr", "show"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    parse_ip_addr_cidr(&String::from_utf8_lossy(&out.stdout), target_ip)
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn local_subnet_mask(_target_ip: Ipv4Addr) -> Option<Ipv4Addr> {
    None
}

fn directed_broadcast_addr(ip: Ipv4Addr, mask: Ipv4Addr) -> Ipv4Addr {
    Ipv4Addr::from(u32::from(ip) | !u32::from(mask))
}

/// Computes directed subnet broadcast targets using the real OS subnet mask
/// (falling back to `/24` when unavailable) alongside `255.255.255.255`.
/// Skips loopback, link-local, and unspecified addresses.
fn broadcast_targets_with_mask(lan_ip: &str, mask: Option<Ipv4Addr>) -> Vec<String> {
    let Ok(ipv4) = lan_ip.parse::<Ipv4Addr>() else {
        return Vec::new();
    };
    if !is_routable_lan_ipv4(ipv4) {
        return Vec::new();
    }
    let limited = format!("255.255.255.255:{DISCOVERY_PORT}");
    let mut targets = vec![limited.clone()];
    let effective_mask = mask.unwrap_or(DEFAULT_FALLBACK_NETMASK);
    let bcast = directed_broadcast_addr(ipv4, effective_mask);
    let directed = format!("{bcast}:{DISCOVERY_PORT}");
    if directed != limited {
        targets.push(directed);
    }
    targets
}

fn broadcast_targets(lan_ip: &str) -> Vec<String> {
    let mask = lan_ip.parse::<Ipv4Addr>().ok().and_then(local_subnet_mask);
    broadcast_targets_with_mask(lan_ip, mask)
}

fn scan_hosts_for_subnet(ip: Ipv4Addr, mask: Option<Ipv4Addr>) -> (Vec<Ipv4Addr>, bool) {
    let real_mask = mask.unwrap_or(DEFAULT_FALLBACK_NETMASK);
    let prefix_len = u32::from(real_mask).count_ones();
    // Cap large corporate/VPN subnets (e.g. /16 or /8) to the local /24 so scans stay fast.
    let (scan_mask, clamped) = if prefix_len < 23 {
        (DEFAULT_FALLBACK_NETMASK, true)
    } else if prefix_len >= 31 {
        (DEFAULT_FALLBACK_NETMASK, true)
    } else {
        (real_mask, false)
    };
    let mask_u32 = u32::from(scan_mask);
    let network = u32::from(ip) & mask_u32;
    let broadcast = network | !mask_u32;
    let own = u32::from(ip);
    let mut hosts = Vec::new();
    let start = network.saturating_add(1);
    let end = broadcast.saturating_sub(1);
    if start <= end {
        let count = (end - start).saturating_add(1) as usize;
        hosts.reserve(count.min(512));
        for addr in start..=end {
            if addr != own {
                hosts.push(Ipv4Addr::from(addr));
            }
        }
    }
    (hosts, clamped)
}

fn sanitize_beacon_text(raw: &str, max_chars: usize) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(max_chars)
        .collect()
}

fn record_discovered_bounded(state: &AppState, mut dev: DiscoveredDevice) {
    dev.device_id = sanitize_beacon_text(&dev.device_id, MAX_BEACON_FIELD_CHARS);
    if dev.device_id.is_empty() || dev.port == 0 {
        return;
    }
    dev.name = sanitize_beacon_text(&dev.name, MAX_BEACON_FIELD_CHARS);
    if dev.name.is_empty() {
        dev.name = dev.device_id.clone();
    }
    dev.model = sanitize_beacon_text(&dev.model, MAX_BEACON_FIELD_CHARS);
    dev.platform = sanitize_beacon_text(&dev.platform, MAX_BEACON_FIELD_CHARS);

    let now = unix_now();
    state.with_lock(|d| {
        if dev.device_id == d.config.device_id {
            return;
        }
        d.discovered
            .retain(|_, v| now.saturating_sub(v.last_seen_unix) < 25);
        if !d.discovered.contains_key(&dev.device_id) && d.discovered.len() >= MAX_DISCOVERED_ENTRIES
        {
            if let Some(oldest_id) = d
                .discovered
                .iter()
                .min_by_key(|(_, v)| v.last_seen_unix)
                .map(|(k, _)| k.clone())
            {
                d.discovered.remove(&oldest_id);
            }
        }
        d.discovered.insert(dev.device_id.clone(), dev);
    });
}

/// Broadcasts this PC's presence on both limited and directed subnet broadcasts every 2.5s.
/// Retries socket binding with exponential backoff on transient network errors.
pub async fn run_discovery_beacon(state: AppState) {
    let (model, platform) = platform_metadata();
    let mut backoff = Duration::from_secs(1);
    let max_backoff = Duration::from_secs(30);

    let socket = loop {
        match UdpSocket::bind("0.0.0.0:0").await {
            Ok(s) => {
                let _ = s.set_broadcast(true);
                break s;
            }
            Err(err) => {
                eprintln!("[litelink] Warning: could not bind UDP discovery sender (retrying): {err}");
                tokio::time::sleep(backoff).await;
                backoff = (backoff * 2).min(max_backoff);
            }
        }
    };

    loop {
        let cfg = state.config();
        let lan_ip = state.lan_ip();
        let targets = tokio::task::spawn_blocking({
            let ip = lan_ip.clone();
            move || broadcast_targets(&ip)
        })
        .await
        .unwrap_or_default();

        if !targets.is_empty() {
            let beacon = DiscoveryBeacon {
                app: "litelink".to_string(),
                protocol_version: PROTOCOL_VERSION,
                device_id: cfg.device_id,
                device_name: effective_device_name(&cfg.device_name),
                model: model.to_string(),
                platform: platform.to_string(),
                port: cfg.port,
            };
            if let Ok(payload) = serde_json::to_vec(&beacon) {
                for target in targets {
                    let _ = socket.send_to(&payload, &target).await;
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(2500)).await;
    }
}

/// Listens on UDP port 47891 for nearby LiteLink devices advertising on Wi-Fi.
/// Retries socket binding with exponential backoff if the port is temporarily busy.
pub async fn run_discovery_listener(state: AppState) {
    let mut backoff = Duration::from_secs(1);
    let max_backoff = Duration::from_secs(30);

    loop {
        let socket = match UdpSocket::bind(("0.0.0.0", DISCOVERY_PORT)).await {
            Ok(s) => {
                backoff = Duration::from_secs(1);
                s
            }
            Err(err) => {
                eprintln!(
                    "[litelink] Warning: could not bind UDP discovery listener on {DISCOVERY_PORT} (retrying): {err}"
                );
                tokio::time::sleep(backoff).await;
                backoff = (backoff * 2).min(max_backoff);
                continue;
            }
        };

        let mut buf = [0u8; 2048];
        loop {
            let Ok((len, src)) = socket.recv_from(&mut buf).await else {
                break;
            };
            let Ok(beacon) = serde_json::from_slice::<DiscoveryBeacon>(&buf[..len]) else {
                continue;
            };
            if beacon.app != "litelink" || beacon.device_id.is_empty() || beacon.port == 0 {
                continue;
            }
            record_discovered_bounded(
                &state,
                DiscoveredDevice {
                    device_id: beacon.device_id,
                    name: beacon.device_name,
                    model: beacon.model,
                    platform: beacon.platform,
                    ip: src.ip().to_string(),
                    port: beacon.port,
                    last_seen_unix: unix_now(),
                },
            );
        }
    }
}

async fn probe_litelink_info(ip: &str, port: u16) -> Option<DiscoveredDevice> {
    let addr = format!("{ip}:{port}");
    let mut stream =
        tokio::time::timeout(Duration::from_millis(500), TcpStream::connect(&addr))
            .await
            .ok()?
            .ok()?;

    let req = format!("GET /api/info HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    tokio::time::timeout(Duration::from_millis(500), stream.write_all(req.as_bytes()))
        .await
        .ok()?
        .ok()?;

    let mut resp = Vec::with_capacity(1024);
    let mut buf = [0u8; 512];
    let read_res = tokio::time::timeout(Duration::from_millis(500), async {
        loop {
            match stream.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => {
                    let remain = 2048usize.saturating_sub(resp.len());
                    if remain == 0 {
                        break;
                    }
                    resp.extend_from_slice(&buf[..n.min(remain)]);
                }
                Err(_) => break,
            }
        }
    })
    .await;
    if read_res.is_err() || resp.is_empty() {
        return None;
    }

    let text = String::from_utf8_lossy(&resp);
    let body = text
        .split_once("\r\n\r\n")
        .or_else(|| text.split_once("\n\n"))
        .map(|(_, b)| b)?;

    let json: serde_json::Value = serde_json::from_str(body.trim()).ok()?;
    if json.get("service").and_then(|v| v.as_str()) != Some("litelink") {
        return None;
    }

    let device_id = json
        .get("device_id")
        .and_then(|v| v.as_str())
        .map(|s| sanitize_beacon_text(s, MAX_BEACON_FIELD_CHARS))
        .filter(|s| !s.is_empty())?;

    let name = json
        .get("device_name")
        .and_then(|v| v.as_str())
        .map(|s| sanitize_beacon_text(s, MAX_BEACON_FIELD_CHARS))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| device_id.clone());

    let model = json
        .get("model")
        .and_then(|v| v.as_str())
        .map(|s| sanitize_beacon_text(s, MAX_BEACON_FIELD_CHARS))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "LiteLink Device".to_string());

    let platform = json
        .get("platform")
        .and_then(|v| v.as_str())
        .map(|s| sanitize_beacon_text(s, MAX_BEACON_FIELD_CHARS))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "lan".to_string());

    let reported_port = json
        .get("port")
        .and_then(|v| v.as_u64())
        .and_then(|p| u16::try_from(p).ok())
        .filter(|&p| p > 0)
        .unwrap_or(port);

    Some(DiscoveredDevice {
        device_id,
        name,
        model,
        platform,
        ip: ip.to_string(),
        port: reported_port,
        last_seen_unix: unix_now(),
    })
}

/// Active TCP + HTTP `/api/info` subnet probe for routers/hotspots that block UDP broadcasts.
/// Verifies `service == "litelink"` and records the real `device_id` (no duplicate `lan-<ip>` entries).
pub async fn scan_wifi_subnet(state: AppState) {
    let lan_ip = tokio::task::spawn_blocking(litelink_core::detect_lan_ip)
        .await
        .unwrap_or_default();
    let Ok(ipv4) = lan_ip.parse::<Ipv4Addr>() else {
        state.push_activity("Subnet scan skipped: no active LAN IPv4 address");
        return;
    };
    if !is_routable_lan_ipv4(ipv4) {
        state.push_activity(format!(
            "Subnet scan skipped: {ipv4} is not a routable LAN IPv4 address"
        ));
        return;
    }

    let mask = tokio::task::spawn_blocking(move || local_subnet_mask(ipv4))
        .await
        .ok()
        .flatten();
    let (hosts, clamped) = scan_hosts_for_subnet(ipv4, mask);
    if hosts.is_empty() {
        state.push_activity("Subnet scan skipped: no scannable hosts in subnet");
        return;
    }

    let port = state.config().port;
    let own_device_id = state.config().device_id;
    let suffix = if clamped { " (local /24)" } else { "" };
    state.push_activity(format!(
        "Scanning {} LAN address(es){suffix} for LiteLink devices…",
        hosts.len()
    ));

    let sem = Arc::new(Semaphore::new(64));
    let mut handles = Vec::with_capacity(hosts.len());
    for target_ip in hosts {
        let ip = target_ip.to_string();
        let state_clone = state.clone();
        let own_id = own_device_id.clone();
        let sem_clone = sem.clone();
        handles.push(tokio::spawn(async move {
            let _permit = sem_clone.acquire().await.ok()?;
            let dev = probe_litelink_info(&ip, port).await?;
            if dev.device_id == own_id {
                return None;
            }
            record_discovered_bounded(&state_clone, dev);
            Some(())
        }));
    }

    let mut found = 0usize;
    for h in handles {
        if matches!(h.await, Ok(Some(()))) {
            found += 1;
        }
    }
    state.push_activity(format!(
        "Wi-Fi scan finished ({found} LiteLink device(s) verified on port {port})"
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_non_routable_ipv4() {
        assert!(!is_routable_lan_ipv4(Ipv4Addr::new(127, 0, 0, 1)));
        assert!(!is_routable_lan_ipv4(Ipv4Addr::new(169, 254, 10, 20)));
        assert!(!is_routable_lan_ipv4(Ipv4Addr::new(0, 0, 0, 0)));
        assert!(is_routable_lan_ipv4(Ipv4Addr::new(192, 168, 31, 75)));
        assert!(is_routable_lan_ipv4(Ipv4Addr::new(10, 0, 1, 5)));
    }

    #[test]
    fn computes_directed_broadcast_with_real_mask() {
        assert!(broadcast_targets_with_mask("127.0.0.1", None).is_empty());
        assert!(broadcast_targets_with_mask("169.254.1.2", None).is_empty());
        assert!(broadcast_targets_with_mask("0.0.0.0", None).is_empty());
        assert_eq!(
            broadcast_targets_with_mask("192.168.31.75", Some(Ipv4Addr::new(255, 255, 254, 0))),
            vec![
                format!("255.255.255.255:{DISCOVERY_PORT}"),
                format!("192.168.31.255:{DISCOVERY_PORT}"),
            ]
        );
        assert_eq!(
            broadcast_targets_with_mask("10.0.4.10", Some(Ipv4Addr::new(255, 255, 240, 0))),
            vec![
                format!("255.255.255.255:{DISCOVERY_PORT}"),
                format!("10.0.15.255:{DISCOVERY_PORT}"),
            ]
        );
    }

    #[test]
    fn clamps_large_subnet_scan_and_uses_small_subnet() {
        let (small, small_clamped) = scan_hosts_for_subnet(
            Ipv4Addr::new(192, 168, 1, 10),
            Some(Ipv4Addr::new(255, 255, 255, 192)),
        );
        assert!(!small_clamped);
        assert_eq!(small.len(), 61);
        assert!(!small.contains(&Ipv4Addr::new(192, 168, 1, 10)));

        let (big, big_clamped) = scan_hosts_for_subnet(
            Ipv4Addr::new(10, 20, 30, 40),
            Some(Ipv4Addr::new(255, 255, 0, 0)),
        );
        assert!(big_clamped);
        assert_eq!(big.len(), 253);
    }

    #[test]
    fn parses_linux_ip_addr_cidr_output() {
        let sample = "2: wlan0    inet 192.168.31.75/23 brd 192.168.31.255 scope global wlan0\n";
        assert_eq!(
            parse_ip_addr_cidr(sample, Ipv4Addr::new(192, 168, 31, 75)),
            Some(Ipv4Addr::new(255, 255, 254, 0))
        );
    }

    #[test]
    fn truncates_and_strips_control_chars_from_beacons() {
        let long = format!("  ab\x00cd{}  ", "x".repeat(100));
        let cleaned = sanitize_beacon_text(&long, MAX_BEACON_FIELD_CHARS);
        assert_eq!(cleaned.chars().count(), MAX_BEACON_FIELD_CHARS);
        assert!(cleaned.starts_with("abcd"));
    }
}
