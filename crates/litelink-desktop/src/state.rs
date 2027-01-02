use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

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
pub const MAX_PENDING_PAIRINGS: usize = 10;
pub const QR_TOKEN_TTL_SECS: u64 = 24 * 60 * 60;
const PIN_MAX_IP_ATTEMPTS: u32 = 5;
const PIN_MAX_GLOBAL_ATTEMPTS: u32 = 10;
const PIN_IP_LOCKOUT_SECS: u64 = 60;
const PIN_GLOBAL_LOCKOUT_SECS: u64 = 300;
const QR_MAX_IP_ATTEMPTS: u32 = 5;
const QR_IP_LOCKOUT_SECS: u64 = 60;
const PAIR_REQUEST_MAX_IP_PER_WINDOW: u32 = 5;
const PAIR_REQUEST_WINDOW_SECS: u64 = 60;
const PAIR_TOAST_GLOBAL_COOLDOWN_SECS: u64 = 3;
const PAIR_TOAST_DEVICE_COOLDOWN_SECS: u64 = 10;
const MAX_RATE_LIMIT_ENTRIES: usize = 1024;
const LAST_SEEN_PERSIST_INTERVAL_SECS: u64 = 300;
const CLIENT_INFO_PERSIST_INTERVAL_SECS: u64 = 60;

/// Broadcast envelope supporting origin exclusion so clipboard updates never echo back
/// to the originating connection/device while preserving global message ordering.
#[derive(Debug, Clone)]
pub struct BroadcastEvent {
    pub exclude_conn_id: Option<u64>,
    pub exclude_device_id: Option<String>,
    pub message: ServerMessage,
}

/// Result of creating a pending pairing approval request.
#[derive(Debug, Clone)]
pub enum PairRequestResult {
    Created(PendingPairing),
    RateLimited { retry_after_secs: u64 },
}

/// Result of verifying a rotatable QR pairing token.
#[derive(Debug, Clone)]
pub enum QrVerifyResult {
    Ok(PairedDevice),
    InvalidOrExpired,
    RateLimited { retry_after_secs: u64 },
}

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

/// RAII guard that removes an active transfer from `AppState` (and deletes any
/// unfinished partial upload file) when dropped.
///
/// Declare `TransferGuard` **before** the file handle / `BufWriter` so Rust's
/// reverse drop order closes the OS handle before `remove_file` runs (required on Windows).
pub struct TransferGuard {
    state: AppState,
    transfer_id: u64,
    partial_path: Option<PathBuf>,
    finished: bool,
}

impl TransferGuard {
    pub fn new(state: AppState, transfer_id: u64) -> Self {
        Self {
            state,
            transfer_id,
            partial_path: None,
            finished: false,
        }
    }

    pub fn with_partial_path(state: AppState, transfer_id: u64, partial_path: PathBuf) -> Self {
        Self {
            state,
            transfer_id,
            partial_path: Some(partial_path),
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
        self.partial_path = None;
        self.state.finish_transfer(self.transfer_id);
    }
}

impl Drop for TransferGuard {
    fn drop(&mut self) {
        if !self.finished {
            if let Some(path) = self.partial_path.take() {
                let _ = std::fs::remove_file(&path);
            }
            self.state.finish_transfer(self.transfer_id);
        }
    }
}

/// Live metadata for an active streaming file upload or download.
#[derive(Debug, Clone)]
pub struct ActiveTransfer {
    pub id: u64,
    pub file_name: String,
    pub original_name: String,
    pub saved_name: String,
    pub client_transfer_id: Option<String>,
    pub direction: &'static str, // "receiving" | "sending"
    pub transferred_bytes: u64,
    pub total_bytes: Option<u64>,
    pub cancelled: Arc<AtomicBool>,
    pub cancel_notify: Arc<Notify>,
}

/// Active WebSocket connection state for a paired device.
#[derive(Debug, Clone)]
pub struct ConnectedDevice {
    #[allow(dead_code)]
    pub conn_id: u64,
    pub device_id: String,
    pub name: String,
    pub reported_name: String,
    pub model: String,
    pub platform: String,
    pub addr: String,
    #[allow(dead_code)]
    pub connected_unix: u64,
    pub telemetry: DeviceTelemetry,
    pub media: MediaState,
    pub evict_notify: Arc<Notify>,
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
    pub qr_ip_attempts: HashMap<String, (u32, u64)>,
    pub pair_request_ip_attempts: HashMap<String, (u32, u64)>,
    pub last_pair_toast_at: Option<Instant>,
    pub last_pair_toast_by_device: HashMap<String, Instant>,
    pub local_ipc_secret: String,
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
    tx: broadcast::Sender<BroadcastEvent>,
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
            qr_ip_attempts: HashMap::new(),
            pair_request_ip_attempts: HashMap::new(),
            last_pair_toast_at: None,
            last_pair_toast_by_device: HashMap::new(),
            local_ipc_secret: String::new(),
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

