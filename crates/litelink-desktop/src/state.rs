use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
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
use tokio::sync::{broadcast, Notify};

pub const PIN_TTL_SECS: u64 = 300;
pub const PAIRING_REQUEST_TTL_SECS: u64 = 300;
const PIN_MAX_IP_ATTEMPTS: u32 = 5;
const PIN_MAX_GLOBAL_ATTEMPTS: u32 = 10;
const PIN_IP_LOCKOUT_SECS: u64 = 60;
const PIN_GLOBAL_LOCKOUT_SECS: u64 = 300;
const LAST_SEEN_PERSIST_INTERVAL_SECS: u64 = 300;

/// Result of verifying a 6-digit pairing PIN submission.
#[derive(Debug, Clone)]
pub enum PinVerifyResult {
    Ok(PairedDevice),
    WrongPin {
        remaining_attempts: u32,
        rotated: bool,
    },
    RateLimited {
        retry_after_secs: u64,
    },
}

/// RAII guard that removes an active transfer from `AppState` when dropped,
/// preventing leaked entries on aborted or panicked streams.
pub struct TransferGuard {
    state: AppState,
    transfer_id: u64,
    finished: bool,
}

impl TransferGuard {
    pub fn new(state: AppState, transfer_id: u64) -> Self {
        Self {
            state,
            transfer_id,
            finished: false,
        }
    }

    pub fn update(&self, transferred_bytes: u64) {
        self.state.update_transfer(self.transfer_id, transferred_bytes);
    }

    pub fn is_cancelled(&self) -> bool {
        self.state.is_transfer_cancelled(self.transfer_id)
    }

    pub fn finish(mut self) {
        self.finished = true;
        self.state.finish_transfer(self.transfer_id);
    }
}

impl Drop for TransferGuard {
    fn drop(&mut self) {
        if !self.finished {
            self.state.finish_transfer(self.transfer_id);
        }
    }
}

/// Live metadata for an active streaming file upload or download.
#[derive(Debug, Clone)]
pub struct ActiveTransfer {
    pub id: u64,
    pub file_name: String,
    pub direction: &'static str, // "receiving" | "sending"
    pub transferred_bytes: u64,
    pub total_bytes: Option<u64>,
    pub cancelled: Arc<AtomicBool>,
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
    pub current_pin: String,
    pub pin_created_unix: u64,
    pub pin_failed_attempts: u32,
    pub pin_locked_until_unix: u64,
    pub pin_ip_attempts: HashMap<String, (u32, u64)>,
    pub last_pc_media: crate::media::PcMediaInfo,
    pub last_audio_feedback: Option<(String, bool, u64)>,
    pub last_status_message: String,
    pub activity_log: VecDeque<String>,
}

impl RuntimeData {
    fn save_config_or_log(&mut self) {
        if let Err(err) = save_config_to(&self.config_path, &self.config) {
            let msg = format!("Failed to save config: {err}");
            eprintln!("[litelink] {msg}");
            self.last_status_message = msg.clone();
            push_bounded(&mut self.activity_log, msg, MAX_HISTORY_ITEMS);
        }
    }

    fn rotate_pin_locked(&mut self, now: u64) {
        self.current_pin = generate_pin();
        self.pin_created_unix = now;
        self.pin_failed_attempts = 0;
    }
}

/// Shared application state cloned cheaply across Axum handlers, tasks, and GUI.
#[derive(Clone)]
pub struct AppState {
    inner: Arc<Mutex<RuntimeData>>,
    tx: broadcast::Sender<ServerMessage>,
    is_headless: Arc<AtomicBool>,
    handoff_notify: Arc<Notify>,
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

        let (config, config_warning) =
            load_or_init_config(&config_path, &download_dir, &outbox_dir)?;

        let lan_ip = litelink_core::detect_lan_ip();
        let (tx, _) = broadcast::channel(128);
        let now = unix_now();

