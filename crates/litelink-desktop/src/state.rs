use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use directories::UserDirs;
use litelink_core::config::{generate_pin, generate_token, AppConfig, PairedDevice};
use litelink_core::protocol::{
    ClipboardEntry, DeviceTelemetry, MediaState, PhoneNotification, ReceivedFileInfo,
    ServerMessage, SharedFileInfo,
};
use litelink_core::security::{constant_time_eq, hash_text};
use litelink_core::MAX_HISTORY_ITEMS;
use tokio::sync::broadcast;

/// Live metadata for an active streaming file upload or download.
#[derive(Debug, Clone)]
pub struct ActiveTransfer {
    pub file_name: String,
    pub direction: &'static str, // "receiving" | "sending"
    pub transferred_bytes: u64,
    pub total_bytes: Option<u64>,
}

/// Active WebSocket connection state for a paired device.
#[derive(Debug, Clone)]
pub struct ConnectedDevice {
    #[allow(dead_code)]
    pub conn_id: u64,
    pub device_id: String,
    pub name: String,
    pub model: String,
    pub platform: String,
    pub addr: String,
    #[allow(dead_code)]
    pub connected_unix: u64,
    pub telemetry: DeviceTelemetry,
    pub media: MediaState,
}

/// A nearby LiteLink device discovered automatically via UDP on the same Wi-Fi.
#[derive(Debug, Clone)]
pub struct DiscoveredDevice {
    pub device_id: String,
    pub name: String,
    #[allow(dead_code)]
    pub model: String,
    pub platform: String,
    pub ip: String,
    pub port: u16,
    pub last_seen_unix: u64,
}

/// A phone or accessory discovered via native Windows Bluetooth (`bthprops.cpl`).
#[derive(Debug, Clone)]
pub struct BluetoothDeviceInfo {
    pub name: String,
    pub address: String,
    pub is_phone: bool,
    pub connected: bool,
    pub paired: bool,
    #[allow(dead_code)]
    pub last_seen_unix: u64,
}

/// Pending one-time pairing approval initiated from an Android device.
#[derive(Debug, Clone)]
pub struct PendingPairing {
    pub request_id: String,
    pub device_id: String,
    pub device_name: String,
    pub model: String,
    pub platform: String,
    pub verification_code: String,
    pub requested_unix: u64,
    pub status: PairApprovalState,
}

#[derive(Debug, Clone)]
pub enum PairApprovalState {
    Pending,
    Approved { token: String },
    Rejected,
}

#[derive(Debug, Clone)]
pub struct OfferedFileRecord {
    pub info: SharedFileInfo,
    pub path: PathBuf,
}

/// Interior-mutable runtime snapshot protected by a short-lived std Mutex.
pub struct RuntimeData {
    pub config: AppConfig,
    pub lan_ip: String,
    pub config_path: PathBuf,
    pub next_conn_id: u64,
    pub clients: HashMap<u64, ConnectedDevice>,
    pub discovered: HashMap<String, DiscoveredDevice>,
    pub bluetooth_devices: Vec<BluetoothDeviceInfo>,
    pub pending_pairings: HashMap<String, PendingPairing>,
    pub clipboard_history: VecDeque<ClipboardEntry>,
    pub last_clipboard_hash: String,
    pub offered_files: Vec<OfferedFileRecord>,
    pub watched_outbox_seen: HashSet<PathBuf>,
    pub received_files: VecDeque<ReceivedFileInfo>,
    pub notifications: VecDeque<PhoneNotification>,
    pub active_transfers: HashMap<u64, ActiveTransfer>,
    pub next_transfer_id: u64,
    pub last_status_message: String,
    pub activity_log: VecDeque<String>,
}

/// Shared application state cloned cheaply across Axum handlers, tasks, and GUI.
#[derive(Clone)]
pub struct AppState {
    inner: Arc<Mutex<RuntimeData>>,
    tx: broadcast::Sender<ServerMessage>,
}

