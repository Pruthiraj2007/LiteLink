# LiteLink Wire Protocol (v1)

Complete specification matching `crates/litelink-desktop/src/server.rs`, `crates/litelink-desktop/src/discovery.rs`, and `crates/litelink-core/src/protocol.rs`.

---

## Constants & Defaults

| Constant | Value | Notes |
| :--- | :--- | :--- |
| HTTP / WebSocket Port | `47890` | Bound to `0.0.0.0:47890` |
| UDP Discovery Port | `47891` | Broadcast on LAN every `2.5s` |
| `PROTOCOL_VERSION` | `1` | Returned in discovery, pairing, status & `hello` |
| `MAX_CLIPBOARD_BYTES` | `512 KB` | `524,288` bytes cap on clipboard text |
| `STREAM_BUFFER_BYTES` | `64 KB` | Constant disk/network buffer for file streaming |

---

## Discovery

### 1. UDP Broadcast (`255.255.255.255:47891` + directed subnet broadcast)

Desktop (`windows`, `linux`, `macos`, or OS name) and Android (`android`) broadcast `DiscoveryBeacon` JSON:

```json
{
  "app": "litelink",
  "protocol_version": 1,
  "device_id": "pc-xxxxxxxx",
  "device_name": "MY-PC",
  "model": "Linux PC",
  "platform": "linux",
  "port": 47890
}
```

Android accepts all desktop beacons where `app == "litelink"` and `platform` is neither `"android"` nor `"ios"`.

### 2. Active Subnet Probe (`GET /` or `GET /api/info`)

Unauthenticated endpoint used by active Wi-Fi subnet scanning and manual IP lookup:

```json
{
  "service": "litelink",
  "device_name": "MY-PC",
  "device_id": "pc-xxxxxxxx",
  "port": 47890,
  "protocol_version": 1,
  "mode": "native-ecosystem"
}
```

---

## Pairing & Authentication

All three pairing flows issue a persistent per-device **192-bit hex auth token** stored in the paired-device registry and verified in constant time.

> [!NOTE]
> Pairing JSON bodies are capped at `64 KB`. The 6-digit PIN is cryptographically generated with TTL, constant-time comparison, per-IP/global rate limiting, and lockout/rotation on failures or success. Pending pairing requests expire after **300 seconds**.

### Flow A — Instant QR Code Pairing (`POST /api/pair/qr`)

The PC QR code encodes `http://<ip>:<port>/?token=<qr_pair_token>`.

- **Request** (`QrPairRequest`):
  ```json
  {
    "qr_token": "<rotatable_qr_token>",
    "device_id": "and-xxxxxxxxxxxx",
    "device_name": "Pixel 9",
    "model": "Google Pixel 9",
    "platform": "android"
  }
  ```
- **Response** (`200 OK`, `QrPairResponse`):
  ```json
  {
    "ok": true,
    "token": "<persistent_192bit_token>",
    "pc_name": "MY-PC",
    "pc_device_id": "pc-xxxxxxxx",
    "protocol_version": 1
  }
  ```
- **Error** (`400` / `401`): `{ "ok": false, "error": "..." }`

### Flow B — 6-Digit Pairing PIN (`POST /api/pair/pin`)

Uses the same `QrPairRequest` / `QrPairResponse` schema, sending the PC's 6-digit PIN in `qr_token`.

### Flow C — Request & Approve (`POST /api/pair/request` + `GET /api/pair/status/:request_id`)

1. Phone initiates pairing without scanning a QR code (`PairInitRequest`):
   ```json
   {
     "device_id": "and-xxxxxxxxxxxx",
     "device_name": "Pixel 9",
     "model": "Google Pixel 9",
     "platform": "android"
   }
   ```
   Response (`200 OK`, `PairInitResponse`):
   ```json
   {
     "request_id": "<uuid>",
     "verification_code": "123456",
     "pc_name": "MY-PC",
     "pc_device_id": "pc-xxxxxxxx"
   }
   ```
2. Phone polls `GET /api/pair/status/:request_id` (`PairStatusResponse`, tagged by `"status"`):
   - `{ "status": "pending", "verification_code": "123456" }`
   - `{ "status": "approved", "token": "<persistent_token>", "pc_name": "MY-PC", "pc_device_id": "pc-xxxxxxxx", "protocol_version": 1 }`
   - `{ "status": "rejected" }`
   - `{ "status": "not_found" }` (also returned after the 300s TTL expires)

### Passing the Auth Token

- **REST endpoints:** `X-LiteLink-Token: <auth_token>` header.
- **WebSocket (`/ws`):** `X-LiteLink-Token: <auth_token>` header or `?token=<auth_token>` query parameter.

---

## REST Endpoints