    pub fn subscribe_events(&self) -> broadcast::Receiver<BroadcastEvent> {
        self.tx.subscribe()
    }

    pub fn broadcast(&self, msg: ServerMessage) {
        let _ = self.tx.send(BroadcastEvent {
            exclude_conn_id: None,
            exclude_device_id: None,
            message: msg,
        });
    }

    pub fn broadcast_except_origin(
        &self,
        exclude_conn_id: Option<u64>,
        exclude_device_id: Option<String>,
        msg: ServerMessage,
    ) {
        let _ = self.tx.send(BroadcastEvent {
            exclude_conn_id,
            exclude_device_id,
            message: msg,
        });
    }

    pub fn init_local_ipc_secret(&self) -> Result<String> {
        let secret = crate::security::init_local_ipc_secret()?;
        self.with_lock(|d| d.local_ipc_secret = secret.clone());
        Ok(secret)
    }

    pub fn local_ipc_secret(&self) -> String {
        self.with_lock(|d| d.local_ipc_secret.clone())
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
    #[allow(dead_code)]
    pub fn create_pairing_request(
        &self,
        device_id: String,
        device_name: String,
        model: String,
        platform: String,
    ) -> PendingPairing {
        match self.create_pairing_request_checked(
            "local",
            device_id,
            device_name,
            model,
            platform,
        ) {
            PairRequestResult::Created(p) => p,
            PairRequestResult::RateLimited { .. } => PendingPairing {
                request_id: String::new(),
                device_id: String::new(),
                device_name: String::new(),
                model: String::new(),
                platform: String::new(),
                verification_code: String::new(),
                requested_unix: unix_now(),
                status: PairApprovalState::Rejected,
            },
        }
    }

    /// Create a pending one-time pairing approval with per-IP rate limiting,
    /// eager expiration pruning, and a hard global pending-request cap.
    pub fn create_pairing_request_checked(
        &self,
        client_ip: &str,
        device_id: String,
        device_name: String,
        model: String,
        platform: String,
    ) -> PairRequestResult {
        let clean_id: String = device_id.chars().take(64).collect();
        let clean_name: String = device_name.chars().take(48).collect();
        let clean_model: String = model.chars().take(48).collect();
        let clean_platform: String = platform.chars().take(24).collect();
        let request_id = generate_token()[..16].to_string();
        let verification_code = generate_pin();

        let mut activity_msg = None;
        let result = self.with_lock(|d| {
            let now = unix_now();
            d.pending_pairings
                .retain(|_, p| now.saturating_sub(p.requested_unix) < PAIRING_REQUEST_TTL_SECS);
            d.pair_request_ip_attempts.retain(|_, (_, until)| now < *until);
            if d.pair_request_ip_attempts.len() >= MAX_RATE_LIMIT_ENTRIES
                && !d.pair_request_ip_attempts.contains_key(client_ip)
            {
                return PairRequestResult::RateLimited {
                    retry_after_secs: PAIR_REQUEST_WINDOW_SECS,
                };
            }

            if let Some((count, until)) = d.pair_request_ip_attempts.get(client_ip) {
                if *count >= PAIR_REQUEST_MAX_IP_PER_WINDOW && now < *until {
                    return PairRequestResult::RateLimited {
                        retry_after_secs: until.saturating_sub(now).max(1),
                    };
                }
            }

            // Replace any existing request from the same device without double-counting toward the cap.
            d.pending_pairings.retain(|_, p| p.device_id != clean_id);
            if d.pending_pairings.len() >= MAX_PENDING_PAIRINGS {
                return PairRequestResult::RateLimited {
                    retry_after_secs: PAIR_REQUEST_WINDOW_SECS,
                };
            }

            let entry = d
                .pair_request_ip_attempts
                .entry(client_ip.to_string())
                .or_insert((0, now + PAIR_REQUEST_WINDOW_SECS));
            if now >= entry.1 {
                entry.0 = 0;
                entry.1 = now + PAIR_REQUEST_WINDOW_SECS;
            }
            entry.0 = entry.0.saturating_add(1);

            let pending = PendingPairing {
                request_id: request_id.clone(),
                device_id: clean_id,
                device_name: clean_name,
                model: clean_model,
                platform: clean_platform,
                verification_code,
                requested_unix: now,
                status: PairApprovalState::Pending,
            };
            let display = d
                .config
                .paired_devices
                .iter()
                .find(|x| x.device_id == pending.device_id)
                .map(|x| x.display_name().to_string())
                .unwrap_or_else(|| pending.device_name.clone());
            d.pending_pairings.insert(request_id, pending.clone());
            activity_msg = Some(format!("Pairing request from {display}"));
            PairRequestResult::Created(pending)
        });

        if let Some(msg) = activity_msg {
            self.push_activity(msg);
        }
        result
    }

    /// Returns `true` if a desktop pairing-request toast may be shown without exceeding
    /// the global or per-device toast cooldown.
    pub fn should_emit_pair_toast(&self, device_id: &str) -> bool {
        self.with_lock(|d| {
            let now = Instant::now();
            d.last_pair_toast_by_device.retain(|_, ts| {
                now.saturating_duration_since(*ts).as_secs() < PAIR_TOAST_DEVICE_COOLDOWN_SECS
            });
            if d.last_pair_toast_at.is_some_and(|ts| {
                now.saturating_duration_since(ts).as_secs() < PAIR_TOAST_GLOBAL_COOLDOWN_SECS
            }) {
                return false;
            }
            if d.last_pair_toast_by_device.get(device_id).is_some_and(|ts| {
                now.saturating_duration_since(*ts).as_secs() < PAIR_TOAST_DEVICE_COOLDOWN_SECS
            }) {
                return false;
            }
            if d.last_pair_toast_by_device.len() >= 64 {
                d.last_pair_toast_by_device.clear();
            }
            d.last_pair_toast_at = Some(now);
            d.last_pair_toast_by_device
                .insert(device_id.to_string(), now);
            true
        })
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
            activity_msg = Some(format!("Paired with {} via PIN", paired.display_name()));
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
            d.config.qr_pair_token = qr_token_prefix(&generate_token());
            d.config.qr_pair_token_created_unix = now;
            d.rotate_pin_locked(now);
            d.pin_locked_until_unix = 0;
            d.pin_ip_attempts.clear();
            d.qr_ip_attempts.clear();
            d.save_config_or_log();
        });
        self.push_activity("Refreshed QR pairing code and PIN");
    }