impl AppState {
    pub fn load_or_init() -> Result<Self> {
        let config_path = default_config_path();
        let download_dir = default_download_dir();
        let outbox_dir = download_dir.join("Outbox");
        std::fs::create_dir_all(&download_dir)
            .with_context(|| format!("Failed to create download dir {}", download_dir.display()))?;
        std::fs::create_dir_all(&outbox_dir)
            .with_context(|| format!("Failed to create outbox dir {}", outbox_dir.display()))?;

        let config = if config_path.exists() {
            let raw = std::fs::read_to_string(&config_path)
                .with_context(|| format!("Failed to read {}", config_path.display()))?;
            match serde_json::from_str::<AppConfig>(&raw) {
                Ok(mut parsed) => {
                    let _ = std::fs::create_dir_all(&parsed.download_dir);
                    if parsed.outbox_dir.trim().is_empty() {
                        parsed.outbox_dir = outbox_dir.to_string_lossy().to_string();
                    }
                    let _ = std::fs::create_dir_all(&parsed.outbox_dir);
                    parsed
                }
                Err(_) => {
                    // Clean migration if upgrading from older v0.1 config schema.
                    let cfg = AppConfig::generate(
                        detect_device_name(),
                        download_dir.to_string_lossy().to_string(),
                        outbox_dir.to_string_lossy().to_string(),
                    );
                    save_config_to(&config_path, &cfg)?;
                    cfg
                }
            }
        } else {
            let cfg = AppConfig::generate(
                detect_device_name(),
                download_dir.to_string_lossy().to_string(),
                outbox_dir.to_string_lossy().to_string(),
            );
            save_config_to(&config_path, &cfg)?;
            cfg
        };

        let lan_ip = litelink_core::detect_lan_ip();
        let (tx, _) = broadcast::channel(128);

        let mut log = VecDeque::with_capacity(MAX_HISTORY_ITEMS);
        log.push_front("LiteLink ecosystem service started".to_string());

        let inner = RuntimeData {
            config,
            lan_ip,
            config_path,
            next_conn_id: 1,
            clients: HashMap::new(),
            discovered: HashMap::new(),
            bluetooth_devices: Vec::new(),
            pending_pairings: HashMap::new(),
            clipboard_history: VecDeque::with_capacity(MAX_HISTORY_ITEMS),
            last_clipboard_hash: String::new(),
            offered_files: Vec::new(),
            watched_outbox_seen: HashSet::new(),
            received_files: VecDeque::with_capacity(MAX_HISTORY_ITEMS),
            notifications: VecDeque::with_capacity(MAX_HISTORY_ITEMS),
            active_transfers: HashMap::new(),
            next_transfer_id: 1,
            last_status_message: "Discovering paired devices on Wi-Fi…".to_string(),
            activity_log: log,
        };

        Ok(Self {
            inner: Arc::new(Mutex::new(inner)),
            tx,
        })
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ServerMessage> {
        self.tx.subscribe()
    }

    pub fn broadcast(&self, msg: ServerMessage) {
        let _ = self.tx.send(msg);
    }

    pub fn with_lock<R>(&self, f: impl FnOnce(&mut RuntimeData) -> R) -> R {
        let mut guard = self.inner.lock().expect("AppState mutex poisoned");
        f(&mut guard)
    }

    pub fn config(&self) -> AppConfig {
        self.with_lock(|d| d.config.clone())
    }

    pub fn update_config(&self, f: impl FnOnce(&mut AppConfig)) {
        self.with_lock(|d| {
            f(&mut d.config);
            let _ = save_config_to(&d.config_path, &d.config);
        });
    }

    pub fn push_activity(&self, entry: impl Into<String>) {
        let msg = entry.into();
        self.with_lock(|d| {
            d.last_status_message = msg.clone();
            push_bounded(&mut d.activity_log, msg, MAX_HISTORY_ITEMS);
        });
    }

    /// Authenticate a request token against all persistently paired devices.
    /// Returns the matching `PairedDevice` snapshot if valid.
    pub fn authenticate_token(&self, candidate: &str) -> Option<PairedDevice> {
        let mut matched = None;
        self.with_lock(|d| {
            for dev in &mut d.config.paired_devices {
                if constant_time_eq(candidate, &dev.token) {
                    dev.last_seen_unix = unix_now();
                    matched = Some(dev.clone());
                    break;
                }
            }
        });
        matched
    }

    /// Create a pending one-time pairing approval with a matching 6-digit code.
    pub fn create_pairing_request(
        &self,
        device_id: String,
        device_name: String,
        model: String,
        platform: String,
    ) -> PendingPairing {
        let request_id = generate_token()[..16].to_string();
        let verification_code = generate_pin();
        let pending = PendingPairing {
            request_id: request_id.clone(),
            device_id: device_id.chars().take(64).collect(),
            device_name: device_name.chars().take(48).collect(),
            model: model.chars().take(48).collect(),
            platform: platform.chars().take(24).collect(),
            verification_code,
            requested_unix: unix_now(),
            status: PairApprovalState::Pending,
        };
        self.with_lock(|d| {
            // Drop stale requests from the same device or older than 5 minutes.
            let now = unix_now();
            d.pending_pairings.retain(|_, p| {
                now.saturating_sub(p.requested_unix) < 300 && p.device_id != pending.device_id
            });
            d.pending_pairings.insert(request_id, pending.clone());
        });
        self.push_activity(format!("Pairing request from {}", pending.device_name));
        pending
    }

    pub fn generate_or_get_pin(&self) -> String {
        self.with_lock(|d| {
            // Reuse a pending manual PIN entry or generate a stable session PIN derived from qr_pair_token.
            let hex_part: u32 = d
                .config
                .qr_pair_token
                .bytes()
                .take(4)
                .fold(0u32, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u32));
            format!("{:06}", hex_part % 1_000_000)
        })
    }