| Method | Path | Auth | Body / Query | Response |
| :--- | :--- | :---: | :--- | :--- |
| `GET` | `/` | No | — | Service discovery JSON (`service: "litelink"`) |
| `GET` | `/api/info` | No | — | Same as `GET /` |
| `GET` | `/api/internal/show` | Loopback | — | `200 OK` `{ "mode": "gui" \| "headless" }` (restores GUI window); `403` non-loopback |
| `POST` | `/api/internal/handoff` | Loopback | — | `200 OK` when stopping `--headless` instance for GUI takeover; `409` on GUI; `403` non-loopback |
| `POST` | `/api/pair/qr` | No | `QrPairRequest` | `QrPairResponse` |
| `POST` | `/api/pair/pin` | No | `QrPairRequest` (`qr_token` = 6-digit PIN) | `QrPairResponse` |
| `POST` | `/api/pair/request` | No | `PairInitRequest` | `PairInitResponse` |
| `GET` | `/api/pair/status/:request_id` | No | — | `PairStatusResponse` |
| `GET` | `/api/status` | Yes | — | `StatusResponse` |
| `GET` | `/api/files` | Yes | — | `SharedFileInfo[]` |
| `GET` | `/api/files/:id` | Yes | — | Binary stream (`application/octet-stream`, 64 KB buffer, RFC 5987 UTF-8 `Content-Disposition`) |
| `PUT` | `/api/upload` | Yes | `?name=<encoded>` or `X-File-Name`; raw streaming body | `201 Created` with `ReceivedFileInfo` |
| `POST` | `/api/clipboard` | Yes | `{ "text": "..." }` (max `MAX_CLIPBOARD_BYTES`) | `200 OK` `{ "ok": true }` |

---

## WebSocket (`/ws?token=<auth_token>`)

All frames are UTF-8 JSON tagged with `"type"` (`snake_case`). Incoming frames exceeding `MAX_CLIPBOARD_BYTES + 8192` bytes are rejected. The server sends periodic `pc_telemetry` updates (every 20s) plus keepalive pings.

### Client → Server (`ClientMessage`)

| `type` | Payload Fields | Purpose |
| :--- | :--- | :--- |
| `device_info` | `name`, `model?`, `platform` | Register/update connected device metadata |
| `clipboard_set` | `text` | Push clipboard text to PC |
| `telemetry` | `battery_percent?`, `is_charging?`, `charging_speed?`, `charging_watts?`, `plugged_type?`, `temp_c?`, `wifi_ssid?`, `ringer_mode?`, `dnd_enabled?` | Live phone battery & status telemetry |
| `media_update` | `title`, `artist`, `playing` | Current phone media metadata |
| `notification` | `id`, `app`, `package_name?`, `title`, `body` | Forward Android notification to PC |
| `notification_removed` | `id` | Two-way dismissal when cleared on phone |
| `ring_pc` | *(none)* | Play audible chime & alert on PC |
| `pc_media_command` | `action` (`play_pause` \| `next` \| `prev` \| `vol_up` \| `vol_down` \| `mute`) | Control PC media & system volume |
| `ping` | `timestamp_unix` | Client keepalive ping |

### Server → Client (`ServerMessage`)

| `type` | Payload Fields | Purpose |
| :--- | :--- | :--- |
| `hello` | `device_id`, `device_name`, `protocol_version`, `auto_sync_clipboard` | Sent immediately after WebSocket upgrade |
| `pc_telemetry` | `battery_percent?`, `is_charging`, `on_ac_power` | Sent on connect and every 20 seconds |
| `clipboard_update` | `text`, `source`, `timestamp_unix` | Broadcast when PC clipboard changes |
| `shared_files_snapshot` | `files: SharedFileInfo[]` | Initial snapshot of files offered by PC |
| `file_offered` | `file: SharedFileInfo` | New file offered by PC (drag & drop or `Outbox/`) |
| `file_removed` | `id` | Previously offered file removed |
| `file_received` | `file: ReceivedFileInfo` | Broadcast when upload completes |
| `dismiss_notification` | `id` | Two-way dismissal from PC |
| `ring_phone` | *(none)* | Trigger audible ring & vibration on phone |
| `media_command` | `action` (`play_pause` \| `next` \| `prev` \| `vol_up` \| `vol_down` \| `mute`) | Control phone media & volume from PC |
| `request_clipboard_push` | *(none)* | Ask phone to push current clipboard |
| `unpaired` | *(none)* | Token revoked on PC; server closes socket |
| `pong` | `timestamp_unix` | Reply to client `ping` |

---

## Security Notes

- Traffic runs over plain **HTTP/WebSocket** on local LAN — **use on trusted private Wi-Fi only**.
- Uploaded filenames are sanitized against path traversal and allocated without overwriting.
- Clipboard history and payloads are bounded (`512 KB` max, `25` items) with SHA-256 deduplication.
- See [../SECURITY.md](../SECURITY.md) for the full security policy.
