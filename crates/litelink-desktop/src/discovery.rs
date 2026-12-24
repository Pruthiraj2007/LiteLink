use std::net::Ipv4Addr;
use std::time::Duration;

use litelink_core::protocol::DiscoveryBeacon;
use litelink_core::{DISCOVERY_PORT, PROTOCOL_VERSION};
use tokio::net::{TcpStream, UdpSocket};

use crate::state::{unix_now, AppState, DiscoveredDevice};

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
pub async fn run_discovery_beacon(state: AppState) {
    let Ok(socket) = UdpSocket::bind("0.0.0.0:0").await else {
        eprintln!("[litelink] Warning: could not bind UDP discovery sender");
        return;
    };
    let _ = socket.set_broadcast(true);

    loop {
        let cfg = state.config();
        let lan_ip = litelink_core::detect_lan_ip();
        let beacon = DiscoveryBeacon {
            app: "litelink".to_string(),
            protocol_version: PROTOCOL_VERSION,
            device_id: cfg.device_id,
            device_name: cfg.device_name,
            model: "Windows PC".to_string(),
            platform: "windows".to_string(),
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

/// Listens on UDP port 47891 for nearby LiteLink Android devices advertising on Wi-Fi.
pub async fn run_discovery_listener(state: AppState) {
    let Ok(socket) = UdpSocket::bind(("0.0.0.0", DISCOVERY_PORT)).await else {
        eprintln!("[litelink] Warning: could not bind UDP discovery listener on {DISCOVERY_PORT}");
        return;
    };

    let mut buf = [0u8; 2048];
    loop {
        let Ok((len, src)) = socket.recv_from(&mut buf).await else {
            continue;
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

/// Active TCP subnet probe for routers/hotspots that block UDP broadcasts completely.
/// Probes `x.x.x.1..=254` on the LiteLink port in parallel with a short 220ms timeout.
pub async fn scan_wifi_subnet(state: AppState) {
    let lan_ip = litelink_core::detect_lan_ip();
    let Ok(ipv4) = lan_ip.parse::<Ipv4Addr>() else {
        state.push_activity("Subnet scan failed: no LAN IPv4 address");
        return;
    };
    let port = state.config().port;
    let o = ipv4.octets();
    let prefix = format!("{}.{}.{}", o[0], o[1], o[2]);
    state.push_activity(format!("Scanning {prefix}.1–254 for LiteLink devices…"));

    let mut handles = Vec::with_capacity(254);
    for host in 1u8..=254u8 {
        if host == o[3] {
            continue;
        }
        let ip = format!("{prefix}.{host}");
        let state_clone = state.clone();
        handles.push(tokio::spawn(async move {
            let addr = format!("{ip}:{port}");
            if let Ok(Ok(_stream)) =
                tokio::time::timeout(Duration::from_millis(220), TcpStream::connect(&addr)).await
            {
                state_clone.record_discovered(DiscoveredDevice {
                    device_id: format!("lan-{ip}"),
                    name: format!("LiteLink Device ({ip})"),
                    model: "Wi-Fi".to_string(),
                    platform: "lan".to_string(),
                    ip,
                    port,
                    last_seen_unix: unix_now(),
                });
                true
            } else {
                false
            }
        }));
    }

    let mut found = 0usize;
    for h in handles {
        if matches!(h.await, Ok(true)) {
            found += 1;
        }
    }
    state.push_activity(format!("Wi-Fi scan finished ({found} device(s) responded on port {port})"));
}