    pub fn rotate_qr_token(&self) {
        self.update_config(|c| {
            c.qr_pair_token = generate_token()[..24].to_string();
        });
        self.push_activity("Refreshed QR pairing code");
    }

    pub fn qr_pairing_payload(&self) -> String {
        let lan_ip = self.lan_ip();
        let cfg = self.config();
        let short_tok = if cfg.qr_pair_token.len() > 24 {
            &cfg.qr_pair_token[..24]
        } else {
            &cfg.qr_pair_token
        };
        format!("litelink://pair?ip={lan_ip}&port={}&token={short_tok}", cfg.port)
    }

    /// Pair a device immediately using a valid rotatable QR code token.
    pub fn pair_with_qr_token(
        &self,
        candidate_qr_token: &str,
        device_id: String,
        device_name: String,
        model: String,
        platform: String,
    ) -> Option<PairedDevice> {
        let mut paired_out = None;
        self.with_lock(|d| {
            let expected = if d.config.qr_pair_token.len() > 24 {
                &d.config.qr_pair_token[..24]
            } else {
                &d.config.qr_pair_token
            };
            if !constant_time_eq(candidate_qr_token.trim(), expected)
                && !constant_time_eq(candidate_qr_token.trim(), &d.config.qr_pair_token)
            {
                return;
            }
            let token = generate_token();
            let now = unix_now();
            let paired = PairedDevice {
                device_id: device_id.chars().take(64).collect(),
                name: device_name.chars().take(48).collect(),
                model: model.chars().take(48).collect(),
                platform: platform.chars().take(24).collect(),
                token,
                paired_unix: now,
                last_seen_unix: now,
                muted_apps: Vec::new(),
            };
            d.config
                .paired_devices
                .retain(|x| x.device_id != paired.device_id);
            d.config.paired_devices.push(paired.clone());
            let _ = save_config_to(&d.config_path, &d.config);
            paired_out = Some(paired);
        });
        if let Some(ref dev) = paired_out {
            self.push_activity(format!("Paired with {} via QR code", dev.name));
        }
        paired_out
    }

