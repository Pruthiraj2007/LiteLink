use std::time::Duration;

use litelink_core::protocol::DiscoveryBeacon;
use litelink_core::{DISCOVERY_PORT, PROTOCOL_VERSION};
use tokio::net::UdpSocket;

use crate::state::{unix_now, AppState, DiscoveredDevice};

/// Broadcasts this PC's presence on the local Wi-Fi subnet every 3 seconds
/// so paired or nearby Android companion apps auto-discover it without scanning.
pub async fn run_discovery_beacon(state: AppState) {
    let Ok(socket) = UdpSocket::bind("0.0.0.0:0").await else {
        eprintln!("[litelink] Warning: could not bind UDP discovery sender");
        return;
    };
    let _ = socket.set_broadcast(true);
    let target = format!("255.255.255.255:{DISCOVERY_PORT}");

    loop {
        let cfg = state.config();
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
            let _ = socket.send_to(&payload, &target).await;
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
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