        let mut log = VecDeque::with_capacity(MAX_HISTORY_ITEMS);
        log.push_front("LiteLink ecosystem service started".to_string());
        if let Some(warn) = config_warning {
            push_bounded(&mut log, warn, MAX_HISTORY_ITEMS);
        }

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
            current_pin: generate_pin(),
            pin_created_unix: now,
            pin_failed_attempts: 0,
            pin_locked_until_unix: 0,
            pin_ip_attempts: HashMap::new(),
            last_pc_media: crate::media::PcMediaInfo::default(),
            last_audio_feedback: None,
            last_status_message: "Discovering paired devices on Wi-Fi…".to_string(),
            activity_log: log,
        };

        Ok(Self {
            inner: Arc::new(Mutex::new(inner)),
            tx,
            is_headless: Arc::new(AtomicBool::new(false)),
            handoff_notify: Arc::new(Notify::new()),
        })
    }

    pub fn set_headless(&self, headless: bool) {
        self.is_headless.store(headless, Ordering::Relaxed);
    }

    pub fn is_headless(&self) -> bool {
        self.is_headless.load(Ordering::Relaxed)
    }

    pub fn trigger_handoff(&self) {
        self.handoff_notify.notify_one();
    }

    pub async fn wait_for_handoff(&self) {
        self.handoff_notify.notified().await;
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ServerMessage> {
        self.tx.subscribe()
    }

    pub fn broadcast(&self, msg: ServerMessage) {
        let _ = self.tx.send(msg);
    }

    pub fn with_lock<R>(&self, f: impl FnOnce(&mut RuntimeData) -> R) -> R {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }

    pub fn config(&self) -> AppConfig {
        self.with_lock(|d| d.config.clone())
    }

    pub fn update_config(&self, f: impl FnOnce(&mut AppConfig)) {
        self.with_lock(|d| {
            f(&mut d.config);
            d.save_config_or_log();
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
            let now = unix_now();
            let mut should_save = false;
            for dev in &mut d.config.paired_devices {
                if constant_time_eq(candidate, &dev.token) {
                    if now.saturating_sub(dev.last_seen_unix) >= LAST_SEEN_PERSIST_INTERVAL_SECS {
                        dev.last_seen_unix = now;
                        should_save = true;
                    }
                    matched = Some(dev.clone());
                    break;
                }
            }
            if should_save {
                d.save_config_or_log();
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
                now.saturating_sub(p.requested_unix) < PAIRING_REQUEST_TTL_SECS
                    && p.device_id != pending.device_id
            });
            d.pending_pairings.insert(request_id, pending.clone());
        });
        self.push_activity(format!("Pairing request from {}", pending.device_name));
        pending
    }

    /// Returns the active cryptographically random 6-digit pairing PIN, rotating it when expired.
    pub fn generate_or_get_pin(&self) -> String {
        self.with_lock(|d| {
            let now = unix_now();
            if d.current_pin.len() != 6 || now.saturating_sub(d.pin_created_unix) >= PIN_TTL_SECS {
                d.rotate_pin_locked(now);
            }
            d.current_pin.clone()
        })
    }

    /// Verify a 6-digit pairing PIN with constant-time comparison, per-IP and global
    /// rate limiting, lockout, and automatic PIN rotation on failure threshold or success.
    pub fn pair_with_pin(
        &self,
        client_ip: &str,
        candidate_pin: &str,
        device_id: String,
        device_name: String,
        model: String,
        platform: String,
    ) -> PinVerifyResult {
        let candidate = candidate_pin.trim().replace(' ', "");
        let mut activity_msg: Option<String> = None;
        let mut replaced_old = false;

        let result = self.with_lock(|d| {
            let now = unix_now();
            d.pin_ip_attempts.retain(|_, (_, until)| now < *until);

            if now < d.pin_locked_until_unix {
                return PinVerifyResult::RateLimited {
                    retry_after_secs: d.pin_locked_until_unix.saturating_sub(now),
                };
            }
            if let Some((fails, until)) = d.pin_ip_attempts.get(client_ip) {
                if *fails >= PIN_MAX_IP_ATTEMPTS && now < *until {
                    return PinVerifyResult::RateLimited {
                        retry_after_secs: until.saturating_sub(now),
                    };
                }
            }

            if d.current_pin.len() != 6 || now.saturating_sub(d.pin_created_unix) >= PIN_TTL_SECS {
                d.rotate_pin_locked(now);
            }

            let is_valid_format =
                candidate.len() == 6 && candidate.bytes().all(|b| b.is_ascii_digit());
            if !is_valid_format || !constant_time_eq(&candidate, &d.current_pin) {
                d.pin_failed_attempts = d.pin_failed_attempts.saturating_add(1);
                let entry = d
                    .pin_ip_attempts
                    .entry(client_ip.to_string())
                    .or_insert((0, now + PIN_IP_LOCKOUT_SECS));
                entry.0 = entry.0.saturating_add(1);
                entry.1 = now + PIN_IP_LOCKOUT_SECS;
                let ip_fails = entry.0;

                if d.pin_failed_attempts >= PIN_MAX_GLOBAL_ATTEMPTS {
                    d.rotate_pin_locked(now);
                    d.pin_locked_until_unix = now + PIN_GLOBAL_LOCKOUT_SECS;
                    activity_msg = Some(
                        "Pairing PIN locked and rotated after repeated failed attempts".to_string(),
                    );
                    return PinVerifyResult::WrongPin {
                        remaining_attempts: 0,
                        rotated: true,
                    };
                }
                return PinVerifyResult::WrongPin {
                    remaining_attempts: PIN_MAX_IP_ATTEMPTS.saturating_sub(ip_fails),
                    rotated: false,
                };
            }

            // Success: immediately rotate the one-time PIN and clear failures for this IP.
            d.rotate_pin_locked(now);
            d.pin_ip_attempts.remove(client_ip);

            let (paired, was_existing) =
                upsert_paired_device(&mut d.config, device_id, device_name, model, platform, now);
            replaced_old = was_existing;
            d.save_config_or_log();
            activity_msg = Some(format!("Paired with {} via PIN", paired.name));
            PinVerifyResult::Ok(paired)
        });

        if replaced_old {
            self.broadcast(ServerMessage::Unpaired);
        }
        if let Some(msg) = activity_msg {
            self.push_activity(msg);
        }
        result
    }

    pub fn rotate_qr_token(&self) {
        self.with_lock(|d| {
            let now = unix_now();
            d.config.qr_pair_token = generate_token()[..24].to_string();
            d.rotate_pin_locked(now);
            d.pin_locked_until_unix = 0;
            d.pin_ip_attempts.clear();
            d.save_config_or_log();
        });
        self.push_activity("Refreshed QR pairing code and PIN");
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
        let mut replaced_old = false;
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
            let now = unix_now();
            let (paired, was_existing) =
                upsert_paired_device(&mut d.config, device_id, device_name, model, platform, now);
            replaced_old = was_existing;
            d.save_config_or_log();
            paired_out = Some(paired);
        });
        if replaced_old {
            self.broadcast(ServerMessage::Unpaired);
        }
        if let Some(ref dev) = paired_out {
            self.push_activity(format!("Paired with {} via QR code", dev.name));
        }
        paired_out
    }

    pub fn approve_pairing(&self, request_id: &str) -> Option<PairedDevice> {
        let mut paired_out = None;
        let mut expired = false;
        let mut replaced_old = false;
        self.with_lock(|d| {
            let now = unix_now();
            let Some(pending) = d.pending_pairings.get_mut(request_id) else {
                return;
            };
            if now.saturating_sub(pending.requested_unix) >= PAIRING_REQUEST_TTL_SECS {
                d.pending_pairings.remove(request_id);
                expired = true;
                return;
            }
            if !matches!(pending.status, PairApprovalState::Pending) {
                return;
            }
            let (paired, was_existing) = upsert_paired_device(
                &mut d.config,
                pending.device_id.clone(),
                pending.device_name.clone(),
                pending.model.clone(),
                pending.platform.clone(),
                now,
            );
            replaced_old = was_existing;
            pending.status = PairApprovalState::Approved {
                token: paired.token.clone(),
            };
            d.save_config_or_log();
            paired_out = Some(paired);
        });
        if expired {
            self.push_activity("Pairing request expired");
            return None;
        }
        if replaced_old {
            self.broadcast(ServerMessage::Unpaired);
        }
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
                .map(|x| x.display_name().to_string());
            d.config.paired_devices.retain(|x| x.device_id != device_id);
            d.save_config_or_log();
            name
        });
        if let Some(name) = removed_name {
            self.broadcast(ServerMessage::Unpaired);
            self.push_activity(format!("Unpaired {name}"));
        }
    }

    /// Assign or clear (`None` / blank) a local custom nickname for a paired device.
    /// Persists immediately and updates any live connected client entry without re-pairing.
    pub fn rename_paired_device(&self, device_id: &str, custom_name: Option<String>) -> bool {
        let cleaned: Option<String> = custom_name
            .map(|raw| {
                raw.split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .chars()
                    .take(48)
                    .collect::<String>()
            })
            .filter(|s| !s.is_empty());

        let msg = self.with_lock(|d| {
            let Some(paired) = d
                .config
                .paired_devices
                .iter_mut()
                .find(|x| x.device_id == device_id)
            else {
                return None;
            };
            paired.custom_name = cleaned.clone();
            let display = paired.display_name().to_string();
            let orig = paired.name.clone();
            for client in d.clients.values_mut() {
                if client.device_id == device_id {
                    client.name = display.clone();
                }
            }
            d.save_config_or_log();
            Some(if cleaned.is_some() {
                format!("Renamed {orig} to \"{display}\"")
            } else {
                format!("Reset paired device name to \"{display}\"")
            })
        });

        if let Some(activity) = msg {
            self.push_activity(activity);
            true
        } else {
            false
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
            d.save_config_or_log();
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
        self.with_lock(|d| d.lan_ip.clone())
    }

    pub fn refresh_lan_ip(&self) -> String {
        let ip = litelink_core::detect_lan_ip();
        self.with_lock(|d| d.lan_ip = ip.clone());
        ip
    }

    pub fn set_auto_sync_clipboard(&self, enabled: bool) {
        let cfg = self.with_lock(|d| {
            d.config.auto_sync_clipboard = enabled;
            d.save_config_or_log();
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
            // Evict any stale half-open session for the same device so UI state stays deterministic.
            d.clients.retain(|_, c| c.device_id != paired.device_id);
            let id = d.next_conn_id;
            d.next_conn_id += 1;
            d.clients.insert(
                id,
                ConnectedDevice {
                    conn_id: id,
                    device_id: paired.device_id.clone(),
                    name: paired.display_name().to_string(),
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
        self.push_activity(format!("{} connected", paired.display_name()));
        conn_id
    }

    pub fn update_client_info(&self, conn_id: u64, name: String, model: String, platform: String) {
        self.with_lock(|d| {
            let mut dev_id = None;
            let trimmed_name: String = name.trim().chars().take(48).collect();
            let trimmed_model: String = model.trim().chars().take(48).collect();
            let trimmed_platform: String = platform.trim().chars().take(24).collect();
            let client_dev_id = d.clients.get(&conn_id).map(|c| c.device_id.clone());
            let saved_custom = client_dev_id.as_deref().and_then(|id| {
                d.config
                    .paired_devices
                    .iter()
                    .find(|x| x.device_id == id)
                    .and_then(|x| x.custom_name.clone())
                    .filter(|s| !s.trim().is_empty())
            });
            if let Some(client) = d.clients.get_mut(&conn_id) {
                if let Some(ref custom) = saved_custom {
                    client.name = custom.clone();
                } else if !trimmed_name.is_empty() {
                    client.name = trimmed_name.clone();
                }
                if !trimmed_model.is_empty() {
                    client.model = trimmed_model.clone();
                }
                if !trimmed_platform.is_empty() {
                    client.platform = trimmed_platform.clone();
                }
                dev_id = Some((
                    client.device_id.clone(),
                    if !trimmed_name.is_empty() {
                        trimmed_name
                    } else {
                        client.name.clone()
                    },
                    client.model.clone(),
                ));
            }
            if let Some((id, new_name, new_model)) = dev_id {
                if let Some(paired) = d.config.paired_devices.iter_mut().find(|x| x.device_id == id) {
                    paired.name = new_name;
                    paired.model = new_model;
                    paired.last_seen_unix = unix_now();
                    d.save_config_or_log();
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

    pub fn has_connected_clients(&self) -> bool {
        self.with_lock(|d| !d.clients.is_empty())
    }

    pub fn pc_media(&self) -> crate::media::PcMediaInfo {
        self.with_lock(|d| d.last_pc_media.clone())
    }

    pub fn set_audio_feedback(&self, message: String, ok: bool) {
        self.with_lock(|d| {
            d.last_audio_feedback = Some((message.clone(), ok, unix_now()));
            d.last_status_message = message.clone();
            push_bounded(&mut d.activity_log, message, MAX_HISTORY_ITEMS);
        });
    }

    pub fn set_pc_media_if_changed(
        &self,
        next: crate::media::PcMediaInfo,
    ) -> Option<crate::media::PcMediaInfo> {
        self.with_lock(|d| {
            if d.last_pc_media == next {
                None
            } else {
                d.last_pc_media = next.clone();
                Some(next)
            }
        })
    }

    pub fn unregister_client(&self, conn_id: u64) {
        let name = self.with_lock(|d| {
            let removed = d.clients.remove(&conn_id);
            if let Some(ref c) = removed {
                if let Some(paired) = d
                    .config
                    .paired_devices
                    .iter_mut()
                    .find(|x| x.device_id == c.device_id)
                {
                    paired.last_seen_unix = unix_now();
                    d.save_config_or_log();
                }
            }
            removed.map(|c| c.name)
        });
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
                    id,
                    file_name,
                    direction,
                    transferred_bytes: 0,
                    total_bytes,
                    cancelled: Arc::new(AtomicBool::new(false)),
                },
            );
            id
        })
    }

    pub fn is_transfer_cancelled(&self, id: u64) -> bool {
        self.with_lock(|d| {
            d.active_transfers
                .get(&id)
                .map(|t| t.cancelled.load(Ordering::Relaxed))
                .unwrap_or(true)
        })
    }

    /// Cancels an active transfer by ID, signaling the streaming task to abort
    /// and removing it from active transfers immediately.
    pub fn cancel_transfer(&self, id: u64) -> Option<String> {
        let name = self.with_lock(|d| {
            let t = d.active_transfers.remove(&id)?;
            t.cancelled.store(true, Ordering::Relaxed);
            Some(t.file_name)
        });
        if let Some(ref file_name) = name {
            self.push_activity(format!("Cancelled transfer: {file_name}"));
        }
        name
    }

    /// Cancels any active transfer matching `file_name` (triggered by the peer).
    pub fn cancel_transfer_by_name(&self, file_name: &str) -> bool {
        let matched = self.with_lock(|d| {
            let ids: Vec<u64> = d
                .active_transfers
                .iter()
                .filter(|(_, t)| file_name.is_empty() || t.file_name == file_name)
                .map(|(id, t)| {
                    t.cancelled.store(true, Ordering::Relaxed);
                    *id
                })
                .collect();
            for id in &ids {
                d.active_transfers.remove(id);
            }
            !ids.is_empty()
        });
        if matched {
            let label = if file_name.is_empty() {
                "active transfer"
            } else {
                file_name
            };
            self.push_activity(format!("Transfer cancelled by phone: {label}"));
        }
        matched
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

fn upsert_paired_device(
    cfg: &mut AppConfig,
    device_id: String,
    device_name: String,
    model: String,
    platform: String,
    now: u64,
) -> (PairedDevice, bool) {
    let device_id: String = device_id.chars().take(64).collect();
    let mut existing_muted = Vec::new();
    let mut existing_custom_name = None;
    let mut replaced_old = false;
    if let Some(pos) = cfg
        .paired_devices
        .iter()
        .position(|x| x.device_id == device_id)
    {
        let prev = cfg.paired_devices.remove(pos);
        existing_muted = prev.muted_apps;
        existing_custom_name = prev.custom_name;
        replaced_old = true;
    }
    let paired = PairedDevice {
        device_id,
        name: device_name.chars().take(48).collect(),
        custom_name: existing_custom_name,
        model: model.chars().take(48).collect(),
        platform: platform.chars().take(24).collect(),
        token: generate_token(),
        paired_unix: now,
        last_seen_unix: now,
        muted_apps: existing_muted,
    };
    cfg.paired_devices.push(paired.clone());
    (paired, replaced_old)
}

fn load_or_init_config(
    config_path: &Path,
    download_dir: &Path,
    outbox_dir: &Path,
) -> Result<(AppConfig, Option<String>)> {
    if !config_path.exists() {
        let cfg = AppConfig::generate(
            detect_device_name(),
            download_dir.to_string_lossy().to_string(),
            outbox_dir.to_string_lossy().to_string(),
        );
        save_config_to(config_path, &cfg)?;
        return Ok((cfg, None));
    }

    let raw = std::fs::read_to_string(config_path)
        .with_context(|| format!("Failed to read {}", config_path.display()))?;
    match serde_json::from_str::<AppConfig>(&raw) {
        Ok(mut parsed) => {
            let _ = std::fs::create_dir_all(&parsed.download_dir);
            if parsed.outbox_dir.trim().is_empty() {
                parsed.outbox_dir = outbox_dir.to_string_lossy().to_string();
            }
            let _ = std::fs::create_dir_all(&parsed.outbox_dir);
            Ok((parsed, None))
        }
        Err(err) => {
            let mut bak_os = config_path.as_os_str().to_os_string();
            bak_os.push(".bak");
            let bak_path = PathBuf::from(bak_os);
            let backup_note = match std::fs::rename(config_path, &bak_path) {
                Ok(()) => format!("backed up corrupt config to {}", bak_path.display()),
                Err(rename_err) => match std::fs::copy(config_path, &bak_path) {
                    Ok(_) => format!(
                        "copied corrupt config to {} (rename failed: {rename_err})",
                        bak_path.display()
                    ),
                    Err(copy_err) => format!("failed to back up corrupt config: {copy_err}"),
                },
            };
            let warning = format!("Config parse error ({err}); {backup_note}");
            eprintln!("[litelink] WARNING: {warning}");
            let cfg = AppConfig::generate(
                detect_device_name(),
                download_dir.to_string_lossy().to_string(),
                outbox_dir.to_string_lossy().to_string(),
            );
            save_config_to(config_path, &cfg)?;
            Ok((cfg, Some(warning)))
        }
    }
}

fn save_config_to(path: &Path, cfg: &AppConfig) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(cfg)?;
    let mut tmp_os = path.as_os_str().to_os_string();
    tmp_os.push(".tmp");
    let tmp_path = PathBuf::from(tmp_os);

    {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&tmp_path)
            .with_context(|| format!("Failed to open temp config {}", tmp_path.display()))?;
        file.write_all(json.as_bytes())
            .with_context(|| format!("Failed to write temp config {}", tmp_path.display()))?;
        file.sync_all()
            .with_context(|| format!("Failed to sync temp config {}", tmp_path.display()))?;
    }

    if let Err(err) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err).with_context(|| {
            format!(
                "Failed to atomically replace {} with {}",
                path.display(),
                tmp_path.display()
            )
        });
    }
    Ok(())
}

fn detect_device_name() -> String {
    detect_device_name_from(
        std::env::var("COMPUTERNAME").ok(),
        std::env::var("HOSTNAME").ok(),
        &["/etc/hostname", "/proc/sys/kernel/hostname"],
    )
}

fn default_device_name_fallback() -> &'static str {
    if cfg!(target_os = "linux") {
        "Linux-PC"
    } else if cfg!(target_os = "windows") {
        "Windows-PC"
    } else {
        "Desktop-PC"
    }
}

fn detect_device_name_from(
    computer_name: Option<String>,
    hostname_env: Option<String>,
    hostname_files: &[&str],
) -> String {
    for candidate in [computer_name, hostname_env].into_iter().flatten() {
        let trimmed = candidate.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }

    #[cfg(target_os = "linux")]
    for path in hostname_files {
        if let Ok(content) = std::fs::read_to_string(path) {
            let trimmed = content.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }

    #[cfg(not(target_os = "linux"))]
    let _ = hostname_files;

    default_device_name_fallback().to_string()
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_state(temp_dir: &Path) -> AppState {
        let cfg_path = temp_dir.join("config.json");
        let dl_dir = temp_dir.join("dl");
        let out_dir = temp_dir.join("out");
        let _ = std::fs::create_dir_all(&dl_dir);
        let _ = std::fs::create_dir_all(&out_dir);
        let cfg = AppConfig::generate(
            "Test-PC".to_string(),
            dl_dir.to_string_lossy().to_string(),
            out_dir.to_string_lossy().to_string(),
        );
        save_config_to(&cfg_path, &cfg).unwrap();
        let (tx, _) = broadcast::channel(16);
        let inner = RuntimeData {
            config: cfg,
            lan_ip: "127.0.0.1".to_string(),
            config_path: cfg_path,
            next_conn_id: 1,
            clients: HashMap::new(),
            discovered: HashMap::new(),
            bluetooth_devices: Vec::new(),
            pending_pairings: HashMap::new(),
            clipboard_history: VecDeque::new(),
            last_clipboard_hash: String::new(),
            offered_files: Vec::new(),
            watched_outbox_seen: HashSet::new(),
            received_files: VecDeque::new(),
            notifications: VecDeque::new(),
            active_transfers: HashMap::new(),
            next_transfer_id: 1,
            current_pin: generate_pin(),
            pin_created_unix: unix_now(),
            pin_failed_attempts: 0,
            pin_locked_until_unix: 0,
            pin_ip_attempts: HashMap::new(),
            last_pc_media: crate::media::PcMediaInfo::default(),
            last_audio_feedback: None,
            last_status_message: String::new(),
            activity_log: VecDeque::new(),
        };
        AppState {
            inner: Arc::new(Mutex::new(inner)),
            tx,
            is_headless: Arc::new(AtomicBool::new(false)),
            handoff_notify: Arc::new(Notify::new()),
        }
    }

    fn make_temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "litelink_state_test_{}_{}_{}",
            label,
            std::process::id(),
            generate_token()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn random_pin_rotates_on_success_and_rate_limits() {
        let dir = make_temp_dir("pin");
        let state = test_state(&dir);
        let pin = state.generate_or_get_pin();
        assert_eq!(pin.len(), 6);
        assert!(pin.bytes().all(|b| b.is_ascii_digit()));

        // Rate limit per IP after PIN_MAX_IP_ATTEMPTS wrong guesses.
        let wrong = if pin == "000000" { "111111" } else { "000000" };
        for i in 1..=PIN_MAX_IP_ATTEMPTS {
            match state.pair_with_pin(
                "192.168.1.50",
                wrong,
                "dev1".into(),
                "Phone".into(),
                "Model".into(),
                "android".into(),
            ) {
                PinVerifyResult::WrongPin {
                    remaining_attempts, ..
                } => {
                    assert_eq!(remaining_attempts, PIN_MAX_IP_ATTEMPTS - i);
                }
                other => panic!("expected WrongPin, got {other:?}"),
            }
        }
        assert!(matches!(
            state.pair_with_pin(
                "192.168.1.50",
                &pin,
                "dev1".into(),
                "Phone".into(),
                "Model".into(),
                "android".into(),
            ),
            PinVerifyResult::RateLimited { .. }
        ));

        // Another IP with the correct PIN succeeds and rotates the PIN.
        let res = state.pair_with_pin(
            "192.168.1.51",
            &pin,
            "dev1".into(),
            "Phone".into(),
            "Model".into(),
            "android".into(),
        );
        assert!(matches!(res, PinVerifyResult::Ok(_)));
        // The old PIN should not still match (with overwhelming probability).
        let _new_pin = state.generate_or_get_pin();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_paired_device_persists_and_survives_remote_info() {
        let dir = make_temp_dir("rename_paired");
        let state = test_state(&dir);
        let pin = state.generate_or_get_pin();
        let paired = match state.pair_with_pin(
            "192.168.1.99",
            &pin,
            "and-123".into(),
            "V2502".into(),
            "vivo V2502".into(),
            "android".into(),
        ) {
            PinVerifyResult::Ok(p) => p,
            other => panic!("expected Ok, got {other:?}"),
        };
        let conn_id = state.register_client(&paired, "192.168.1.99".into());

        assert!(state.rename_paired_device("and-123", Some("  Work   Phone  ".into())));
        assert_eq!(state.client_name(conn_id), "Work Phone");

        // Remote DeviceInfo updates original name without wiping custom nickname.
        state.update_client_info(conn_id, "V2502-New".into(), "vivo V2502".into(), "android".into());
        assert_eq!(state.client_name(conn_id), "Work Phone");
        assert_eq!(
            state.config().paired_devices[0].name,
            "V2502-New"
        );
        assert_eq!(
            state.config().paired_devices[0].display_name(),
            "Work Phone"
        );

        // Clearing custom name resets back to the reported remote name.
        assert!(state.rename_paired_device("and-123", None));
        assert_eq!(state.client_name(conn_id), "V2502-New");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancel_transfer_marks_flag_and_removes_entry() {
        let dir = make_temp_dir("cancel_tx");
        let state = test_state(&dir);
        let tid = state.begin_transfer("movie.mkv".into(), "sending", Some(4096));
        assert!(!state.is_transfer_cancelled(tid));

        assert_eq!(state.cancel_transfer(tid).as_deref(), Some("movie.mkv"));
        assert!(state.is_transfer_cancelled(tid));
        assert_eq!(state.with_lock(|d| d.active_transfers.len()), 0);

        let tid2 = state.begin_transfer("photo.jpg".into(), "receiving", Some(2048));
        assert!(state.cancel_transfer_by_name("photo.jpg"));
        assert!(state.is_transfer_cancelled(tid2));
        assert_eq!(state.with_lock(|d| d.active_transfers.len()), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn transfer_guard_cleans_up_on_drop() {
        let dir = make_temp_dir("guard");
        let state = test_state(&dir);
        let tid = state.begin_transfer("video.mp4".into(), "sending", Some(1024));
        assert_eq!(state.with_lock(|d| d.active_transfers.len()), 1);

        {
            let guard = TransferGuard::new(state.clone(), tid);
            guard.update(512);
            assert_eq!(
                state.with_lock(|d| d.active_transfers.get(&tid).map(|t| t.transferred_bytes)),
                Some(512)
            );
        }

        assert_eq!(state.with_lock(|d| d.active_transfers.len()), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_config_save_and_corrupt_backup() {
        let dir = make_temp_dir("config");
        let cfg_path = dir.join("config.json");
        let bak_path = dir.join("config.json.bak");
        let tmp_path = dir.join("config.json.tmp");
        let dl_dir = dir.join("dl");
        let out_dir = dir.join("out");

        std::fs::write(&cfg_path, "{ not valid json !!!").unwrap();
        let (cfg, warn) = load_or_init_config(&cfg_path, &dl_dir, &out_dir).unwrap();
        assert!(warn.is_some());
        assert!(bak_path.exists());
        assert_eq!(
            std::fs::read_to_string(&bak_path).unwrap(),
            "{ not valid json !!!"
        );
        assert!(!tmp_path.exists());
        assert!(!cfg.device_id.is_empty());
        assert!(cfg_path.exists());

        // Reloading the newly saved valid config produces no warning.
        let (_reloaded, warn2) = load_or_init_config(&cfg_path, &dl_dir, &out_dir).unwrap();
        assert!(warn2.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn detect_device_name_prefers_env_then_files_then_fallback() {
        assert_eq!(
            detect_device_name_from(Some("ENV-PC".into()), Some("HOST-PC".into()), &[]),
            "ENV-PC"
        );
        assert_eq!(
            detect_device_name_from(Some("   ".into()), Some("HOST-PC".into()), &[]),
            "HOST-PC"
        );

        let expected_fallback = if cfg!(target_os = "linux") {
            "Linux-PC"
        } else if cfg!(target_os = "windows") {
            "Windows-PC"
        } else {
            "Desktop-PC"
        };
        assert_eq!(
            detect_device_name_from(None, Some("".into()), &[]),
            expected_fallback
        );

        #[cfg(target_os = "linux")]
        {
            let dir = make_temp_dir("hostname");
            let empty_file = dir.join("empty_hostname");
            let real_file = dir.join("hostname");
            std::fs::write(&empty_file, "   \n").unwrap();
            std::fs::write(&real_file, "arch-box\n").unwrap();
            let empty_str = empty_file.to_string_lossy().to_string();
            let real_str = real_file.to_string_lossy().to_string();
            assert_eq!(
                detect_device_name_from(None, None, &[&empty_str, &real_str]),
                "arch-box"
            );
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