    pub fn approve_pairing(&self, request_id: &str) -> Option<PairedDevice> {
        let mut paired_out = None;
        self.with_lock(|d| {
            let Some(pending) = d.pending_pairings.get_mut(request_id) else {
                return;
            };
            if !matches!(pending.status, PairApprovalState::Pending) {
                return;
            }
            let token = generate_token();
            let now = unix_now();
            pending.status = PairApprovalState::Approved {
                token: token.clone(),
            };
            let paired = PairedDevice {
                device_id: pending.device_id.clone(),
                name: pending.device_name.clone(),
                model: pending.model.clone(),
                platform: pending.platform.clone(),
                token,
                paired_unix: now,
                last_seen_unix: now,
                muted_apps: Vec::new(),
            };
            d.config
                .paired_devices
                .retain(|x| x.device_id != paired.device_id);
            d.config.paired_devices.push(paired.clone());
            let _ = save_config_to(&d.config_path, &d.config);
            paired_out = Some(paired);
        });
        if let Some(ref dev) = paired_out {
            self.push_activity(format!("Paired with {}", dev.name));
        }
        paired_out
    }

    pub fn reject_pairing(&self, request_id: &str) {
        self.with_lock(|d| {
            if let Some(pending) = d.pending_pairings.get_mut(request_id) {
                pending.status = PairApprovalState::Rejected;
            }
        });
        self.push_activity("Pairing request rejected");
    }

    pub fn remove_paired_device(&self, device_id: &str) {
        let removed_name = self.with_lock(|d| {
            let name = d
                .config
                .paired_devices
                .iter()
                .find(|x| x.device_id == device_id)
                .map(|x| x.name.clone());
            d.config.paired_devices.retain(|x| x.device_id != device_id);
            let _ = save_config_to(&d.config_path, &d.config);
            name
        });
        if let Some(name) = removed_name {
            self.broadcast(ServerMessage::Unpaired);
            self.push_activity(format!("Unpaired {name}"));
        }
    }

    pub fn toggle_muted_app(&self, app_name: &str) {
        self.with_lock(|d| {
            for dev in &mut d.config.paired_devices {
                if let Some(pos) = dev.muted_apps.iter().position(|a| a.eq_ignore_ascii_case(app_name)) {
                    dev.muted_apps.remove(pos);
                } else {
                    dev.muted_apps.push(app_name.to_string());
                }
            }
            let _ = save_config_to(&d.config_path, &d.config);
        });
    }

    pub fn is_app_muted(&self, device_id: &str, app_name: &str) -> bool {
        self.with_lock(|d| {
            d.config
                .paired_devices
                .iter()
                .find(|x| x.device_id == device_id)
                .map(|dev| dev.muted_apps.iter().any(|a| a.eq_ignore_ascii_case(app_name)))
                .unwrap_or(false)
        })
    }

    pub fn record_discovered(&self, dev: DiscoveredDevice) {
        self.with_lock(|d| {
            if dev.device_id == d.config.device_id {
                return;
            }
            d.discovered.insert(dev.device_id.clone(), dev);
            // Prune devices unseen for > 25 seconds.
            let now = unix_now();
            d.discovered
                .retain(|_, v| now.saturating_sub(v.last_seen_unix) < 25);
        });
    }

    pub fn set_bluetooth_devices(&self, devices: Vec<BluetoothDeviceInfo>) {
        self.with_lock(|d| {
            d.bluetooth_devices = devices;
        });
    }

    #[allow(dead_code)]
    pub fn bluetooth_devices(&self) -> Vec<BluetoothDeviceInfo> {
        self.with_lock(|d| d.bluetooth_devices.clone())
    }

    pub fn lan_ip(&self) -> String {
        let ip = litelink_core::detect_lan_ip();
        self.with_lock(|d| d.lan_ip = ip.clone());
        ip
    }

    pub fn set_auto_sync_clipboard(&self, enabled: bool) {
        let cfg = self.with_lock(|d| {
            d.config.auto_sync_clipboard = enabled;
            let _ = save_config_to(&d.config_path, &d.config);
            d.config.clone()
        });
        self.broadcast(ServerMessage::Hello {
            device_id: cfg.device_id,
            device_name: cfg.device_name,
            protocol_version: litelink_core::PROTOCOL_VERSION,
            auto_sync_clipboard: cfg.auto_sync_clipboard,
        });
        self.push_activity(if enabled {
            "Clipboard sync enabled"
        } else {
            "Clipboard sync paused"
        });
    }

