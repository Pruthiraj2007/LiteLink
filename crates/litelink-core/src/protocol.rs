use serde::{Deserialize, Serialize};

/// Metadata describing a file offered by the PC for download (bytes stay on disk).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SharedFileInfo {
    pub id: String,
    pub name: String,
    pub size: u64,
    pub added_unix: u64,
    #[serde(default)]
    pub auto_send: bool,
}

/// Metadata describing a file received from a connected phone.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceivedFileInfo {
    pub name: String,
    pub size: u64,
    pub saved_path: String,
    pub received_unix: u64,
    #[serde(default)]
    pub from_device: String,
}

/// Entry stored in the bounded clipboard history ring.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardEntry {
    pub text: String,
    pub source: String,
    pub timestamp_unix: u64,
}

/// Notification payload forwarded from Android companion app to PC.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhoneNotification {
    pub id: String,
    pub app: String,
    #[serde(default)]
    pub package_name: String,
    pub title: String,
    pub body: String,
    pub timestamp_unix: u64,
}

/// Live telemetry pushed from a connected phone.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeviceTelemetry {
    pub battery_percent: Option<u8>,
    pub is_charging: bool,
    #[serde(default)]
    pub charging_speed: String, // "fast" | "normal" | "none"
    #[serde(default)]
    pub charging_watts: Option<f32>,
    #[serde(default)]
    pub plugged_type: Option<String>, // "ac" | "usb" | "wireless"
    #[serde(default)]
    pub temp_c: Option<f32>,
    pub wifi_ssid: Option<String>,
    pub ringer_mode: Option<String>, // "normal" | "vibrate" | "silent"
    pub dnd_enabled: bool,
}

/// Media playback metadata reported by a connected phone.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MediaState {
    pub title: String,
    pub artist: String,
    pub playing: bool,
}

/// JSON message sent from PC -> Phone over WebSocket.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Hello {
        device_id: String,
        device_name: String,
        protocol_version: u32,
        auto_sync_clipboard: bool,
    },
    PcTelemetry {
        battery_percent: Option<u8>,
        is_charging: bool,
        on_ac_power: bool,
    },
    ClipboardUpdate {
        text: String,
        source: String,
        timestamp_unix: u64,
    },
    SharedFilesSnapshot {
        files: Vec<SharedFileInfo>,
    },
    FileOffered {
        file: SharedFileInfo,
    },
    FileRemoved {
        id: String,
    },
    FileReceived {
        file: ReceivedFileInfo,
    },
    CancelTransfer {
        file_name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        transfer_id: Option<String>,
    },
    DismissNotification {
        id: String,
    },
    RingPhone,
    MediaCommand {
        action: String, // "play_pause" | "next" | "prev" | "vol_up" | "vol_down" | "mute"
    },
    PcMediaUpdate {
        title: String,
        artist: String,
        #[serde(default)]
        app: String,
        playing: bool,
    },
    RequestClipboardPush,
    Unpaired,
    Pong {
        timestamp_unix: u64,
    },
}

/// JSON message sent from Phone -> PC over WebSocket.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    ClipboardSet {
        text: String,
    },
    DeviceInfo {
        name: String,
        #[serde(default)]
        model: String,
        platform: String,
    },
    Telemetry {
        battery_percent: Option<u8>,
        #[serde(default)]
        is_charging: bool,
        #[serde(default)]
        charging_speed: String,
        #[serde(default)]
        charging_watts: Option<f32>,
        #[serde(default)]
        plugged_type: Option<String>,
        #[serde(default)]
        temp_c: Option<f32>,
        #[serde(default)]
        wifi_ssid: Option<String>,
        #[serde(default)]
        ringer_mode: Option<String>,
        #[serde(default)]
        dnd_enabled: bool,
    },
    MediaUpdate {
        title: String,
        artist: String,
        playing: bool,
    },
    Notification {
        id: String,
        app: String,
        #[serde(default)]
        package_name: String,
        title: String,
        body: String,
    },
    NotificationRemoved {
        id: String,
    },
    RingPc,
    CancelTransfer {
        file_name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        transfer_id: Option<String>,
    },
    PcMediaCommand {
        action: String, // "play_pause" | "next" | "prev" | "vol_up" | "vol_down" | "mute"
    },
    AudioFeedback {
        ok: bool,
        message: String,
    },
    Ping {
        timestamp_unix: u64,
    },
}

/// UDP LAN discovery beacon broadcast by both desktop and Android devices.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryBeacon {
    pub app: String,
    pub protocol_version: u32,
    pub device_id: String,
    pub device_name: String,
    #[serde(default)]
    pub model: String,
    pub platform: String, // "windows" | "android"
    pub port: u16,
}

/// Request sent by a phone to initiate one-time pairing approval on the PC.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairInitRequest {
    pub device_id: String,
    pub device_name: String,
    #[serde(default)]
    pub model: String,
    #[serde(default = "default_platform")]
    pub platform: String,
}

fn default_platform() -> String {
    "android".to_string()
}

/// Response returned immediately with a matching 6-digit verification code.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairInitResponse {
    pub request_id: String,
    pub verification_code: String,
    pub pc_name: String,
    pub pc_device_id: String,
}

/// Instant QR pairing request sent after the phone scans the PC's QR code.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QrPairRequest {
    pub qr_token: String,
    pub device_id: String,
    pub device_name: String,
    #[serde(default)]
    pub model: String,
    #[serde(default = "default_platform")]
    pub platform: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QrPairResponse {
    pub ok: bool,
    pub token: String,
    pub pc_name: String,
    pub pc_device_id: String,
    pub protocol_version: u32,
}

/// Polling response so the phone receives its persistent token once approved on PC.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum PairStatusResponse {
    Pending {
        verification_code: String,
    },
    Approved {
        token: String,
        pc_name: String,
        pc_device_id: String,
        protocol_version: u32,
    },
    Rejected,
    NotFound,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusResponse {
    pub device_id: String,
    pub device_name: String,
    pub protocol_version: u32,
    pub connected_clients: usize,
    pub shared_file_count: usize,
    pub received_file_count: usize,
    pub auto_sync_clipboard: bool,
}