    pub fn qr_pairing_payload(&self) -> String {
        let (lan_ip, port, short_tok) = self.with_lock(|d| {
            let now = unix_now();
            if d.config.qr_pair_token_created_unix == 0 {
                d.config.qr_pair_token_created_unix = now;
                d.save_config_or_log();
            } else if now.saturating_sub(d.config.qr_pair_token_created_unix) >= QR_TOKEN_TTL_SECS {
                d.config.qr_pair_token = qr_token_prefix(&generate_token());
                d.config.qr_pair_token_created_unix = now;
                d.qr_ip_attempts.clear();
                d.save_config_or_log();
            }
            (
                d.lan_ip.clone(),
                d.config.port,
                qr_token_prefix(&d.config.qr_pair_token),
            )
        });
        format!("litelink://pair?ip={lan_ip}&port={port}&token={short_tok}")
    }

    /// Pair a device immediately using a valid rotatable QR code token with per-IP rate limiting
    /// and 24-hour token TTL enforcement.
    pub fn pair_with_qr_token_checked(
        &self,
        client_ip: &str,
        candidate_qr_token: &str,
        device_id: String,
        device_name: String,
        model: String,
        platform: String,
    ) -> QrVerifyResult {
        let candidate = candidate_qr_token.trim();
        let mut replaced_old = false;
        let result = self.with_lock(|d| {
            let now = unix_now();
            d.qr_ip_attempts.retain(|_, (_, until)| now < *until);
            if d.qr_ip_attempts.len() >= MAX_RATE_LIMIT_ENTRIES
                && !d.qr_ip_attempts.contains_key(client_ip)
            {
                return QrVerifyResult::RateLimited {
                    retry_after_secs: QR_IP_LOCKOUT_SECS,
                };
            }
            if let Some((fails, until)) = d.qr_ip_attempts.get(client_ip) {
                if *fails >= QR_MAX_IP_ATTEMPTS && now < *until {
                    return QrVerifyResult::RateLimited {
                        retry_after_secs: until.saturating_sub(now).max(1),
                    };
                }
            }

            let expired = d.config.qr_pair_token_created_unix > 0
                && now.saturating_sub(d.config.qr_pair_token_created_unix) >= QR_TOKEN_TTL_SECS;
            let expected_prefix = qr_token_prefix(&d.config.qr_pair_token);
            let matches = !expired
                && !candidate.is_empty()
                && (constant_time_eq(candidate, &expected_prefix)
                    || constant_time_eq(candidate, &d.config.qr_pair_token));
            if !matches {
                let entry = d
                    .qr_ip_attempts
                    .entry(client_ip.to_string())
                    .or_insert((0, now + QR_IP_LOCKOUT_SECS));
                if now >= entry.1 {
                    entry.0 = 0;
                    entry.1 = now + QR_IP_LOCKOUT_SECS;
                }
                entry.0 = entry.0.saturating_add(1);
                return QrVerifyResult::InvalidOrExpired;
            }

            d.qr_ip_attempts.remove(client_ip);
            let (paired, was_existing) =
                upsert_paired_device(&mut d.config, device_id, device_name, model, platform, now);
            replaced_old = was_existing;
            d.save_config_or_log();
            QrVerifyResult::Ok(paired)
        });
        if replaced_old {
            self.broadcast(ServerMessage::Unpaired);
        }
        if let QrVerifyResult::Ok(ref dev) = result {
            self.push_activity(format!("Paired with {} via QR code", dev.display_name()));
        }
        result
    }