    pub fn register_client(&self, paired: &PairedDevice, addr: String) -> u64 {
        let conn_id = self.with_lock(|d| {
            let id = d.next_conn_id;
            d.next_conn_id += 1;
            d.clients.insert(
                id,
                ConnectedDevice {
                    conn_id: id,
                    device_id: paired.device_id.clone(),
                    name: paired.name.clone(),
                    model: paired.model.clone(),
                    platform: paired.platform.clone(),
                    addr,
                    connected_unix: unix_now(),
                    telemetry: DeviceTelemetry::default(),
                    media: MediaState::default(),
                },
            );
            id
        });
        self.push_activity(format!("{} connected", paired.name));
        conn_id
    }

    pub fn update_client_info(&self, conn_id: u64, name: String, model: String, platform: String) {
        self.with_lock(|d| {
            let mut dev_id = None;
            if let Some(client) = d.clients.get_mut(&conn_id) {
                if !name.trim().is_empty() {
                    client.name = name.trim().chars().take(48).collect();
                }
                if !model.trim().is_empty() {
                    client.model = model.trim().chars().take(48).collect();
                }
                if !platform.trim().is_empty() {
                    client.platform = platform.trim().chars().take(24).collect();
                }
                dev_id = Some((client.device_id.clone(), client.name.clone(), client.model.clone()));
            }
            if let Some((id, new_name, new_model)) = dev_id {
                if let Some(paired) = d.config.paired_devices.iter_mut().find(|x| x.device_id == id) {
                    paired.name = new_name;
                    paired.model = new_model;
                    paired.last_seen_unix = unix_now();
                    let _ = save_config_to(&d.config_path, &d.config);
                }
            }
        });
    }

    pub fn update_client_telemetry(&self, conn_id: u64, telemetry: DeviceTelemetry) {
        self.with_lock(|d| {
            if let Some(client) = d.clients.get_mut(&conn_id) {
                client.telemetry = telemetry;
            }
        });
    }

    pub fn update_client_media(&self, conn_id: u64, media: MediaState) {
        self.with_lock(|d| {
            if let Some(client) = d.clients.get_mut(&conn_id) {
                client.media = media;
            }
        });
    }

    pub fn unregister_client(&self, conn_id: u64) {
        let name = self.with_lock(|d| d.clients.remove(&conn_id).map(|c| c.name));
        if let Some(n) = name {
            self.push_activity(format!("{n} disconnected"));
        }
    }

