use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;

use litelink_core::protocol::DiscoveryBeacon;
use litelink_core::{DISCOVERY_PORT, PROTOCOL_VERSION};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio::sync::Semaphore;

use crate::state::{unix_now, AppState, DiscoveredDevice};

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

/// Computes directed subnet broadcast targets (e.g. `192.168.31.255`) alongside
/// `255.255.255.255` so discovery works even when routers drop limited broadcasts.
fn broadcast_targets(lan_ip: &str) -> Vec<String> {
    let mut targets = vec![format!("255.255.255.255:{DISCOVERY_PORT}")];
    if let Ok(ipv4) = lan_ip.parse::<Ipv4Addr>() {
        let o = ipv4.octets();
        let directed = format!("{}.{}.{}.255:{DISCOVERY_PORT}", o[0], o[1], o[2]);
        if directed != targets[0] {
            targets.push(directed);
        }
    }
    targets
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
        let lan_ip = litelink_core::detect_lan_ip();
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
            for target in broadcast_targets(&lan_ip) {
                let _ = socket.send_to(&payload, &target).await;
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
            if beacon.app != "litelink" || beacon.device_id.is_empty() {
                continue;
            }
            state.record_discovered(DiscoveredDevice {
                device_id: beacon.device_id,
                name: beacon.device_name,
                model: beacon.model,
                platform: beacon.platform,
                ip: src.ip().to_string(),
                port: beacon.port,
                last_seen_unix: unix_now(),
            });
        }
    }
}

async fn probe_litelink_info(ip: &str, port: u16) -> Option<DiscoveredDevice> {
    let addr = format!("{ip}:{port}");
    let mut stream =
        tokio::time::timeout(Duration::from_millis(220), TcpStream::connect(&addr))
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
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();

    let name = json
        .get("device_name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&device_id)
        .to_string();

    let model = json
        .get("model")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("LiteLink Device")
        .to_string();

    let platform = json
        .get("platform")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("lan")
        .to_string();

    let reported_port = json
        .get("port")
        .and_then(|v| v.as_u64())
        .and_then(|p| u16::try_from(p).ok())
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
    let lan_ip = litelink_core::detect_lan_ip();
    let Ok(ipv4) = lan_ip.parse::<Ipv4Addr>() else {
        state.push_activity("Subnet scan failed: no LAN IPv4 address");
        return;
    };
    let port = state.config().port;
    let own_device_id = state.config().device_id;
    let o = ipv4.octets();
    let prefix = format!("{}.{}.{}", o[0], o[1], o[2]);
    state.push_activity(format!("Scanning {prefix}.1–254 for LiteLink devices…"));

    let sem = Arc::new(Semaphore::new(64));
    let mut handles = Vec::with_capacity(254);
    for host in 1u8..=254u8 {
        if host == o[3] {
            continue;
        }
        let ip = format!("{prefix}.{host}");
        let state_clone = state.clone();
        let own_id = own_device_id.clone();
        let sem_clone = sem.clone();
        handles.push(tokio::spawn(async move {
            let _permit = sem_clone.acquire().await.ok()?;
            let dev = probe_litelink_info(&ip, port).await?;
            if dev.device_id == own_id {
                return None;
            }
            state_clone.record_discovered(dev);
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