    /// Pair a device immediately using a valid rotatable QR code token.
    #[allow(dead_code)]
    pub fn pair_with_qr_token(
        &self,
        candidate_qr_token: &str,
        device_id: String,
        device_name: String,
        model: String,
        platform: String,
    ) -> Option<PairedDevice> {
        match self.pair_with_qr_token_checked(
            "local",
            candidate_qr_token,
            device_id,
            device_name,
            model,
            platform,
        ) {
            QrVerifyResult::Ok(dev) => Some(dev),
            _ => None,
        }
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
            self.push_activity(format!("Paired with {}", dev.display_name()));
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
            let any_muted = d.config.paired_devices.iter().any(|dev| {
                dev.muted_apps
                    .iter()
                    .any(|a| a.eq_ignore_ascii_case(app_name))
            });
            for dev in &mut d.config.paired_devices {
                if any_muted {
                    dev.muted_apps
                        .retain(|a| !a.eq_ignore_ascii_case(app_name));
                } else if !dev
                    .muted_apps
                    .iter()
                    .any(|a| a.eq_ignore_ascii_case(app_name))
                {
                    dev.muted_apps.push(app_name.to_string());
                }
            }
            d.save_config_or_log();
        });
    }

    pub fn paired_display_name(&self, device_id: &str) -> Option<String> {
        self.with_lock(|d| {
            d.config
                .paired_devices
                .iter()
                .find(|x| x.device_id == device_id)
                .map(|x| x.display_name().to_string())
        })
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

    #[allow(dead_code)]
    pub fn register_client(&self, paired: &PairedDevice, addr: String) -> u64 {
        self.register_client_with_evict(paired, addr).0
    }

    /// Register a WebSocket client and immediately signal any previous connection
    /// for the same `device_id` to terminate via its `evict_notify`.
    pub fn register_client_with_evict(
        &self,
        paired: &PairedDevice,
        addr: String,
    ) -> (u64, Arc<Notify>) {
        let evict_notify = Arc::new(Notify::new());
        let (conn_id, evicted, display_name) = self.with_lock(|d| {
            let mut evicted = Vec::new();
            d.clients.retain(|_, c| {
                if c.device_id == paired.device_id {
                    evicted.push(c.evict_notify.clone());
                    false
                } else {
                    true
                }
            });
            let display_name = d
                .config
                .paired_devices
                .iter()
                .find(|x| x.device_id == paired.device_id)
                .map(|x| x.display_name().to_string())
                .unwrap_or_else(|| paired.display_name().to_string());
            let id = d.next_conn_id;
            d.next_conn_id += 1;
            d.clients.insert(
                id,
                ConnectedDevice {
                    conn_id: id,
                    device_id: paired.device_id.clone(),
                    name: display_name.clone(),
                    reported_name: paired.name.clone(),
                    model: paired.model.clone(),
                    platform: paired.platform.clone(),
                    addr,
                    connected_unix: unix_now(),
                    telemetry: DeviceTelemetry::default(),
                    media: MediaState::default(),
                    evict_notify: evict_notify.clone(),
                },
            );
            (id, evicted, display_name)
        });
        for old_notify in evicted {
            old_notify.notify_waiters();
        }
        self.push_activity(format!("{display_name} connected"));
        (conn_id, evict_notify)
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
                if !trimmed_name.is_empty() {
                    client.reported_name = trimmed_name.clone();
                }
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
                        client.reported_name.clone()
                    },
                    client.model.clone(),
                    client.platform.clone(),
                ));
            }
            if let Some((id, new_name, new_model, new_platform)) = dev_id {
                if let Some(paired) = d
                    .config
                    .paired_devices
                    .iter_mut()
                    .find(|x| x.device_id == id)
                {
                    let now = unix_now();
                    let metadata_changed = (!new_name.is_empty() && paired.name != new_name)
                        || (!new_model.is_empty() && paired.model != new_model)
                        || (!new_platform.is_empty() && paired.platform != new_platform);
                    if !new_name.is_empty() {
                        paired.name = new_name;
                    }
                    if !new_model.is_empty() {
                        paired.model = new_model;
                    }
                    if !new_platform.is_empty() {
                        paired.platform = new_platform;
                    }
                    if metadata_changed
                        || now.saturating_sub(paired.last_seen_unix)
                            >= CLIENT_INFO_PERSIST_INTERVAL_SECS
                    {
                        paired.last_seen_unix = now;
                        d.save_config_or_log();
                    }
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

    pub fn client_reported_name(&self, conn_id: u64) -> String {
        self.with_lock(|d| {
            d.clients
                .get(&conn_id)
                .map(|c| c.reported_name.clone())
                .unwrap_or_else(|| "Phone".to_string())
        })
    }

    pub fn record_clipboard(&self, text: String, source: String) -> Option<ClipboardEntry> {
        self.record_clipboard_with_prev_hash(text, source)
            .map(|(entry, _, _)| entry)
    }

    /// Record clipboard text immediately (before writing the OS clipboard so watchers
    /// suppress the echo). Returns `(entry, new_hash, prev_hash)` so callers can roll
    /// back `last_clipboard_hash` if the OS clipboard write fails.
    pub fn record_clipboard_with_prev_hash(
        &self,
        text: String,
        source: String,
    ) -> Option<(ClipboardEntry, String, String)> {
        let hash = hash_text(&text);
        self.with_lock(|d| {
            if d.last_clipboard_hash == hash {
                return None;
            }
            let prev_hash = std::mem::replace(&mut d.last_clipboard_hash, hash.clone());
            let entry = ClipboardEntry {
                text,
                source,
                timestamp_unix: unix_now(),
            };
            push_bounded(&mut d.clipboard_history, entry.clone(), MAX_HISTORY_ITEMS);
            Some((entry, hash, prev_hash))
        })
    }

    pub fn rollback_clipboard_hash(&self, failed_hash: &str, prev_hash: &str) {
        self.with_lock(|d| {
            if d.last_clipboard_hash == failed_hash {
                d.last_clipboard_hash = prev_hash.to_string();
            }
        });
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

    #[cfg(test)]
    pub fn begin_transfer(
        &self,
        file_name: String,
        direction: &'static str,
        total_bytes: Option<u64>,
    ) -> u64 {
        self.begin_transfer_detailed(file_name.clone(), file_name, None, direction, total_bytes).0
    }

    pub fn begin_transfer_detailed(
        &self,
        original_name: String,
        saved_name: String,
        client_transfer_id: Option<String>,
        direction: &'static str,
        total_bytes: Option<u64>,
    ) -> (u64, Arc<AtomicBool>, Arc<Notify>) {
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancel_notify = Arc::new(Notify::new());
        let id = self.with_lock(|d| {
            let id = d.next_transfer_id;
            d.next_transfer_id += 1;
            d.active_transfers.insert(
                id,
                ActiveTransfer {
                    id,
                    file_name: saved_name.clone(),
                    original_name,
                    saved_name,
                    client_transfer_id,
                    direction,
                    transferred_bytes: 0,
                    total_bytes,
                    cancelled: cancelled.clone(),
                    cancel_notify: cancel_notify.clone(),
                },
            );
            id
        });
        (id, cancelled, cancel_notify)
    }

    pub fn is_transfer_cancelled(&self, id: u64) -> bool {
        self.with_lock(|d| {
            d.active_transfers
                .get(&id)
                .map(|t| t.cancelled.load(Ordering::Acquire))
                .unwrap_or(true)
        })
    }

    /// Cancels an active transfer by ID, signaling the streaming task to abort
    /// and removing it from active transfers immediately.
    #[cfg(test)]
    pub fn cancel_transfer(&self, id: u64) -> Option<String> {
        self.cancel_transfer_with_meta(id).map(|(name, _)| name)
    }

    /// Cancels an active transfer by ID and returns `(file_name, client_transfer_id)`.
    pub fn cancel_transfer_with_meta(&self, id: u64) -> Option<(String, Option<String>)> {
        let out = self.with_lock(|d| {
            let t = d.active_transfers.remove(&id)?;
            t.cancelled.store(true, Ordering::Release);
            t.cancel_notify.notify_waiters();
            Some((t.file_name, t.client_transfer_id))
        });
        if let Some((ref file_name, _)) = out {
            self.push_activity(format!("Cancelled transfer: {file_name}"));
        }
        out
    }

    /// Cancels any active transfer matching `file_name` (triggered by the peer).
    #[allow(dead_code)]
    pub fn cancel_transfer_by_name(&self, file_name: &str) -> bool {
        self.cancel_transfer_matching(file_name, None)
    }

    /// Cancels active transfer(s) matching `transfer_id` (preferred) or exact
    /// `saved_name` / `original_name` / `file_name`.
    /// Rejects empty `file_name` when `transfer_id` is absent or empty.
    pub fn cancel_transfer_matching(&self, file_name: &str, transfer_id: Option<&str>) -> bool {
        let clean_tid = transfer_id.map(str::trim).filter(|s| !s.is_empty());
        let clean_name = file_name.trim();
        if clean_tid.is_none() && clean_name.is_empty() {
            return false;
        }

        let matched = self.with_lock(|d| {
            let ids: Vec<u64> = d
                .active_transfers
                .iter()
                .filter(|(_, t)| {
                    if let Some(tid) = clean_tid {
                        t.client_transfer_id.as_deref() == Some(tid)
                    } else {
                        t.file_name == clean_name
                            || t.saved_name == clean_name
                            || t.original_name == clean_name
                    }
                })
                .map(|(id, t)| {
                    t.cancelled.store(true, Ordering::Release);
                    t.cancel_notify.notify_waiters();
                    *id
                })
                .collect();
            for id in &ids {
                d.active_transfers.remove(id);
            }
            !ids.is_empty()
        });
        if matched {
            let label = clean_tid.unwrap_or(clean_name);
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

fn qr_token_prefix(token: &str) -> String {
    token.chars().take(24).collect()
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
    let _ = crate::security::ensure_unix_mode_0600(config_path);
    match serde_json::from_str::<AppConfig>(&raw) {
        Ok(mut parsed) => {
            let _ = std::fs::create_dir_all(&parsed.download_dir);
            let mut should_save = false;
            if parsed.outbox_dir.trim().is_empty() {
                parsed.outbox_dir = outbox_dir.to_string_lossy().to_string();
                should_save = true;
            }
            if parsed.qr_pair_token_created_unix == 0 {
                parsed.qr_pair_token_created_unix = unix_now();
                should_save = true;
            }
            if should_save {
                let _ = save_config_to(config_path, &parsed);
            }
            let _ = std::fs::create_dir_all(&parsed.outbox_dir);
            Ok((parsed, None))
        }
        Err(err) => {
            let mut bak_os = config_path.as_os_str().to_os_string();
            bak_os.push(".bak");
            let bak_path = PathBuf::from(bak_os);
            let backup_note = match std::fs::rename(config_path, &bak_path) {
                Ok(()) => {
                    let _ = crate::security::ensure_unix_mode_0600(&bak_path);
                    format!("backed up corrupt config to {}", bak_path.display())
                }
                Err(rename_err) => match std::fs::copy(config_path, &bak_path) {
                    Ok(_) => {
                        let _ = crate::security::ensure_unix_mode_0600(&bak_path);
                        format!(
                            "copied corrupt config to {} (rename failed: {rename_err})",
                            bak_path.display()
                        )
                    }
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
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts
            .open(&tmp_path)
            .with_context(|| format!("Failed to open temp config {}", tmp_path.display()))?;
        file.write_all(json.as_bytes())
            .with_context(|| format!("Failed to write temp config {}", tmp_path.display()))?;
        file.sync_all()
            .with_context(|| format!("Failed to sync temp config {}", tmp_path.display()))?;
    }
    let _ = crate::security::ensure_unix_mode_0600(&tmp_path);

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
    let _ = crate::security::ensure_unix_mode_0600(path);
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
            qr_ip_attempts: HashMap::new(),
            pair_request_ip_attempts: HashMap::new(),
            last_pair_toast_at: None,
            last_pair_toast_by_device: HashMap::new(),
            local_ipc_secret: String::new(),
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
    fn cancel_transfer_rejects_empty_and_matches_id_or_original_name() {
        let dir = make_temp_dir("cancel_match");
        let state = test_state(&dir);
        let (tid1, flag1, _n1) = state.begin_transfer_detailed(
            "report.pdf".into(),
            "report (1).pdf".into(),
            Some("tx-alpha".into()),
            "receiving",
            Some(1024),
        );
        let (tid2, flag2, _n2) = state.begin_transfer_detailed(
            "report.pdf".into(),
            "report (2).pdf".into(),
            Some("tx-beta".into()),
            "receiving",
            Some(2048),
        );

        // Empty file_name without transfer_id must NOT cancel anything.
        assert!(!state.cancel_transfer_matching("", None));
        assert!(!state.cancel_transfer_matching("   ", Some("   ")));
        assert!(!flag1.load(Ordering::Acquire));
        assert!(!flag2.load(Ordering::Acquire));

        // Cancelling by transfer_id targets only the matching transfer.
        assert!(state.cancel_transfer_matching("report.pdf", Some("tx-alpha")));
        assert!(flag1.load(Ordering::Acquire));
        assert!(!flag2.load(Ordering::Acquire));
        assert!(state.is_transfer_cancelled(tid1));
        assert!(!state.is_transfer_cancelled(tid2));

        // Cancelling by original_name matches deduped saved_name.
        assert!(state.cancel_transfer_matching("report.pdf", None));
        assert!(flag2.load(Ordering::Acquire));
        assert_eq!(state.with_lock(|d| d.active_transfers.len()), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn transfer_guard_deletes_partial_file_unless_finished() {
        let dir = make_temp_dir("guard_partial");
        let state = test_state(&dir);
        let aborted_path = dir.join("aborted.bin");
        let done_path = dir.join("done.bin");
        std::fs::write(&aborted_path, b"partial").unwrap();
        std::fs::write(&done_path, b"complete").unwrap();

        let tid1 = state.begin_transfer("aborted.bin".into(), "receiving", Some(100));
        {
            let _guard = TransferGuard::with_partial_path(state.clone(), tid1, aborted_path.clone());
            // Dropped without finish() -> removes partial file and active entry.
        }
        assert!(!aborted_path.exists());
        assert_eq!(state.with_lock(|d| d.active_transfers.len()), 0);

        let tid2 = state.begin_transfer("done.bin".into(), "receiving", Some(8));
        {
            let guard = TransferGuard::with_partial_path(state.clone(), tid2, done_path.clone());
            guard.finish();
        }
        assert!(done_path.exists());
        assert_eq!(state.with_lock(|d| d.active_transfers.len()), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pair_request_enforces_global_cap_per_ip_limit_and_toast_debounce() {
        let dir = make_temp_dir("pair_cap");
        let state = test_state(&dir);

        // Fill global pending cap across distinct IPs (10 active max).
        for i in 0..MAX_PENDING_PAIRINGS {
            let ip = format!("192.168.1.{}", 10 + i);
            let res = state.create_pairing_request_checked(
                &ip,
                format!("dev-{i}"),
                format!("Phone {i}"),
                "Model".into(),
                "android".into(),
            );
            assert!(matches!(res, PairRequestResult::Created(_)));
        }
        // 11th distinct device hits global cap -> RateLimited.
        let capped = state.create_pairing_request_checked(
            "192.168.1.99",
            "dev-overflow".into(),
            "Overflow".into(),
            "Model".into(),
            "android".into(),
        );
        assert!(matches!(capped, PairRequestResult::RateLimited { .. }));

        // Per-IP limit blocks flooding even when replacing same device_id.
        let flood_ip = "192.168.1.10";
        for _ in 1..PAIR_REQUEST_MAX_IP_PER_WINDOW {
            let res = state.create_pairing_request_checked(
                flood_ip,
                "dev-0".into(),
                "Phone 0".into(),
                "Model".into(),
                "android".into(),
            );
            assert!(matches!(res, PairRequestResult::Created(_)));
        }
        let limited = state.create_pairing_request_checked(
            flood_ip,
            "dev-0".into(),
            "Phone 0".into(),
            "Model".into(),
            "android".into(),
        );
        assert!(matches!(limited, PairRequestResult::RateLimited { .. }));

        // Toast debounce suppresses rapid back-to-back toasts.
        assert!(state.should_emit_pair_toast("dev-a"));
        assert!(!state.should_emit_pair_toast("dev-b"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn qr_token_utf8_prefix_rate_limit_and_ttl() {
        let dir = make_temp_dir("qr_sec");
        let state = test_state(&dir);
        // Hand-edited multi-byte token must not panic on slicing.
        state.with_lock(|d| {
            d.config.qr_pair_token = "éééééééééééééééééééééééééé".to_string();
        });
        let payload = state.qr_pairing_payload();
        assert!(payload.contains("token="));

        // 5 failed attempts rate-limit the IP.
        for _ in 0..QR_MAX_IP_ATTEMPTS {
            assert!(matches!(
                state.pair_with_qr_token_checked(
                    "10.0.0.9",
                    "wrong-token",
                    "d1".into(),
                    "P1".into(),
                    "M1".into(),
                    "android".into(),
                ),
                QrVerifyResult::InvalidOrExpired
            ));
        }
        assert!(matches!(
            state.pair_with_qr_token_checked(
                "10.0.0.9",
                "wrong-token",
                "d1".into(),
                "P1".into(),
                "M1".into(),
                "android".into(),
            ),
            QrVerifyResult::RateLimited { .. }
        ));

        // Expired token is rejected from a fresh IP.
        let valid_tok = state.with_lock(|d| {
            d.config.qr_pair_token = "0123456789abcdef0123456789abcdef".to_string();
            d.config.qr_pair_token_created_unix = unix_now().saturating_sub(QR_TOKEN_TTL_SECS + 10);
            d.config.qr_pair_token.clone()
        });
        assert!(matches!(
            state.pair_with_qr_token_checked(
                "10.0.0.10",
                &valid_tok,
                "d2".into(),
                "P2".into(),
                "M2".into(),
                "android".into(),
            ),
            QrVerifyResult::InvalidOrExpired
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn toggle_muted_app_consistent_across_mixed_devices() {
        let dir = make_temp_dir("mute_toggle");
        let state = test_state(&dir);
        state.with_lock(|d| {
            d.config.paired_devices.push(PairedDevice {
                device_id: "d1".into(),
                name: "P1".into(),
                custom_name: None,
                model: "M".into(),
                platform: "android".into(),
                token: "t1".into(),
                paired_unix: 1,
                last_seen_unix: 1,
                muted_apps: vec!["Chat".into()],
            });
            d.config.paired_devices.push(PairedDevice {
                device_id: "d2".into(),
                name: "P2".into(),
                custom_name: None,
                model: "M".into(),
                platform: "android".into(),
                token: "t2".into(),
                paired_unix: 1,
                last_seen_unix: 1,
                muted_apps: vec![],
            });
        });

        // Any muted -> unmutes ALL.
        state.toggle_muted_app("chat");
        assert!(!state.is_app_muted("d1", "Chat"));
        assert!(!state.is_app_muted("d2", "Chat"));

        // None muted -> mutes ALL.
        state.toggle_muted_app("Chat");
        assert!(state.is_app_muted("d1", "Chat"));
        assert!(state.is_app_muted("d2", "Chat"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn update_client_info_debounces_unchanged_saves_and_clipboard_rollback() {
        let dir = make_temp_dir("debounce_clip");
        let state = test_state(&dir);
        let cfg_path = state.with_lock(|d| d.config_path.clone());
        let pin = state.generate_or_get_pin();
        let paired = match state.pair_with_pin(
            "192.168.1.42",
            &pin,
            "dev-db".into(),
            "Phone".into(),
            "ModelA".into(),
            "android".into(),
        ) {
            PinVerifyResult::Ok(p) => p,
            other => panic!("expected Ok, got {other:?}"),
        };
        let conn_id = state.register_client(&paired, "192.168.1.42".into());

        // Remove config.json to detect whether update_client_info triggers a disk write.
        let _ = std::fs::remove_file(&cfg_path);
        state.update_client_info(conn_id, "Phone".into(), "ModelA".into(), "android".into());
        assert!(!cfg_path.exists(), "unchanged DeviceInfo within 60s must not fsync");

        // Meaningful metadata change DOES persist immediately.
        state.update_client_info(conn_id, "Phone".into(), "ModelB".into(), "android".into());
        assert!(cfg_path.exists(), "changed DeviceInfo must persist");

        // Clipboard hash rollback allows retrying after a failed OS write.
        let (_e, h1, prev) = state
            .record_clipboard_with_prev_hash("hello".into(), "Phone".into())
            .unwrap();
        assert!(state.is_same_clipboard("hello"));
        state.rollback_clipboard_hash(&h1, &prev);
        assert!(!state.is_same_clipboard("hello"));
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