    pub fn client_name(&self, conn_id: u64) -> String {
        self.with_lock(|d| {
            d.clients
                .get(&conn_id)
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "Phone".to_string())
        })
    }

    pub fn record_clipboard(&self, text: String, source: String) -> Option<ClipboardEntry> {
        let hash = hash_text(&text);
        self.with_lock(|d| {
            if d.last_clipboard_hash == hash {
                return None;
            }
            d.last_clipboard_hash = hash;
            let entry = ClipboardEntry {
                text,
                source,
                timestamp_unix: unix_now(),
            };
            push_bounded(&mut d.clipboard_history, entry.clone(), MAX_HISTORY_ITEMS);
            Some(entry)
        })
    }

    pub fn is_same_clipboard(&self, text: &str) -> bool {
        let hash = hash_text(text);
        self.with_lock(|d| d.last_clipboard_hash == hash)
    }

    pub fn offer_file(&self, path: PathBuf, auto_send: bool) -> Result<SharedFileInfo> {
        let meta = std::fs::metadata(&path)
            .with_context(|| format!("Cannot read file {}", path.display()))?;
        if !meta.is_file() {
            anyhow::bail!("Selected path is not a regular file");
        }
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("file")
            .to_string();
        let info = SharedFileInfo {
            id: generate_token()[..12].to_string(),
            name: name.clone(),
            size: meta.len(),
            added_unix: unix_now(),
            auto_send,
        };
        self.with_lock(|d| {
            d.offered_files.push(OfferedFileRecord {
                info: info.clone(),
                path,
            });
        });
        self.push_activity(format!(
            "{} \"{}\" ({})",
            if auto_send { "Auto-synced" } else { "Queued" },
            name,
            litelink_core::format_bytes(info.size)
        ));
        self.broadcast(ServerMessage::FileOffered { file: info.clone() });
        Ok(info)
    }

    pub fn remove_offered_file(&self, id: &str) {
        let removed = self.with_lock(|d| {
            let before = d.offered_files.len();
            d.offered_files.retain(|r| r.info.id != id);
            d.offered_files.len() < before
        });
        if removed {
            self.broadcast(ServerMessage::FileRemoved { id: id.to_string() });
        }
    }

    pub fn offered_files_list(&self) -> Vec<SharedFileInfo> {
        self.with_lock(|d| d.offered_files.iter().map(|r| r.info.clone()).collect())
    }

    pub fn lookup_offered_file(&self, id: &str) -> Option<(SharedFileInfo, PathBuf)> {
        self.with_lock(|d| {
            d.offered_files
                .iter()
                .find(|r| r.info.id == id)
                .map(|r| (r.info.clone(), r.path.clone()))
        })
    }

    pub fn record_received_file(&self, info: ReceivedFileInfo) {
        self.push_activity(format!(
            "Received \"{}\" ({})",
            info.name,
            litelink_core::format_bytes(info.size)
        ));
        self.with_lock(|d| {
            push_bounded(&mut d.received_files, info.clone(), MAX_HISTORY_ITEMS);
        });
        self.broadcast(ServerMessage::FileReceived { file: info });
    }

    pub fn record_notification(&self, notif: PhoneNotification) {
        self.with_lock(|d| {
            // Replace if same notification ID already exists.
            d.notifications.retain(|n| n.id != notif.id);
            push_bounded(&mut d.notifications, notif, MAX_HISTORY_ITEMS);
        });
    }

    pub fn dismiss_notification(&self, id: &str, notify_phone: bool) {
        self.with_lock(|d| {
            d.notifications.retain(|n| n.id != id);
        });
        if notify_phone {
            self.broadcast(ServerMessage::DismissNotification { id: id.to_string() });
        }
    }

    pub fn dismiss_all_notifications(&self) {
        let ids: Vec<String> =
            self.with_lock(|d| d.notifications.drain(..).map(|n| n.id).collect());
        for id in ids {
            self.broadcast(ServerMessage::DismissNotification { id });
        }
    }

    pub fn begin_transfer(
        &self,
        file_name: String,
        direction: &'static str,
        total_bytes: Option<u64>,
    ) -> u64 {
        self.with_lock(|d| {
            let id = d.next_transfer_id;
            d.next_transfer_id += 1;
            d.active_transfers.insert(
                id,
                ActiveTransfer {
                    file_name,
                    direction,
                    transferred_bytes: 0,
                    total_bytes,
                },
            );
            id
        })
    }

    pub fn update_transfer(&self, id: u64, transferred_bytes: u64) {
        self.with_lock(|d| {
            if let Some(t) = d.active_transfers.get_mut(&id) {
                t.transferred_bytes = transferred_bytes;
            }
        });
    }

    pub fn finish_transfer(&self, id: u64) {
        self.with_lock(|d| {
            d.active_transfers.remove(&id);
        });
    }
}

fn push_bounded<T>(deque: &mut VecDeque<T>, item: T, max_len: usize) {
    if deque.len() >= max_len {
        deque.pop_back();
    }
    deque.push_front(item);
}

fn default_config_path() -> PathBuf {
    if let Some(proj) = directories::ProjectDirs::from("dev", "litelink", "LiteLink") {
        proj.config_dir().join("config.json")
    } else {
        PathBuf::from(".litelink").join("config.json")
    }
}

fn default_download_dir() -> PathBuf {
    UserDirs::new()
        .and_then(|u| u.download_dir().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("LiteLink")
}

fn save_config_to(path: &Path, cfg: &AppConfig) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(cfg)?;
    std::fs::write(path, json)?;
    Ok(())
}

fn detect_device_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "Windows-PC".to_string())
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
